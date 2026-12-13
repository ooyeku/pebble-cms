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

    let list = |status: ContentStatus| {
        content::list_content_for_author(
            &state.db,
            Some(ContentType::Post),
            Some(status),
            author_id,
            5,
            0,
        )
    };
    let drafts = list(ContentStatus::Draft)?;
    let scheduled = list(ContentStatus::Scheduled)?;
    let published = list(ContentStatus::Published)?;
    let count = |status: ContentStatus| {
        content::count_content_for_author(
            &state.db,
            Some(ContentType::Post),
            Some(status),
            author_id,
        )
    };
    let draft_count = count(ContentStatus::Draft)?;
    let scheduled_count = count(ContentStatus::Scheduled)?;
    let published_post_count = count(ContentStatus::Published)?;
    let database_bytes = std::fs::metadata(&state.config().database.path)
        .map(|m| m.len())
        .ok();

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("recent_posts", &recent_posts);
    ctx.insert("post_count", &post_count);
    ctx.insert("page_count", &page_count);
    ctx.insert("published_count", &published_count);
    ctx.insert("snippet_count", &snippet_count);
    ctx.insert("series_count", &series_count);
    ctx.insert("drafts", &drafts);
    ctx.insert("scheduled", &scheduled);
    ctx.insert("published", &published);
    ctx.insert("draft_count", &draft_count);
    ctx.insert("scheduled_count", &scheduled_count);
    ctx.insert("published_post_count", &published_post_count);
    ctx.insert("database_bytes", &database_bytes);

    let html = state.templates.render("admin/dashboard.html", &ctx)?;
    Ok(Html(html))
}
