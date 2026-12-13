use crate::models::UserRole;
use crate::services::audit::{AuditAction, AuditCategory, AuditContext, AuditLogBuilder};
use crate::services::{audit, auth};
use crate::web::error::AppResult;
use crate::web::state::AppState;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Extension;
use axum::Form;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tera::Context;
use time::Duration;

fn get_client_ip(_headers: &HeaderMap, addr: Option<SocketAddr>) -> String {
    addr.map(|a| a.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn get_csrf_cookie(jar: &CookieJar) -> Option<String> {
    jar.get("_csrf").map(|c| c.value().to_string())
}

pub async fn login_form(State(state): State<Arc<AppState>>, jar: CookieJar) -> AppResult<Response> {
    if !auth::has_users(&state.db)? {
        return Ok(Redirect::to("/admin/setup").into_response());
    }

    let csrf_token = state.csrf.generate();
    let mut ctx = Context::new();
    ctx.insert("csrf_token", &csrf_token);

    let html = state.templates.render("admin/login.html", &ctx)?;

    let csrf_cookie = Cookie::build(("_csrf", csrf_token.clone()))
        .path("/")
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Lax)
        .max_age(Duration::hours(1))
        .build();

    Ok((jar.add(csrf_cookie), Html(html)).into_response())
}

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
    csrf_token: Option<String>,
}

pub async fn login(
    State(state): State<Arc<AppState>>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> AppResult<Response> {
    let client_ip = get_client_ip(
        &headers,
        connect_info.map(|Extension(ConnectInfo(addr))| addr),
    );
    // Rate-limit per (IP, username). Using the real socket IP keeps the limiter
    // spoof-resistant, and including the username prevents a single shared proxy
    // IP from locking out every account at once (global-lockout DoS).
    let rate_limit_key = format!(
        "login:{}:{}",
        client_ip,
        form.username.trim().to_lowercase()
    );
    let csrf_cookie = get_csrf_cookie(&jar);

    let new_csrf = state.csrf.generate();
    let new_csrf_cookie = Cookie::build(("_csrf", new_csrf.clone()))
        .path("/")
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Lax)
        .max_age(Duration::hours(1))
        .build();

    if !state.rate_limiter.check(&rate_limit_key) {
        let mut ctx = Context::new();
        ctx.insert(
            "error",
            "Too many login attempts. Please try again in 15 minutes.",
        );
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/login.html", &ctx)?;
        return Ok((
            StatusCode::TOO_MANY_REQUESTS,
            jar.add(new_csrf_cookie),
            Html(html),
        )
            .into_response());
    }

    let csrf_valid = match (&form.csrf_token, &csrf_cookie) {
        (Some(form_token), Some(cookie_token)) => state.csrf.validate(form_token, cookie_token),
        _ => {
            tracing::debug!("CSRF token missing from form or cookie");
            false
        }
    };

    if !csrf_valid {
        let mut ctx = Context::new();
        ctx.insert("error", "Invalid form submission. Please try again.");
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/login.html", &ctx)?;
        return Ok((StatusCode::FORBIDDEN, jar.add(new_csrf_cookie), Html(html)).into_response());
    }

    let user_agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    match auth::authenticate(&state.db, &form.username, &form.password)? {
        Some(user) => {
            state.rate_limiter.clear(&rate_limit_key);

            if let Some(old_session) = jar.get("session") {
                let _ = auth::delete_session(&state.db, old_session.value());
            }

            let session_days = state.config().auth.session_lifetime_days();
            let token = auth::create_session(&state.db, user.id, session_days)?;
            // Session hardening: Strict SameSite prevents CSRF for session cookies,
            // httpOnly prevents XSS access, secure flag in production.
            let session_cookie = Cookie::build(("session", token))
                .path("/")
                .http_only(true)
                .secure(!cfg!(debug_assertions))
                .same_site(SameSite::Strict)
                .max_age(Duration::days(session_days))
                .build();

            // Log successful login
            let audit_ctx = AuditContext::new()
                .with_user(user.id, &user.username, &format!("{:?}", user.role))
                .with_request(Some(client_ip), user_agent);
            let _ = audit::log(
                &state.db,
                &audit_ctx,
                AuditLogBuilder::new(AuditAction::Login, AuditCategory::Auth).entity(
                    "user",
                    user.id,
                    Some(&user.username),
                ),
            );

            Ok((jar.add(session_cookie), Redirect::to("/admin")).into_response())
        }
        None => {
            state.rate_limiter.record_attempt(&rate_limit_key);

            // Log failed login
            let audit_ctx = AuditContext::new().with_request(Some(client_ip), user_agent);
            let _ = audit::log(
                &state.db,
                &audit_ctx,
                AuditLogBuilder::new(AuditAction::LoginFailed, AuditCategory::Auth)
                    .metadata_value("attempted_username", serde_json::json!(&form.username))
                    .failure("Invalid credentials"),
            );

            let mut ctx = Context::new();
            ctx.insert("error", "Invalid username or password");
            ctx.insert("csrf_token", &new_csrf);
            let html = state.templates.render("admin/login.html", &ctx)?;
            Ok((
                StatusCode::UNAUTHORIZED,
                jar.add(new_csrf_cookie),
                Html(html),
            )
                .into_response())
        }
    }
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    jar: CookieJar,
) -> AppResult<Response> {
    let client_ip = get_client_ip(
        &headers,
        connect_info.map(|Extension(ConnectInfo(addr))| addr),
    );
    let user_agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if let Some(cookie) = jar.get("session") {
        // Get user info before deleting session for audit log
        if let Ok(Some(user)) = auth::validate_session(&state.db, cookie.value()) {
            let audit_ctx = AuditContext::new()
                .with_user(user.id, &user.username, &format!("{:?}", user.role))
                .with_request(Some(client_ip), user_agent);
            let _ = audit::log(
                &state.db,
                &audit_ctx,
                AuditLogBuilder::new(AuditAction::Logout, AuditCategory::Auth).entity(
                    "user",
                    user.id,
                    Some(&user.username),
                ),
            );
        }
        let _ = auth::delete_session(&state.db, cookie.value());
    }

    let cookie = Cookie::build(("session", ""))
        .path("/")
        .max_age(Duration::ZERO)
        .build();

    Ok((jar.remove(cookie), Redirect::to("/admin/login")).into_response())
}

pub async fn setup_form(State(state): State<Arc<AppState>>, jar: CookieJar) -> AppResult<Response> {
    if auth::has_users(&state.db)? {
        return Ok(Redirect::to("/admin/login").into_response());
    }

    let csrf_token = state.csrf.generate();
    let mut ctx = Context::new();
    ctx.insert("csrf_token", &csrf_token);

    let html = state.templates.render("admin/setup.html", &ctx)?;

    let csrf_cookie = Cookie::build(("_csrf", csrf_token))
        .path("/")
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Lax)
        .max_age(Duration::hours(1))
        .build();

    Ok((jar.add(csrf_cookie), Html(html)).into_response())
}

#[derive(Deserialize)]
pub struct SetupForm {
    username: String,
    email: String,
    password: String,
    password_confirm: String,
    csrf_token: Option<String>,
}

pub async fn setup(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Form(form): Form<SetupForm>,
) -> AppResult<Response> {
    if auth::has_users(&state.db)? {
        return Ok(Redirect::to("/admin/login").into_response());
    }

    let csrf_cookie = get_csrf_cookie(&jar);
    let new_csrf = state.csrf.generate();
    let new_csrf_cookie = Cookie::build(("_csrf", new_csrf.clone()))
        .path("/")
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Lax)
        .max_age(Duration::hours(1))
        .build();

    let csrf_valid = match (&form.csrf_token, &csrf_cookie) {
        (Some(form_token), Some(cookie_token)) => state.csrf.validate(form_token, cookie_token),
        _ => false,
    };

    if !csrf_valid {
        let mut ctx = Context::new();
        ctx.insert("error", "Invalid form submission. Please try again.");
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/setup.html", &ctx)?;
        return Ok((StatusCode::FORBIDDEN, jar.add(new_csrf_cookie), Html(html)).into_response());
    }

    if let Err(e) = auth::validate_username(&form.username) {
        let mut ctx = Context::new();
        ctx.insert("error", &e.to_string());
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/setup.html", &ctx)?;
        return Ok((
            StatusCode::BAD_REQUEST,
            jar.add(new_csrf_cookie),
            Html(html),
        )
            .into_response());
    }

    if let Err(e) = auth::validate_email(&form.email) {
        let mut ctx = Context::new();
        ctx.insert("error", &e.to_string());
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/setup.html", &ctx)?;
        return Ok((
            StatusCode::BAD_REQUEST,
            jar.add(new_csrf_cookie),
            Html(html),
        )
            .into_response());
    }

    if form.password != form.password_confirm {
        let mut ctx = Context::new();
        ctx.insert("error", "Passwords do not match");
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/setup.html", &ctx)?;
        return Ok((
            StatusCode::BAD_REQUEST,
            jar.add(new_csrf_cookie),
            Html(html),
        )
            .into_response());
    }

    if let Err(e) = auth::validate_password(&form.password) {
        let mut ctx = Context::new();
        ctx.insert("error", &e.to_string());
        ctx.insert("csrf_token", &new_csrf);
        let html = state.templates.render("admin/setup.html", &ctx)?;
        return Ok((
            StatusCode::BAD_REQUEST,
            jar.add(new_csrf_cookie),
            Html(html),
        )
            .into_response());
    }

    let user_id = match auth::create_user(
        &state.db,
        &form.username,
        &form.email,
        &form.password,
        UserRole::Admin,
    ) {
        Ok(id) => id,
        Err(e) => {
            let msg = e.to_string();
            let display = if msg.contains("UNIQUE constraint failed") {
                "A user with that username or email already exists".to_string()
            } else {
                "Could not create account. Please check your input and try again.".to_string()
            };
            let mut ctx = Context::new();
            ctx.insert("error", &display);
            ctx.insert("csrf_token", &new_csrf);
            let html = state.templates.render("admin/setup.html", &ctx)?;
            return Ok((
                StatusCode::BAD_REQUEST,
                jar.add(new_csrf_cookie),
                Html(html),
            )
                .into_response());
        }
    };
    let session_days = state.config().auth.session_lifetime_days();
    let token = auth::create_session(&state.db, user_id, session_days)?;

    let cookie = Cookie::build(("session", token))
        .path("/")
        .http_only(true)
        .secure(!cfg!(debug_assertions))
        .same_site(SameSite::Strict)
        .max_age(Duration::days(session_days))
        .build();

    Ok((jar.add(cookie), Redirect::to("/admin")).into_response())
}
