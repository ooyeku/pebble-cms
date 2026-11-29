//! Reusable snippets.

use super::*;
use crate::services::content;

pub async fn snippets(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let snippets = content::list_content_for_author(
        &state.db,
        Some(ContentType::Snippet),
        None,
        content_author_filter(&user),
        100,
        0,
    )?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("snippets", &snippets);

    let html = state.templates.render("admin/snippets/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn new_snippet(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("content", &Option::<crate::models::ContentWithTags>::None);
    ctx.insert("is_new", &true);
    ctx.insert("content_type", "snippet");

    let html = state.templates.render("admin/snippets/form.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct SnippetForm {
    title: String,
    slug: Option<String>,
    body_markdown: String,
}

pub async fn create_snippet(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Form(form): Form<SnippetForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let input = CreateContent {
        title: form.title.clone(),
        slug: form.slug.filter(|s| !s.is_empty()),
        content_type: ContentType::Snippet,
        body_markdown: form.body_markdown,
        excerpt: None,
        featured_image: None,
        status: ContentStatus::Published,
        scheduled_at: None,
        tags: vec![],
        metadata: None,
    };

    content::create_content(
        &state.db,
        input,
        Some(user.id),
        state.config().content.excerpt_length,
    )?;

    Ok(Redirect::to("/admin/snippets").into_response())
}

pub async fn edit_snippet(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let snippet = content::get_content_by_id(&state.db, id)?;

    match snippet {
        Some(s) if s.content.content_type == ContentType::Snippet => {
            if let Err(e) = require_content_owner_or_admin(&user, &s) {
                return Ok(e);
            }

            let mut ctx = make_admin_context(&state, &user);
            ctx.insert("content", &s);
            ctx.insert("is_new", &false);
            ctx.insert("content_type", "snippet");

            let html = state.templates.render("admin/snippets/form.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

pub async fn update_snippet(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Form(form): Form<SnippetForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let snippet = content::get_content_by_id(&state.db, id)?;
    match snippet {
        Some(ref s) if s.content.content_type == ContentType::Snippet => {
            if let Err(e) = require_content_owner_or_admin(&user, s) {
                return Ok(e);
            }
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    }

    let input = UpdateContent {
        title: Some(form.title),
        slug: form.slug,
        body_markdown: Some(form.body_markdown),
        excerpt: None,
        featured_image: None,
        status: Some(ContentStatus::Published),
        scheduled_at: None,
        tags: None,
        metadata: None,
    };

    let config = state.config();
    content::update_content(
        &state.db,
        id,
        input,
        config.content.excerpt_length,
        Some(user.id),
        config.content.version_retention,
    )?;

    Ok(Redirect::to("/admin/snippets").into_response())
}

pub async fn delete_snippet(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let snippet = content::get_content_by_id(&state.db, id)?;
    match snippet {
        Some(ref s) if s.content.content_type == ContentType::Snippet => {
            if let Err(e) = require_content_owner_or_admin(&user, s) {
                return Ok(e);
            }
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    }

    content::delete_content(&state.db, id)?;

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/snippets".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/snippets").into_response())
    }
}
