//! Stylesheets, scripts and fonts compiled into the binary.
//!
//! Stylesheets are assembled once at startup: one bundle per built-in theme
//! for the public site and one for the admin. Every asset gets a short
//! content hash so templates can link to `/css/site-pebble.css?v=1a2b3c4d`
//! and the response can be cached for a year.

use axum::body::Bytes;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tera::{Function, Value};

use crate::config::ThemeConfig;

const FONTS: &str = include_str!("../../templates/css/_fonts.css");
const VARIABLES: &str = include_str!("../../templates/css/_variables.css");
const RESET: &str = include_str!("../../templates/css/_reset.css");
const TYPOGRAPHY: &str = include_str!("../../templates/css/_typography.css");
const LAYOUT: &str = include_str!("../../templates/css/_layout.css");
const COMPONENTS: &str = include_str!("../../templates/css/_components.css");
const PUBLIC: &str = include_str!("../../templates/css/public.css");
const ADMIN: &str = include_str!("../../templates/css/admin.css");

fn theme_css(theme: &str) -> Option<&'static str> {
    match theme {
        "basalt" => Some(include_str!("../../templates/css/themes/basalt.css")),
        "chalk" => Some(include_str!("../../templates/css/themes/chalk.css")),
        "folio" => Some(include_str!("../../templates/css/themes/folio.css")),
        _ => None,
    }
}

/// Themes that set their own type stack and should not load the bundled fonts.
fn uses_bundled_fonts(theme: &str) -> bool {
    theme != "chalk"
}

pub struct Asset {
    pub content_type: &'static str,
    pub body: Bytes,
    pub version: String,
}

/// Every embedded asset, keyed by its path below the site root
/// (for example `css/admin.css` or `js/theme.js`).
pub struct Assets {
    files: HashMap<String, Asset>,
}

impl Assets {
    pub fn new() -> Self {
        let mut assets = Self {
            files: HashMap::new(),
        };

        for theme in ThemeConfig::AVAILABLE_THEMES {
            let mut parts: Vec<&str> = Vec::new();
            if uses_bundled_fonts(theme) {
                parts.push(FONTS);
            }
            parts.extend([VARIABLES, RESET, TYPOGRAPHY, LAYOUT, COMPONENTS, PUBLIC]);
            if let Some(css) = theme_css(theme) {
                parts.push(css);
            }
            assets.add_css(&format!("css/site-{theme}.css"), &parts);
        }
        assets.add_css(
            "css/admin.css",
            &[
                FONTS, VARIABLES, RESET, TYPOGRAPHY, LAYOUT, COMPONENTS, ADMIN,
            ],
        );

        let js = "application/javascript; charset=utf-8";
        assets.add_static(
            "js/theme.js",
            js,
            include_bytes!("../../templates/js/theme.js"),
        );
        assets.add_static(
            "js/admin.js",
            js,
            include_bytes!("../../templates/js/admin.js"),
        );
        assets.add_static(
            "js/htmx.min.js",
            js,
            include_bytes!("../../templates/js/htmx.min.js"),
        );

        let woff2 = "font/woff2";
        assets.add_static(
            "fonts/recursive.woff2",
            woff2,
            include_bytes!("../../templates/fonts/recursive.woff2"),
        );
        assets.add_static(
            "fonts/literata.woff2",
            woff2,
            include_bytes!("../../templates/fonts/literata.woff2"),
        );
        assets.add_static(
            "fonts/literata-italic.woff2",
            woff2,
            include_bytes!("../../templates/fonts/literata-italic.woff2"),
        );

        assets
    }

    fn add_css(&mut self, path: &str, parts: &[&str]) {
        let css = parts.join("\n");
        self.insert(path, "text/css; charset=utf-8", Bytes::from(css));
    }

    fn add_static(&mut self, path: &str, content_type: &'static str, body: &'static [u8]) {
        self.insert(path, content_type, Bytes::from_static(body));
    }

    fn insert(&mut self, path: &str, content_type: &'static str, body: Bytes) {
        let digest = Sha256::digest(&body);
        let version = hex::encode(&digest[..4]);
        self.files.insert(
            path.to_string(),
            Asset {
                content_type,
                body,
                version,
            },
        );
    }

    pub fn get(&self, path: &str) -> Option<&Asset> {
        self.files.get(path)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Asset)> {
        self.files.iter()
    }

    /// The URL to link to from a page, with a cache-busting version.
    pub fn url(&self, path: &str) -> String {
        match self.files.get(path) {
            Some(asset) => format!("/{path}?v={}", asset.version),
            None => format!("/{path}"),
        }
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::new()
    }
}

/// Tera function `asset(path="js/theme.js")` that returns the versioned URL.
pub struct AssetUrl(pub Arc<Assets>);

impl Function for AssetUrl {
    fn call(&self, args: &HashMap<String, Value>) -> tera::Result<Value> {
        let path = args
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| tera::Error::msg("asset() needs a `path` argument"))?;
        if self.0.get(path).is_none() {
            return Err(tera::Error::msg(format!("unknown asset: {path}")));
        }
        Ok(Value::String(self.0.url(path)))
    }

    fn is_safe(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_a_stylesheet() {
        let assets = Assets::new();
        for theme in ThemeConfig::AVAILABLE_THEMES {
            let path = format!("css/site-{theme}.css");
            let asset = assets.get(&path).expect("missing theme stylesheet");
            assert_eq!(asset.content_type, "text/css; charset=utf-8");
            assert_eq!(asset.version.len(), 8);
        }
        assert!(assets.get("css/admin.css").is_some());
    }

    #[test]
    fn chalk_skips_bundled_fonts() {
        let assets = Assets::new();
        let chalk = assets.get("css/site-chalk.css").unwrap();
        let pebble = assets.get("css/site-pebble.css").unwrap();
        let has_font_face = |a: &Asset| String::from_utf8_lossy(&a.body).contains("@font-face");
        assert!(!has_font_face(chalk));
        assert!(has_font_face(pebble));
    }

    #[test]
    fn urls_carry_the_content_version() {
        let assets = Assets::new();
        let url = assets.url("js/theme.js");
        let version = &assets.get("js/theme.js").unwrap().version;
        assert_eq!(url, format!("/js/theme.js?v={version}"));
    }
}
