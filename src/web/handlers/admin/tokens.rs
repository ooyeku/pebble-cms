//! API token management.

use super::*;
use crate::services::{api_token, audit};

pub async fn tokens(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let tokens = api_token::list_tokens(&state.db).unwrap_or_default();
    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("tokens", &tokens);
    ctx.insert("new_token", &Option::<String>::None);

    let html = state.templates.render("admin/tokens/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct CreateTokenForm {
    pub name: String,
    pub permissions: Option<String>,
    pub expires_days: Option<i64>,
}

pub async fn create_token(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Form(form): Form<CreateTokenForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    // Normalize to a canonical scope so only known values are persisted.
    let permissions = if api_token::can_write(form.permissions.as_deref().unwrap_or("read")) {
        "write"
    } else {
        "read"
    };
    let expires_at = form.expires_days.and_then(|days| {
        if days > 0 {
            Some(
                (chrono::Utc::now() + chrono::Duration::days(days))
                    .format("%Y-%m-%dT%H:%M:%S")
                    .to_string(),
            )
        } else {
            None
        }
    });

    let (raw_token, _token) = api_token::create_token(
        &state.db,
        &form.name,
        permissions,
        Some(user.id),
        expires_at.as_deref(),
    )?;

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Create, AuditCategory::Settings).metadata_value(
            "detail",
            serde_json::json!(format!("Created API token: {}", form.name)),
        ),
    );

    let tokens = api_token::list_tokens(&state.db).unwrap_or_default();
    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("tokens", &tokens);
    ctx.insert("new_token", &Some(&raw_token));

    let html = state.templates.render("admin/tokens/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn revoke_token(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    api_token::revoke_token(&state.db, id)?;

    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Delete, AuditCategory::Settings).metadata_value(
            "detail",
            serde_json::json!(format!("Revoked API token ID: {}", id)),
        ),
    );

    Ok(Redirect::to("/admin/tokens").into_response())
}
