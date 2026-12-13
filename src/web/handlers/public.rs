use crate::models::{ContentType, User};
use crate::services::{content, preview, search, series, settings, tags};
use crate::web::error::AppResult;
use crate::web::extractors::OptionalUser;
use crate::web::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use std::sync::Arc;
use tera::Context;

fn make_context(state: &AppState, user: &Option<User>) -> Context {
    let config = state.config();
    let mut ctx = Context::new();
    ctx.insert("site", &config.site);
    ctx.insert("theme", &config.theme);
    ctx.insert("theme_name", config.theme.resolved_name());
    ctx.insert("user", user);
    ctx.insert("production_mode", &state.production_mode);
    if config.theme.custom.has_customizations() {
        ctx.insert("theme_custom_css", &config.theme.custom.to_css_variables());
    }
    ctx
}

const MAX_PAGE: usize = 10000;

#[derive(Deserialize)]
pub struct Pagination {
    #[serde(default = "default_page")]
    page: usize,
}

fn default_page() -> usize {
    1
}

fn clamp_page(page: usize) -> usize {
    page.clamp(1, MAX_PAGE)
}

fn truncate_query(query: &str, max_chars: usize) -> String {
    query.chars().take(max_chars).collect()
}

pub async fn index(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
) -> AppResult<Html<String>> {
    let homepage_settings = settings::get_homepage_settings(&state.db).unwrap_or_default();
    let config = state.config();
    let posts = content::list_published_content(
        &state.db,
        ContentType::Post,
        config.content.posts_per_page,
        0,
    )?;
    let pages = content::list_published_content(&state.db, ContentType::Page, 100, 0)?;

    let mut ctx = make_context(&state, &user);
    ctx.insert("posts", &posts);
    ctx.insert("pages", &pages);
    ctx.insert("homepage", &homepage_settings);
    ctx.insert("homepage_config", &config.homepage);

    let html = state.templates.render("public/index.html", &ctx)?;
    Ok(Html(html))
}

pub async fn posts(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Query(pagination): Query<Pagination>,
) -> AppResult<Html<String>> {
    let per_page = state.config().content.posts_per_page.max(1);
    let page = clamp_page(pagination.page);
    let offset = page.saturating_sub(1).saturating_mul(per_page);
    let posts = content::list_published_content(&state.db, ContentType::Post, per_page, offset)?;
    let total = content::count_content(
        &state.db,
        Some(ContentType::Post),
        Some(crate::models::ContentStatus::Published),
    )?;
    let total_pages = (total as usize).div_ceil(per_page);

    let mut ctx = make_context(&state, &user);
    ctx.insert("posts", &posts);
    ctx.insert("page", &page);
    ctx.insert("total_pages", &total_pages);

    let html = state.templates.render("public/posts.html", &ctx)?;
    Ok(Html(html))
}

pub async fn post(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let post = content::get_content_by_slug(&state.db, &slug)?;

    match post {
        Some(p)
            if p.content.content_type == ContentType::Post
                && p.content.status == crate::models::ContentStatus::Published =>
        {
            let mut ctx = make_context(&state, &user);
            // Series navigation (prev/next within a series)
            if let Ok(Some(nav)) = series::get_series_navigation(&state.db, p.content.id) {
                ctx.insert("series_nav", &nav);
            }
            ctx.insert("content", &p);

            let html = state.templates.render("public/post.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
        }
    }
}

pub async fn page(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let page = content::get_content_by_slug(&state.db, &slug)?;

    match page {
        Some(p)
            if p.content.content_type == ContentType::Page
                && p.content.status == crate::models::ContentStatus::Published =>
        {
            let mut ctx = make_context(&state, &user);
            ctx.insert("content", &p);

            let html = state.templates.render("public/page.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
        }
    }
}

pub async fn tags_page(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
) -> AppResult<Html<String>> {
    let tags_list = tags::list_published_tags_with_counts(&state.db)?;

    let mut ctx = make_context(&state, &user);
    ctx.insert("tags", &tags_list);

    let html = state.templates.render("public/tags.html", &ctx)?;
    Ok(Html(html))
}

pub async fn tags(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
) -> AppResult<Html<String>> {
    tags_page(State(state), OptionalUser(user)).await
}

pub async fn tag(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let tag = tags::get_tag_by_slug(&state.db, &slug)?;

    match tag {
        Some(t) => {
            let posts = tags::get_posts_by_tag(&state.db, &slug)?;
            if posts.is_empty() {
                let ctx = make_context(&state, &user);
                let html = state.templates.render("public/404.html", &ctx)?;
                return Ok((StatusCode::NOT_FOUND, Html(html)).into_response());
            }

            let mut ctx = make_context(&state, &user);
            ctx.insert("tag", &t);
            ctx.insert("posts", &posts);

            let html = state.templates.render("public/tag.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        None => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
        }
    }
}

#[derive(Deserialize)]
pub struct SearchQuery {
    q: Option<String>,
}

pub async fn search(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Query(query): Query<SearchQuery>,
) -> AppResult<Html<String>> {
    let results = match &query.q {
        Some(q) if !q.is_empty() => {
            // Limit query length to prevent expensive FTS queries
            let q = truncate_query(q, 200);
            search::search_content(&state.db, &q, 50)?
        }
        _ => vec![],
    };

    let mut ctx = make_context(&state, &user);
    ctx.insert("query", &query.q.clone().unwrap_or_default());
    ctx.insert("results", &results);

    let html = state.templates.render("public/search.html", &ctx)?;
    Ok(Html(html))
}

pub async fn rss_feed(State(state): State<Arc<AppState>>) -> AppResult<Response> {
    let posts = content::list_published_content(&state.db, ContentType::Post, 20, 0)?;
    let config = state.config();
    let site = &config.site;

    let mut items = String::new();
    for post in &posts {
        let pub_date = post
            .content
            .published_at
            .as_deref()
            .map(to_rfc822)
            .unwrap_or_default();
        items.push_str(&format!(
            r#"
    <item>
      <title>{}</title>
      <link>{}/posts/{}</link>
      <description><![CDATA[{}]]></description>
      <pubDate>{}</pubDate>
      <guid isPermaLink="true">{}/posts/{}</guid>
    </item>"#,
            html_escape(&post.content.title),
            site.url,
            post.content.slug,
            cdata_escape(post.content.excerpt.as_deref().unwrap_or("")),
            pub_date,
            site.url,
            post.content.slug
        ));
    }

    let rss = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>{}</title>
    <link>{}</link>
    <description>{}</description>
    <language>{}</language>
    <atom:link href="{}/feed.xml" rel="self" type="application/rss+xml"/>
    {}
  </channel>
</rss>"#,
        html_escape(&site.title),
        site.url,
        html_escape(&site.description),
        site.language,
        site.url,
        items
    );

    Ok((
        [
            (header::CONTENT_TYPE, "application/rss+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        rss,
    )
        .into_response())
}

pub async fn serve_media(
    State(state): State<Arc<AppState>>,
    Path(filename): Path<String>,
) -> AppResult<Response> {
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }

    let file_path = state.media_dir.join(&filename);

    let canonical_media = match state.media_dir.canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };

    let canonical_file = match file_path.canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };

    if !canonical_file.starts_with(&canonical_media) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }

    let content = tokio::fs::read(&file_path).await?;
    let mime = mime_guess::from_path(&filename).first_or_octet_stream();

    Ok((
        [
            (header::CONTENT_TYPE, mime.as_ref().to_string()),
            (
                header::CACHE_CONTROL,
                "public, max-age=86400, stale-while-revalidate=604800".to_string(),
            ),
        ],
        content,
    )
        .into_response())
}

pub async fn serve_css(state: State<Arc<AppState>>, Path(filename): Path<String>) -> Response {
    serve_asset(&state, &format!("css/{filename}"))
}

pub async fn serve_js(state: State<Arc<AppState>>, Path(filename): Path<String>) -> Response {
    serve_asset(&state, &format!("js/{filename}"))
}

pub async fn serve_font(state: State<Arc<AppState>>, Path(filename): Path<String>) -> Response {
    serve_asset(&state, &format!("fonts/{filename}"))
}

/// Embedded assets are linked with a content hash in the query string, so
/// they can be cached for a year. Fonts are linked from CSS without one and
/// must be renamed if their contents ever change.
fn serve_asset(state: &AppState, path: &str) -> Response {
    match state.assets.get(path) {
        Some(asset) => (
            [
                (header::CONTENT_TYPE, asset.content_type),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            asset.body.clone(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn json_feed(State(state): State<Arc<AppState>>) -> AppResult<Response> {
    let posts = content::list_published_content(&state.db, ContentType::Post, 20, 0)?;
    let config = state.config();
    let site = &config.site;

    let items: Vec<serde_json::Value> = posts
        .iter()
        .map(|post| {
            serde_json::json!({
                "id": format!("{}/posts/{}", site.url, post.content.slug),
                "url": format!("{}/posts/{}", site.url, post.content.slug),
                "title": post.content.title,
                "content_html": post.content.body_html,
                "summary": post.content.excerpt,
                "date_published": post.content.published_at,
                "authors": post.author.as_ref().map(|a| vec![serde_json::json!({"name": a.username})]).unwrap_or_default(),
                "tags": post.tags.iter().map(|t| &t.name).collect::<Vec<_>>()
            })
        })
        .collect();

    let feed = serde_json::json!({
        "version": "https://jsonfeed.org/version/1.1",
        "title": site.title,
        "home_page_url": site.url,
        "feed_url": format!("{}/feed.json", site.url),
        "description": site.description,
        "language": site.language,
        "items": items
    });

    Ok((
        [
            (header::CONTENT_TYPE, "application/feed+json; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        serde_json::to_string_pretty(&feed).unwrap_or_default(),
    )
        .into_response())
}

pub async fn sitemap(State(state): State<Arc<AppState>>) -> AppResult<Response> {
    let posts = content::list_all_published_content(&state.db, ContentType::Post)?;
    let pages = content::list_all_published_content(&state.db, ContentType::Page)?;
    let tags_list = tags::list_published_tags_with_counts(&state.db)?;
    let config = state.config();
    let site = &config.site;

    let mut urls = String::new();

    urls.push_str(&format!(
        r#"  <url>
    <loc>{}</loc>
    <changefreq>daily</changefreq>
    <priority>1.0</priority>
  </url>
"#,
        site.url
    ));

    for post in posts {
        let image_tag = post
            .content
            .featured_image
            .as_ref()
            .filter(|img| !img.is_empty())
            .map(|img| {
                format!(
                    "\n    <image:image>\n      <image:loc>{}/media/{}</image:loc>\n      <image:title>{}</image:title>\n    </image:image>",
                    site.url,
                    html_escape(img),
                    html_escape(&post.content.title)
                )
            })
            .unwrap_or_default();
        urls.push_str(&format!(
            r#"  <url>
    <loc>{}/posts/{}</loc>
    <lastmod>{}</lastmod>
    <changefreq>weekly</changefreq>
    <priority>0.8</priority>{}
  </url>
"#,
            site.url, post.content.slug, post.content.updated_at, image_tag
        ));
    }

    for page in pages {
        urls.push_str(&format!(
            r#"  <url>
    <loc>{}/pages/{}</loc>
    <lastmod>{}</lastmod>
    <changefreq>monthly</changefreq>
    <priority>0.6</priority>
  </url>
"#,
            site.url, page.content.slug, page.content.updated_at
        ));
    }

    for tag in tags_list {
        urls.push_str(&format!(
            r#"  <url>
    <loc>{}/tags/{}</loc>
    <changefreq>weekly</changefreq>
    <priority>0.5</priority>
  </url>
"#,
            site.url, tag.tag.slug
        ));
    }

    let sitemap = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"
        xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
{}
</urlset>"#,
        urls
    );

    Ok((
        [
            (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        sitemap,
    )
        .into_response())
}

/// Public series page — shows the series overview with all published items.
pub async fn series(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let s = series::get_series_by_slug(&state.db, &slug)?;

    match s {
        Some(s) if s.status == "published" => {
            let items = series::list_published_series_items(&state.db, s.id)?;
            let series_with = crate::models::SeriesWithItems { series: s, items };

            let mut ctx = make_context(&state, &user);
            ctx.insert("series", &series_with);

            let html = state.templates.render("public/series.html", &ctx)?;
            Ok(Html(html).into_response())
        }
        _ => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
        }
    }
}

/// RSS feed scoped to a single tag: /tags/:slug/feed.xml
pub async fn tag_rss_feed(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> AppResult<Response> {
    let tag = tags::get_tag_by_slug(&state.db, &slug)?;

    let tag = match tag {
        Some(t) => t,
        None => return Ok(StatusCode::NOT_FOUND.into_response()),
    };

    let posts = tags::get_posts_by_tag(&state.db, &slug)?;
    if posts.is_empty() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let config = state.config();
    let site = &config.site;

    let mut items = String::new();
    for post in posts.iter().take(20) {
        let pub_date = post
            .content
            .published_at
            .as_deref()
            .map(to_rfc822)
            .unwrap_or_default();
        items.push_str(&format!(
            r#"
    <item>
      <title>{}</title>
      <link>{}/posts/{}</link>
      <description><![CDATA[{}]]></description>
      <pubDate>{}</pubDate>
      <guid isPermaLink="true">{}/posts/{}</guid>
      <category>{}</category>
    </item>"#,
            html_escape(&post.content.title),
            site.url,
            post.content.slug,
            cdata_escape(post.content.excerpt.as_deref().unwrap_or("")),
            pub_date,
            site.url,
            post.content.slug,
            html_escape(&tag.name),
        ));
    }

    let rss = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>{} — {}</title>
    <link>{}/tags/{}</link>
    <description>Posts tagged "{}" on {}</description>
    <language>{}</language>
    <atom:link href="{}/tags/{}/feed.xml" rel="self" type="application/rss+xml"/>
    {}
  </channel>
</rss>"#,
        html_escape(&tag.name),
        html_escape(&site.title),
        site.url,
        tag.slug,
        html_escape(&tag.name),
        html_escape(&site.title),
        site.language,
        site.url,
        tag.slug,
        items
    );

    Ok((
        [
            (header::CONTENT_TYPE, "application/rss+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        rss,
    )
        .into_response())
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn cdata_escape(s: &str) -> String {
    s.replace("]]>", "]]]]><![CDATA[>")
}

/// Convert an ISO 8601 / SQLite datetime string to RFC 822 format for RSS.
fn to_rfc822(date_str: &str) -> String {
    // Try RFC 3339 first, then common SQLite formats
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str) {
        return dt.format("%a, %d %b %Y %H:%M:%S %z").to_string();
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%dT%H:%M:%S%.f") {
        return dt.format("%a, %d %b %Y %H:%M:%S +0000").to_string();
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%d %H:%M:%S") {
        return dt.format("%a, %d %b %Y %H:%M:%S +0000").to_string();
    }
    date_str.to_string()
}

/// Robots.txt — points crawlers to the sitemap.
pub async fn robots_txt(State(state): State<Arc<AppState>>) -> Response {
    let config = state.config();
    let body = format!(
        "User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n",
        config.site.url
    );
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        body,
    )
        .into_response()
}

/// Health check endpoint — returns DB status for reverse proxies and uptime monitors.
pub async fn health(State(state): State<Arc<AppState>>) -> Response {
    match state.db.health_check() {
        Ok(true) => {
            let body = serde_json::json!({
                "status": "healthy",
                "version": env!("CARGO_PKG_VERSION"),
            });
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                serde_json::to_string(&body).unwrap_or_default(),
            )
                .into_response()
        }
        _ => {
            let body = serde_json::json!({
                "status": "unhealthy",
                "version": env!("CARGO_PKG_VERSION"),
            });
            (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::CONTENT_TYPE, "application/json")],
                serde_json::to_string(&body).unwrap_or_default(),
            )
                .into_response()
        }
    }
}

/// Draft preview — serves unpublished content via a signed, time-limited token.
pub async fn draft_preview(
    State(state): State<Arc<AppState>>,
    OptionalUser(user): OptionalUser,
    Path(token): Path<String>,
) -> AppResult<Response> {
    let content_id = match preview::validate_preview_token(&state.db, &token)? {
        Some(id) => id,
        None => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            return Ok((StatusCode::NOT_FOUND, Html(html)).into_response());
        }
    };

    let item = content::get_content_by_id(&state.db, content_id)?;
    match item {
        Some(p) => {
            let mut ctx = make_context(&state, &user);
            ctx.insert("content", &p);
            ctx.insert("is_preview", &true);

            let template = match p.content.content_type {
                ContentType::Post => "public/post.html",
                ContentType::Page => "public/page.html",
                _ => "public/post.html",
            };

            let html = state.templates.render(template, &ctx)?;
            Ok(Html(html).into_response())
        }
        None => {
            let ctx = make_context(&state, &user);
            let html = state.templates.render("public/404.html", &ctx)?;
            Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{cdata_escape, truncate_query};

    #[test]
    fn truncate_query_preserves_utf8_boundaries() {
        let input = "😀".repeat(250);
        let truncated = truncate_query(&input, 200);
        assert_eq!(truncated.chars().count(), 200);
    }

    #[test]
    fn cdata_escape_splits_cdata_terminators() {
        assert_eq!(
            cdata_escape("safe ]]> unsafe"),
            "safe ]]]]><![CDATA[> unsafe"
        );
    }
}
