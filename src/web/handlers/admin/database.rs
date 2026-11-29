//! Database health dashboard and maintenance actions.

use super::*;
use crate::services::database;

pub async fn database_dashboard(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let db_path = &state.config().database.path;
    let stats = database::get_database_stats(&state.db, db_path)?;
    let analysis = database::analyze_database(&state.db, db_path)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("stats", &stats);
    ctx.insert("analysis", &analysis);

    let html = state.templates.render("admin/database/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct DatabaseActionForm {
    action: String,
}

pub async fn database_action(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Form(form): Form<DatabaseActionForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    match form.action.as_str() {
        "vacuum" => {
            database::run_vacuum(&state.db)?;
        }
        "analyze" => {
            database::run_analyze(&state.db)?;
        }
        _ => {}
    }

    Ok(Redirect::to("/admin/database").into_response())
}
