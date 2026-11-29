//! Posts and pages: list, create, edit, delete, bulk actions and draft previews.

use super::*;
use crate::services::{audit, content, preview, tags, webhook};

pub async fn posts(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Query(pagination): Query<AdminPagination>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let per_page = 50;
    let (page, offset) = admin_page_offset(pagination.page, per_page);
    let author_id = content_author_filter(&user);
    let posts = content::list_content_for_author(
        &state.db,
        Some(ContentType::Post),
        None,
        author_id,
        per_page,
        offset,
    )?;
    let total =
        content::count_content_for_author(&state.db, Some(ContentType::Post), None, author_id)?;
    let total_pages = (total as usize).div_ceil(per_page);

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("posts", &posts);
    ctx.insert("page", &page);
    ctx.insert("total_pages", &total_pages);

    let html = state.templates.render("admin/posts/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn new_post(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let all_tags = tags::list_tags(&state.db)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("content", &Option::<crate::models::ContentWithTags>::None);
    ctx.insert("all_tags", &all_tags);
    ctx.insert("is_new", &true);
    ctx.insert("content_type", "post");

    let html = state.templates.render("admin/posts/form.html", &ctx)?;
    Ok(Html(html).into_response())
}

#[derive(Deserialize)]
pub struct ContentForm {
    title: String,
    slug: Option<String>,
    body_markdown: String,
    excerpt: Option<String>,
    status: String,
    scheduled_at: Option<String>,
    #[serde(default)]
    tags: String,
    // SEO fields
    meta_title: Option<String>,
    meta_description: Option<String>,
    canonical_url: Option<String>,
    // Custom code fields (for pages)
    #[serde(default)]
    custom_html: Option<String>,
    #[serde(default)]
    custom_css: Option<String>,
    #[serde(default)]
    custom_js: Option<String>,
    #[serde(default)]
    use_custom_code: Option<String>,
}

fn metadata_string_value(value: Option<&String>) -> serde_json::Value {
    match value.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(value) => serde_json::json!(value),
        None => serde_json::Value::Null,
    }
}

fn build_seo_metadata(form: &ContentForm) -> serde_json::Value {
    let mut metadata = serde_json::json!({});
    metadata["meta_title"] = metadata_string_value(form.meta_title.as_ref());
    metadata["meta_description"] = metadata_string_value(form.meta_description.as_ref());
    metadata["canonical_url"] = metadata_string_value(form.canonical_url.as_ref());
    metadata
}

fn build_page_metadata(form: &ContentForm) -> serde_json::Value {
    let mut metadata = build_seo_metadata(form);

    metadata["custom_html"] = metadata_string_value(form.custom_html.as_ref());
    metadata["custom_css"] = metadata_string_value(form.custom_css.as_ref());
    metadata["custom_js"] = metadata_string_value(form.custom_js.as_ref());
    // use_custom_code: "only" = only custom code, empty/none = markdown only
    metadata["use_custom_code"] = metadata_string_value(form.use_custom_code.as_ref());

    metadata
}

pub async fn create_post(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(_is_htmx): HxRequest,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let tags: Vec<String> = form
        .tags
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let input = CreateContent {
        title: form.title.clone(),
        slug: form.slug.clone().filter(|s| !s.is_empty()),
        content_type: ContentType::Post,
        body_markdown: form.body_markdown.clone(),
        excerpt: form.excerpt.clone().filter(|s| !s.is_empty()),
        featured_image: None,
        status: form.status.parse().unwrap_or(ContentStatus::Draft),
        scheduled_at: form.scheduled_at.clone().filter(|s| !s.is_empty()),
        tags,
        metadata: Some(build_seo_metadata(&form)),
    };

    let content_id = content::create_content(
        &state.db,
        input,
        Some(user.id),
        state.config().content.excerpt_length,
    )?;

    // Fire webhooks
    if form.status == "published" {
        webhook::fire_webhooks(
            &state.db,
            "content.published",
            serde_json::json!({ "id": content_id, "title": form.title, "type": "post" }),
        );
    }

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Create, AuditCategory::Content).entity(
            "post",
            content_id,
            Some(&form.title),
        ),
    );

    Ok(Redirect::to("/admin/posts").into_response())
}

pub async fn edit_post(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let post = content::get_content_by_id(&state.db, id)?;

    match post {
        Some(p) if p.content.content_type == ContentType::Post => {
            if let Err(e) = require_content_owner_or_admin(&user, &p) {
                return Ok(e);
            }

            let all_tags = tags::list_tags(&state.db)?;

            let mut ctx = make_admin_context(&state, &user);
            ctx.insert("content", &p);
            ctx.insert("all_tags", &all_tags);
            ctx.insert("is_new", &false);
            ctx.insert("content_type", "post");

            let html = state.templates.render("admin/posts/form.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

pub async fn update_post(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(_is_htmx): HxRequest,
    Path(id): Path<i64>,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let post = content::get_content_by_id(&state.db, id)?;
    match post {
        Some(ref p) if p.content.content_type == ContentType::Post => {
            if let Err(e) = require_content_owner_or_admin(&user, p) {
                return Ok(e);
            }
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    }

    let tags: Vec<String> = form
        .tags
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let input = UpdateContent {
        title: Some(form.title.clone()),
        slug: form.slug.clone().filter(|s| !s.is_empty()),
        body_markdown: Some(form.body_markdown.clone()),
        excerpt: form.excerpt.clone(),
        featured_image: None,
        status: Some(form.status.parse().unwrap_or(ContentStatus::Draft)),
        scheduled_at: form.scheduled_at.clone().filter(|s| !s.is_empty()),
        tags: Some(tags),
        metadata: Some(build_seo_metadata(&form)),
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

    // Fire webhooks
    webhook::fire_webhooks(
        &state.db,
        "content.updated",
        serde_json::json!({ "id": id, "title": form.title, "type": "post" }),
    );

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Update, AuditCategory::Content).entity(
            "post",
            id,
            Some(&form.title),
        ),
    );

    Ok(Redirect::to("/admin/posts").into_response())
}

pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let post = content::get_content_by_id(&state.db, id)?;
    let title = match post {
        Some(p) if p.content.content_type == ContentType::Post => {
            if let Err(e) = require_content_owner_or_admin(&user, &p) {
                return Ok(e);
            }
            p.content.title
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };

    content::delete_content(&state.db, id)?;

    // Fire webhooks
    webhook::fire_webhooks(
        &state.db,
        "content.deleted",
        serde_json::json!({ "id": id, "title": title, "type": "post" }),
    );

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Delete, AuditCategory::Content).entity(
            "post",
            id,
            Some(&title),
        ),
    );

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/posts".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/posts").into_response())
    }
}

pub async fn pages(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Query(pagination): Query<AdminPagination>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let per_page = 50;
    let (page, offset) = admin_page_offset(pagination.page, per_page);
    let author_id = content_author_filter(&user);
    let pages = content::list_content_for_author(
        &state.db,
        Some(ContentType::Page),
        None,
        author_id,
        per_page,
        offset,
    )?;
    let total =
        content::count_content_for_author(&state.db, Some(ContentType::Page), None, author_id)?;
    let total_pages = (total as usize).div_ceil(per_page);

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("pages", &pages);
    ctx.insert("page", &page);
    ctx.insert("total_pages", &total_pages);

    let html = state.templates.render("admin/pages/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn new_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("content", &Option::<crate::models::ContentWithTags>::None);
    ctx.insert("is_new", &true);
    ctx.insert("content_type", "page");

    let html = state.templates.render("admin/pages/form.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn create_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(is_htmx): HxRequest,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let input = CreateContent {
        title: form.title.clone(),
        slug: form.slug.clone().filter(|s| !s.is_empty()),
        content_type: ContentType::Page,
        body_markdown: form.body_markdown.clone(),
        excerpt: form.excerpt.clone().filter(|s| !s.is_empty()),
        featured_image: None,
        status: form.status.parse().unwrap_or(ContentStatus::Draft),
        scheduled_at: form.scheduled_at.clone().filter(|s| !s.is_empty()),
        tags: vec![],
        metadata: Some(build_page_metadata(&form)),
    };

    let id = content::create_content(
        &state.db,
        input,
        Some(user.id),
        state.config().content.excerpt_length,
    )?;

    // Fire webhooks
    if form.status == "published" {
        webhook::fire_webhooks(
            &state.db,
            "content.published",
            serde_json::json!({ "id": id, "title": form.title, "type": "page" }),
        );
    }

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Create, AuditCategory::Content).entity(
            "page",
            id,
            Some(&form.title),
        ),
    );

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                format!("/admin/pages/{}/edit", id),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to(&format!("/admin/pages/{}/edit", id)).into_response())
    }
}

pub async fn edit_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let page = content::get_content_by_id(&state.db, id)?;

    match page {
        Some(p) if p.content.content_type == ContentType::Page => {
            if let Err(e) = require_content_owner_or_admin(&user, &p) {
                return Ok(e);
            }

            let mut ctx = make_admin_context(&state, &user);
            ctx.insert("content", &p);
            ctx.insert("is_new", &false);
            ctx.insert("content_type", "page");

            let html = state.templates.render("admin/pages/form.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

pub async fn update_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
    Form(form): Form<ContentForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let page = content::get_content_by_id(&state.db, id)?;
    match page {
        Some(ref p) if p.content.content_type == ContentType::Page => {
            if let Err(e) = require_content_owner_or_admin(&user, p) {
                return Ok(e);
            }
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    }

    let input = UpdateContent {
        title: Some(form.title.clone()),
        slug: form.slug.clone().filter(|s| !s.is_empty()),
        body_markdown: Some(form.body_markdown.clone()),
        excerpt: form.excerpt.clone(),
        featured_image: None,
        status: Some(form.status.parse().unwrap_or(ContentStatus::Draft)),
        scheduled_at: form.scheduled_at.clone().filter(|s| !s.is_empty()),
        tags: None,
        metadata: Some(build_page_metadata(&form)),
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

    // Fire webhooks
    webhook::fire_webhooks(
        &state.db,
        "content.updated",
        serde_json::json!({ "id": id, "title": form.title, "type": "page" }),
    );

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Update, AuditCategory::Content).entity(
            "page",
            id,
            Some(&form.title),
        ),
    );

    if is_htmx {
        let mut ctx = Context::new();
        ctx.insert("message", "Page saved successfully");
        ctx.insert("type", "success");
        let html = state.templates.render("htmx/flash.html", &ctx)?;
        Ok(Html(html).into_response())
    } else {
        Ok(Redirect::to(&format!("/admin/pages/{}/edit", id)).into_response())
    }
}

pub async fn delete_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let page = content::get_content_by_id(&state.db, id)?;
    let title = match page {
        Some(p) if p.content.content_type == ContentType::Page => {
            if let Err(e) = require_content_owner_or_admin(&user, &p) {
                return Ok(e);
            }
            p.content.title
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };

    content::delete_content(&state.db, id)?;

    // Fire webhooks
    webhook::fire_webhooks(
        &state.db,
        "content.deleted",
        serde_json::json!({ "id": id, "title": title, "type": "page" }),
    );

    // Audit log
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Delete, AuditCategory::Content).entity(
            "page",
            id,
            Some(&title),
        ),
    );

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/pages".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/pages").into_response())
    }
}

#[derive(Deserialize)]
pub struct BulkActionForm {
    action: String,
    #[serde(default)]
    ids: String, // comma-separated content IDs
}

pub async fn bulk_action(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    AuditInfo(mut audit_ctx): AuditInfo,
    Form(form): Form<BulkActionForm>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let ids: Vec<i64> = form
        .ids
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect();

    if ids.is_empty() {
        return Ok(Redirect::to("/admin/posts").into_response());
    }

    if user.role != UserRole::Admin {
        for id in &ids {
            if let Some(item) = content::get_content_by_id(&state.db, *id)? {
                if let Err(e) = require_content_owner_or_admin(&user, &item) {
                    return Ok(e);
                }
            }
        }
    }

    let action_label = form.action.clone();

    match form.action.as_str() {
        "publish" => {
            for id in &ids {
                let _ = content::update_content(
                    &state.db,
                    *id,
                    UpdateContent {
                        status: Some(ContentStatus::Published),
                        ..Default::default()
                    },
                    state.config().content.excerpt_length,
                    Some(user.id),
                    state.config().content.version_retention,
                );
            }
        }
        "draft" => {
            for id in &ids {
                let _ = content::update_content(
                    &state.db,
                    *id,
                    UpdateContent {
                        status: Some(ContentStatus::Draft),
                        ..Default::default()
                    },
                    state.config().content.excerpt_length,
                    Some(user.id),
                    state.config().content.version_retention,
                );
            }
        }
        "archive" => {
            for id in &ids {
                let _ = content::update_content(
                    &state.db,
                    *id,
                    UpdateContent {
                        status: Some(ContentStatus::Archived),
                        ..Default::default()
                    },
                    state.config().content.excerpt_length,
                    Some(user.id),
                    state.config().content.version_retention,
                );
            }
        }
        "delete" => {
            for id in &ids {
                let _ = content::delete_content(&state.db, *id);
            }
        }
        _ => {}
    }

    // Audit log for bulk action
    audit_ctx.user_id = Some(user.id);
    audit_ctx.username = Some(user.username.clone());
    audit_ctx.user_role = Some(format!("{:?}", user.role));
    let _ = audit::log(
        &state.db,
        &audit_ctx,
        AuditLogBuilder::new(AuditAction::Update, AuditCategory::Content)
            .metadata_value("bulk_action", serde_json::json!(action_label))
            .metadata_value("affected_ids", serde_json::json!(ids)),
    );

    Ok(Redirect::to("/admin/posts").into_response())
}

/// Generate a time-limited preview token for sharing draft content.
pub async fn generate_preview_token(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let item = content::get_content_by_id(&state.db, id)?;
    let item = match item {
        Some(item) => item,
        None => return Ok((StatusCode::NOT_FOUND, "Content not found").into_response()),
    };

    if let Err(e) = require_content_owner_or_admin(&user, &item) {
        return Ok(e);
    }

    let token = preview::generate_preview_token(&state.db, id)?;
    let config = state.config();
    let preview_url = format!("{}/preview/{}", config.site.url, token);

    Ok(axum::Json(serde_json::json!({
        "preview_url": preview_url,
        "expires_in_seconds": 3600,
    }))
    .into_response())
}
