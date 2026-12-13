//! Admin panel handlers, one module per area. Shared role guards and helpers
//! live here, and every handler is re-exported so routes can keep using
//! `handlers::admin::<name>`.

// Role guards return a full `Response` as the error so handlers can `?` them;
// boxing it would only add noise at every call site.
#![allow(clippy::result_large_err)]

mod analytics;
mod audit;
mod content;
mod dashboard;
mod database;
mod media;
mod series;
mod settings;
mod snippets;
mod tags;
mod tokens;
mod users;
mod versions;
mod webhooks;

pub use analytics::*;
pub use audit::*;
pub use content::*;
pub use dashboard::*;
pub use database::*;
pub use media::*;
pub use series::*;
pub use settings::*;
pub use snippets::*;
pub use tags::*;
pub use tokens::*;
pub use users::*;
pub use versions::*;
pub use webhooks::*;

use crate::models::{
    ContentStatus, ContentType, ContentWithTags, CreateContent, UpdateContent, User, UserRole,
};
use crate::services::audit::{AuditAction, AuditCategory, AuditLogBuilder};
use crate::web::error::AppResult;
use crate::web::extractors::{AuditInfo, CurrentUser, HxRequest};
use crate::web::state::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;
use std::sync::Arc;
use tera::Context;

fn make_admin_context(state: &AppState, user: &User) -> Context {
    let config = state.config();
    let mut ctx = Context::new();
    ctx.insert("site", &config.site);
    ctx.insert("user", user);
    ctx.insert("theme", &config.theme);
    ctx.insert("theme_name", config.theme.resolved_name());
    ctx.insert("version", env!("CARGO_PKG_VERSION"));
    if config.theme.custom.has_customizations() {
        ctx.insert("theme_custom_css", &config.theme.custom.to_css_variables());
    }
    ctx
}

fn require_admin(user: &User) -> Result<(), Response> {
    if user.role != UserRole::Admin {
        Err((StatusCode::FORBIDDEN, "Admin access required").into_response())
    } else {
        Ok(())
    }
}

fn require_author_or_admin(user: &User) -> Result<(), Response> {
    if user.role == UserRole::Viewer {
        Err((StatusCode::FORBIDDEN, "Author or admin access required").into_response())
    } else {
        Ok(())
    }
}

fn require_content_owner_or_admin(user: &User, content: &ContentWithTags) -> Result<(), Response> {
    match user.role {
        UserRole::Admin => Ok(()),
        UserRole::Author if content.content.author_id == Some(user.id) => Ok(()),
        UserRole::Author => Err((
            StatusCode::FORBIDDEN,
            "You can only manage your own content",
        )
            .into_response()),
        UserRole::Viewer => {
            Err((StatusCode::FORBIDDEN, "Author or admin access required").into_response())
        }
    }
}

fn require_allowed_role_change(
    current_user: &User,
    target_user: &User,
    new_role: UserRole,
    admin_count: usize,
) -> Result<(), Response> {
    if current_user.id == target_user.id && new_role != UserRole::Admin {
        return Err((StatusCode::BAD_REQUEST, "Cannot remove your own admin role").into_response());
    }

    if target_user.role == UserRole::Admin && new_role != UserRole::Admin && admin_count <= 1 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Cannot demote the last admin account",
        )
            .into_response());
    }

    Ok(())
}

const MAX_ADMIN_PAGE: usize = 10_000;

fn content_author_filter(user: &User) -> Option<i64> {
    if user.role == UserRole::Author {
        Some(user.id)
    } else {
        None
    }
}

fn admin_page_offset(page: usize, per_page: usize) -> (usize, usize) {
    let page = page.clamp(1, MAX_ADMIN_PAGE);
    let offset = page.saturating_sub(1).saturating_mul(per_page);
    (page, offset)
}

#[derive(Deserialize)]
pub struct AdminPagination {
    #[serde(default = "default_admin_page")]
    page: usize,
}

fn default_admin_page() -> usize {
    1
}

#[cfg(test)]
mod tests {
    use super::{
        admin_page_offset, content_author_filter, require_allowed_role_change,
        require_content_owner_or_admin, ContentWithTags, StatusCode, User, UserRole,
    };
    use crate::models::{Content, ContentStatus, ContentType};

    fn test_user(id: i64, role: UserRole) -> User {
        User {
            id,
            username: format!("user{}", id),
            email: format!("user{}@example.com", id),
            password_hash: "hash".to_string(),
            role,
            created_at: "2024-01-01T00:00:00Z".to_string(),
            updated_at: "2024-01-01T00:00:00Z".to_string(),
        }
    }

    fn test_content(author_id: Option<i64>) -> ContentWithTags {
        ContentWithTags {
            content: Content {
                id: 1,
                slug: "test-post".to_string(),
                title: "Test Post".to_string(),
                content_type: ContentType::Post,
                body_markdown: String::new(),
                body_html: String::new(),
                excerpt: None,
                featured_image: None,
                status: ContentStatus::Draft,
                scheduled_at: None,
                published_at: None,
                author_id,
                metadata: serde_json::json!({}),
                created_at: "2024-01-01T00:00:00Z".to_string(),
                updated_at: "2024-01-01T00:00:00Z".to_string(),
            },
            tags: vec![],
            author: None,
        }
    }

    #[test]
    fn authors_can_only_manage_their_own_content() {
        let author = test_user(1, UserRole::Author);
        let own_content = test_content(Some(author.id));
        let other_content = test_content(Some(99));

        assert!(require_content_owner_or_admin(&author, &own_content).is_ok());
        assert_eq!(
            require_content_owner_or_admin(&author, &other_content)
                .unwrap_err()
                .status(),
            StatusCode::FORBIDDEN
        );
    }

    #[test]
    fn admins_can_manage_any_content() {
        let admin = test_user(1, UserRole::Admin);
        let other_content = test_content(Some(99));

        assert!(require_content_owner_or_admin(&admin, &other_content).is_ok());
    }

    #[test]
    fn last_admin_cannot_be_demoted() {
        let admin = test_user(1, UserRole::Admin);

        assert_eq!(
            require_allowed_role_change(&admin, &admin, UserRole::Author, 1)
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn admin_can_demote_another_admin_when_one_remains() {
        let current_admin = test_user(1, UserRole::Admin);
        let target_admin = test_user(2, UserRole::Admin);

        assert!(
            require_allowed_role_change(&current_admin, &target_admin, UserRole::Author, 2).is_ok()
        );
    }

    #[test]
    fn author_filter_applies_only_to_authors() {
        let author = test_user(7, UserRole::Author);
        let admin = test_user(1, UserRole::Admin);

        assert_eq!(content_author_filter(&author), Some(7));
        assert_eq!(content_author_filter(&admin), None);
    }

    #[test]
    fn admin_page_offset_clamps_huge_pages() {
        let (page, offset) = admin_page_offset(usize::MAX, 25);

        assert_eq!(page, 10_000);
        assert_eq!(offset, (10_000 - 1) * 25);
    }
}
