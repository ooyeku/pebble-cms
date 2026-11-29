//! Audit log viewer and export.

use super::*;
use crate::services::audit;

#[derive(Debug, Deserialize)]
pub struct AuditFilterParams {
    pub user_id: Option<i64>,
    pub username: Option<String>,
    pub action: Option<String>,
    pub category: Option<String>,
    pub entity_type: Option<String>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub page: Option<usize>,
}

impl From<AuditFilterParams> for audit::AuditFilter {
    fn from(params: AuditFilterParams) -> Self {
        Self {
            user_id: params.user_id,
            username: params.username,
            action: params.action,
            category: params.category,
            entity_type: params.entity_type,
            status: params.status,
            search: params.search,
            from_date: params.from_date,
            to_date: params.to_date,
        }
    }
}

/// List audit logs with filtering and pagination
pub async fn audit_logs(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Query(params): Query<AuditFilterParams>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let per_page = 50usize;
    let (page, offset) = admin_page_offset(params.page.unwrap_or(1), per_page);

    let filter = audit::AuditFilter::from(params);
    let logs = audit::list_logs(&state.db, &filter, per_page, offset)?;
    let total = audit::count_logs(&state.db, &filter)?;
    let total_pages = (total as usize).div_ceil(per_page).max(1);
    let summary = audit::get_summary(&state.db, 7)?;

    // Get filter options
    let audit_users = audit::get_audit_users(&state.db)?;
    let actions = audit::get_all_actions();
    let categories = audit::get_all_categories();

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("logs", &logs);
    ctx.insert("summary", &summary);
    ctx.insert("filter", &filter);
    ctx.insert("page", &page);
    ctx.insert("total_pages", &total_pages);
    ctx.insert("total", &total);
    ctx.insert("audit_users", &audit_users);
    ctx.insert("actions", &actions);
    ctx.insert("categories", &categories);

    let html = state.templates.render("admin/audit/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

/// View single audit log entry
pub async fn audit_log_detail(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let log =
        audit::get_log(&state.db, id)?.ok_or_else(|| anyhow::anyhow!("Audit log not found"))?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("log", &log);

    let html = state.templates.render("admin/audit/view.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Debug, Deserialize)]
pub struct AuditExportParams {
    pub format: Option<String>,
    pub user_id: Option<i64>,
    pub action: Option<String>,
    pub category: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
}

/// Export audit logs as JSON or CSV
pub async fn audit_export(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Query(params): Query<AuditExportParams>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let filter = audit::AuditFilter {
        user_id: params.user_id,
        action: params.action,
        category: params.category,
        from_date: params.from_date,
        to_date: params.to_date,
        ..Default::default()
    };

    let format = params.format.as_deref().unwrap_or("json");
    let data = audit::export_logs(&state.db, &filter, format)?;

    let (content_type, filename) = match format {
        "csv" => ("text/csv", "audit_logs.csv"),
        _ => ("application/json", "audit_logs.json"),
    };

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{}\"", filename),
            ),
        ],
        data,
    )
        .into_response())
}
