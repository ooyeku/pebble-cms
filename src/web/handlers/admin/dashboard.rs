//! Admin dashboard.

use super::*;
use crate::services::{content, series};

pub async fn dashboard(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Html<String>> {
    let author_id = content_author_filter(&user);
    let recent_posts = content::list_content_for_author(
        &state.db,
        Some(ContentType::Post),
        None,
        author_id,
        5,
        0,
    )?;
    let post_count =
        content::count_content_for_author(&state.db, Some(ContentType::Post), None, author_id)?;
    let page_count =
        content::count_content_for_author(&state.db, Some(ContentType::Page), None, author_id)?;
    let published_count = content::count_content_for_author(
        &state.db,
        None,
        Some(ContentStatus::Published),
        author_id,
    )?;
    let snippet_count =
        content::count_content_for_author(&state.db, Some(ContentType::Snippet), None, author_id)?;
    let series_count = if user.role == UserRole::Admin {
        series::list_series(&state.db, 1000, 0)
            .map(|s| s.len() as i64)
            .unwrap_or(0)
    } else {
        0
    };

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("recent_posts", &recent_posts);
    ctx.insert("post_count", &post_count);
    ctx.insert("page_count", &page_count);
    ctx.insert("published_count", &published_count);
    ctx.insert("snippet_count", &snippet_count);
    ctx.insert("series_count", &series_count);

    let html = state.templates.render("admin/dashboard.html", &ctx)?;
    Ok(Html(html))
}
