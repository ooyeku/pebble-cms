//! Webhook management and delivery log.

use super::*;
use crate::services::{audit, webhook};

pub async fn webhooks(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let hooks = webhook::list_webhooks(&state.db).unwrap_or_default();
    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("webhooks", &hooks);

    let html = state.templates.render("admin/webhooks/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct WebhookForm {
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Option<String>,
    pub event_content_published: Option<String>,
    pub event_content_updated: Option<String>,
    pub event_content_deleted: Option<String>,
    pub event_media_uploaded: Option<String>,
    pub event_media_deleted: Option<String>,
    pub active: Option<String>,
}

impl WebhookForm {
    fn events_string(&self) -> String {
        if let Some(ref events) = self.events {
            return events.clone();
        }
        let mut events = Vec::new();
        if self.event_content_published.is_some() {
            events.push("content.published");
        }
        if self.event_content_updated.is_some() {
            events.push("content.updated");
        }
        if self.event_content_deleted.is_some() {
            events.push("content.deleted");
        }
        if self.event_media_uploaded.is_some() {
            events.push("media.uploaded");
        }
        if self.event_media_deleted.is_some() {
            events.push("media.deleted");
        }
        events.join(",")
    }
}

pub async fn create_webhook_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Form(form): Form<WebhookForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let secret = form.secret.as_deref().filter(|s| !s.is_empty());
    let events = form.events_string();

    webhook::create_webhook(&state.db, &form.name, &form.url, secret, &events)?;

    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Create, AuditCategory::Settings).metadata_value(
            "detail",
            serde_json::json!(format!("Created webhook: {}", form.name)),
        ),
    );

    Ok(Redirect::to("/admin/webhooks").into_response())
}

pub async fn edit_webhook(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let hook = webhook::get_webhook(&state.db, id)?;
    let hooks = webhook::list_webhooks(&state.db).unwrap_or_default();
    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("webhook", &hook);
    ctx.insert("webhooks", &hooks);
    ctx.insert("is_edit", &true);

    let html = state.templates.render("admin/webhooks/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn update_webhook_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Path(id): Path<i64>,
    Form(form): Form<WebhookForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let secret = form.secret.as_deref().filter(|s| !s.is_empty());
    let events = form.events_string();
    let active = form.active.is_some();

    webhook::update_webhook(
        &state.db, id, &form.name, &form.url, secret, &events, active,
    )?;

    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Update, AuditCategory::Settings).metadata_value(
            "detail",
            serde_json::json!(format!("Updated webhook: {}", form.name)),
        ),
    );

    Ok(Redirect::to("/admin/webhooks").into_response())
}

pub async fn delete_webhook_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    webhook::delete_webhook(&state.db, id)?;

    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Delete, AuditCategory::Settings).metadata_value(
            "detail",
            serde_json::json!(format!("Deleted webhook ID: {}", id)),
        ),
    );

    Ok(Redirect::to("/admin/webhooks").into_response())
}

pub async fn webhook_deliveries(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let hook = webhook::get_webhook(&state.db, id)?;
    let deliveries = webhook::list_deliveries(&state.db, id, 50).unwrap_or_default();
    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("webhook", &hook);
    ctx.insert("deliveries", &deliveries);

    let html = state
        .templates
        .render("admin/webhooks/deliveries.html", &ctx)?;
    Ok(Html(html).into_response())
}
