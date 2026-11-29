//! Content series.

use super::*;
use crate::services::{content, series};

pub async fn series_list(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let all_series = series::list_series(&state.db, 100, 0)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("series_list", &all_series);

    let html = state.templates.render("admin/series/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn new_series(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let available_posts = content::list_content(&state.db, Some(ContentType::Post), None, 200, 0)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("series", &Option::<crate::models::SeriesWithItems>::None);
    ctx.insert("is_new", &true);
    ctx.insert("available_posts", &available_posts);

    let html = state.templates.render("admin/series/form.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct SeriesForm {
    title: String,
    slug: Option<String>,
    description: Option<String>,
    status: Option<String>,
    #[serde(default)]
    items: String, // comma-separated content IDs in order
}

pub async fn create_series_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Form(form): Form<SeriesForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let status = form.status.as_deref().unwrap_or("draft");
    let description = form.description.as_deref().unwrap_or("");
    let slug = form.slug.as_deref().filter(|s| !s.is_empty());

    let series_id = series::create_series(&state.db, &form.title, slug, description, status)?;

    // Add items in order
    let item_ids: Vec<i64> = form
        .items
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect();
    for content_id in &item_ids {
        let _ = series::add_item_to_series(&state.db, series_id, *content_id);
    }

    Ok(Redirect::to("/admin/series").into_response())
}

pub async fn edit_series(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    let s = series::get_series_by_id(&state.db, id)?;
    match s {
        Some(s) => {
            let items = series::list_series_items(&state.db, id)?;
            let available_posts =
                content::list_content(&state.db, Some(ContentType::Post), None, 200, 0)?;
            let series_with = crate::models::SeriesWithItems { series: s, items };

            let mut ctx = make_admin_context(&state, &user);
            ctx.insert("series", &series_with);
            ctx.insert("is_new", &false);
            ctx.insert("available_posts", &available_posts);

            let html = state.templates.render("admin/series/form.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        None => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

pub async fn update_series_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Form(form): Form<SeriesForm>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    series::update_series(
        &state.db,
        id,
        Some(&form.title),
        form.slug.as_deref(),
        form.description.as_deref(),
        form.status.as_deref(),
    )?;

    // Reorder items — replace all items with the submitted order
    let item_ids: Vec<i64> = form
        .items
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect();

    // Remove items not in the new list, add new ones
    let current_items = series::list_series_items(&state.db, id)?;
    let current_ids: Vec<i64> = current_items.iter().map(|i| i.content_id).collect();

    // Remove items no longer in the list
    for cid in &current_ids {
        if !item_ids.contains(cid) {
            let _ = series::remove_item_from_series(&state.db, id, *cid);
        }
    }
    // Add new items
    for cid in &item_ids {
        if !current_ids.contains(cid) {
            let _ = series::add_item_to_series(&state.db, id, *cid);
        }
    }
    // Reorder
    if !item_ids.is_empty() {
        series::reorder_series_items(&state.db, id, &item_ids)?;
    }

    Ok(Redirect::to("/admin/series").into_response())
}

pub async fn delete_series_handler(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_admin(&user) {
        return Ok(e);
    }

    series::delete_series(&state.db, id)?;

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/series".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/series").into_response())
    }
}
