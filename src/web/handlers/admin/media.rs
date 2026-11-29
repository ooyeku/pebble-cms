//! Media library.

use super::*;
use crate::services::{media, webhook};

pub async fn media_page(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let media_list = media::list_media(&state.db, 100, 0)?;

    let mut ctx = make_admin_context(&state, &user);
    ctx.insert("media", &media_list);

    let html = state.templates.render("admin/media/index.html", &ctx)?;
    Ok(Html(html).into_response())
}

pub async fn media(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
) -> AppResult<Response> {
    media_page(State(state), CurrentUser(user)).await
}

pub async fn upload_media(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    mut multipart: Multipart,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    let rate_key = format!("upload:{}", user.id);
    let max_upload = state.config().media.max_upload_bytes();

    while let Some(mut field) = multipart.next_field().await? {
        if !state.upload_rate_limiter.check(&rate_key) {
            return Ok((
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                "Too many uploads. Please wait before uploading more files.",
            )
                .into_response());
        }
        state.upload_rate_limiter.record_attempt(&rate_key);

        let name = field.file_name().unwrap_or("unknown").to_string();
        let content_type = field
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();
        let mut data = Vec::new();

        while let Some(chunk) = field.chunk().await? {
            if data.len().saturating_add(chunk.len()) > max_upload {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    format!("File '{}' exceeds the maximum upload size", name),
                )
                    .into_response());
            }
            data.extend_from_slice(&chunk);
        }

        if data.len() > max_upload {
            return Ok((
                StatusCode::BAD_REQUEST,
                format!("File '{}' exceeds the maximum upload size", name),
            )
                .into_response());
        }

        media::upload_media(
            &state.db,
            &state.media_dir,
            &name,
            &content_type,
            &data,
            Some(user.id),
        )?;

        // Fire webhooks
        webhook::fire_webhooks(
            &state.db,
            "media.uploaded",
            serde_json::json!({ "filename": name, "content_type": content_type }),
        );
    }

    Ok(Redirect::to("/admin/media").into_response())
}

pub async fn delete_media(
    State(state): State<Arc<AppState>>,
    CurrentUser(user): CurrentUser,
    HxRequest(is_htmx): HxRequest,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    if let Err(e) = require_author_or_admin(&user) {
        return Ok(e);
    }

    media::delete_media(&state.db, &state.media_dir, id)?;

    // Fire webhooks
    webhook::fire_webhooks(&state.db, "media.deleted", serde_json::json!({ "id": id }));

    if is_htmx {
        Ok((
            [(
                header::HeaderName::from_static("hx-redirect"),
                "/admin/media".to_string(),
            )],
            "",
        )
            .into_response())
    } else {
        Ok(Redirect::to("/admin/media").into_response())
    }
}
