//! User management.

use super::*;
use crate::services::{audit, auth};

pub async fn users(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let users_list = auth::list_users(&state.db)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("users", &users_list);

    let html = state.templates.render("admin/users/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct CreateUserForm {
    username: String,
    email: String,
    password: String,
    role: String,
}

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Form(form): Form<CreateUserForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let render_with_error =
        |state: &Arc<AppState>, user: &User, error: &str| -> AppResult<Response> {
            let users_list = auth::list_users(&state.db)?;
            let mut ctx = make_admin_context(state, user);
            ctx.insert("users", &users_list);
            ctx.insert("error", error);
            let html = state.templates.render("admin/users/index.html", &ctx)?;
            Ok((StatusCode::BAD_REQUEST, Html(html)).into_response())
        };

    if let Err(e) = auth::validate_username(&form.username) {
        return render_with_error(&state, &user, &e.to_string());
    }

    if let Err(e) = auth::validate_email(&form.email) {
        return render_with_error(&state, &user, &e.to_string());
    }

    if let Err(e) = auth::validate_password(&form.password) {
        return render_with_error(&state, &user, &e.to_string());
    }

    let role: UserRole = form.role.parse().unwrap_or(UserRole::Author);
    let new_user_id =
        match auth::create_user(&state.db, &form.username, &form.email, &form.password, role) {
            Ok(id) => id,
            Err(e) => {
                let msg = e.to_string();
                let display = if msg.contains("UNIQUE constraint failed") {
                    "A user with that username or email already exists".to_string()
                } else {
                    "Could not create user. Please check your input and try again.".to_string()
                };
                return render_with_error(&state, &user, &display);
            }
        };

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::UserCreate, AuditCategory::User)
            .entity("user", new_user_id, Some(&form.username))
            .metadata_value("role", serde_json::json!(format!("{:?}", role))),
    );

    Ok(Redirect::to("/admin/users").into_response())
}

#[derive(Deserialize)]
pub struct UpdateUserForm {
    email: Option<String>,
    role: Option<String>,
}

pub async fn update_user(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Form(form): Form<UpdateUserForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let render_with_error =
        |state: &Arc<AppState>, user: &User, error: &str| -> AppResult<Response> {
            let users_list = auth::list_users(&state.db)?;
            let mut ctx = make_admin_context(state, user);
            ctx.insert("users", &users_list);
            ctx.insert("error", error);
            let html = state.templates.render("admin/users/index.html", &ctx)?;
            Ok((StatusCode::BAD_REQUEST, Html(html)).into_response())
        };

    if let Some(ref email) = form.email {
        if let Err(e) = auth::validate_email(email) {
            return render_with_error(&state, &user, &e.to_string());
        }
    }

    let target_user = match auth::get_user(&state.db, id)? {
        Some(target) => target,
        None => return render_with_error(&state, &user, "User not found"),
    };

    let role = form.role.and_then(|r| r.parse().ok());
    let new_role = role.unwrap_or(target_user.role);
    let admin_count = auth::list_users(&state.db)?
        .into_iter()
        .filter(|u| u.role == UserRole::Admin)
        .count();

    if let Err(e) = require_allowed_role_change(&user, &target_user, new_role, admin_count) {
        return Ok(e);
    }

    if let Err(e) = auth::update_user(&state.db, id, form.email.as_deref(), role) {
        let msg = e.to_string();
        let display = if msg.contains("UNIQUE constraint failed") {
            "A user with that email already exists".to_string()
        } else {
            "Could not update user. Please check your input and try again.".to_string()
        };
        return render_with_error(&state, &user, &display);
    }

    Ok(Redirect::to("/admin/users").into_response())
}

pub async fn delete_user(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    if user.id == id {
        return Ok((StatusCode::BAD_REQUEST, "Cannot delete yourself").into_response());
    }

    // Prevent deleting the last admin
    let target_user = auth::get_user(&state.db, id)?;
    if let Some(ref target) = target_user {
        if target.role == UserRole::Admin {
            let all_users = auth::list_users(&state.db)?;
            let admin_count = all_users
                .iter()
                .filter(|u| u.role == UserRole::Admin)
                .count();
            if admin_count <= 1 {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    "Cannot delete the last admin account",
                )
                    .into_response());
            }
        }
    }

    let deleted_username = target_user.map(|u| u.username).unwrap_or_default();

    auth::delete_user(&state.db, id)?;

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::UserDelete, AuditCategory::User).entity(
            "user",
            id,
            Some(&deleted_username),
        ),
    );

    Ok(Redirect::to("/admin/users").into_response())
}
