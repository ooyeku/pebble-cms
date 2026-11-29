//! Tag management.

use super::*;
use crate::services::tags;

pub async fn tags_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let tags_list = tags::list_tags_with_counts(&state.db)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("tags", &tags_list);

    let html = state.templates.render("admin/tags/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn tags(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    tags_page(State(state), CurrentUser(user)).await
}

#[derive(Deserialize)]
pub struct TagForm {
    name: String,
}

pub async fn create_tag(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Form(form): Form<TagForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    tags::create_tag(&state.db, &form.name, None)?;
    Ok(Redirect::to("/admin/tags").into_response())
}

pub async fn delete_tag(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    tags::delete_tag(&state.db, id)?;

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/tags".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/tags").into_response())
    }
}

pub async fn update_tag(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Form(form): Form<TagForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    tags::update_tag(&state.db, id, &form.name, None)?;
    Ok(Redirect::to("/admin/tags").into_response())
}
