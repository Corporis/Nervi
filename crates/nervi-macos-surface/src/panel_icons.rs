use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub(crate) struct PanelIcons;

/// Nervi's mark, for Settings' sidebar and About.
const LOGO: &[u8] = include_bytes!("../assets/Assets.xcassets/Logo.imageset/Logo-256.png");

impl AssetSource for PanelIcons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "logo.png" {
            return Ok(Some(Cow::Borrowed(LOGO)));
        }
        let svg: &str = match path {
            "running.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1.15a6.85 6.85 0 1 0 0 13.7 6.85 6.85 0 0 0 0-13.7zM6.7 5.15c0-.4.44-.64.78-.43l4.15 2.55a.5.5 0 0 1 0 .86L7.48 10.7a.5.5 0 0 1-.78-.43V5.15z"/></svg>"#
            }
            "attention.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1.15a6.85 6.85 0 1 0 0 13.7 6.85 6.85 0 0 0 0-13.7zM7.2 4.7h1.6v4.15H7.2V4.7zm.8 6.55a.95.95 0 1 1 0-1.9.95.95 0 0 1 0 1.9z" fill-rule="evenodd"/></svg>"#
            }
            "group.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M2.2 4.2h11.6M2.2 8h8M2.2 11.8h5" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round"/></svg>"#
            }
            "refresh.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.4-3.4M13 2.6V6h-3.4" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "clear.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3.2 4.4h9.6M6.2 4.3V3h3.6v1.3M4.4 4.4l.55 8.2h6.1l.55-8.2M6.7 6.6v4M9.3 6.6v4" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "right.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M6 3.5 11 8 6 12.5" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "down.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3.5 6 8 11 12.5 6" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "settings.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M6.9 2.1h2.2l.5 1.8 1 .6 1.8-.5 1.1 1.9-1.3 1.4v1.4l1.3 1.4-1.1 1.9-1.8-.5-1 .6-.5 1.8H6.9l-.5-1.8-1-.6-1.8.5-1.1-1.9 1.3-1.4V7.3L2.5 5.9 3.6 4l1.8.5 1-.6z" fill="none" stroke="black" stroke-width="1.2"/><circle cx="8" cy="8" r="1.6" fill="none" stroke="black" stroke-width="1.2"/></svg>"#
            }
            "resize.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M4 13 13 4M8 13l5-5M12 13l1-1" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round"/></svg>"#
            }
            "open.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M7 3H4.2A1.2 1.2 0 0 0 3 4.2v7.6A1.2 1.2 0 0 0 4.2 13h7.6a1.2 1.2 0 0 0 1.2-1.2V9M9.5 3H13v3.5M13 3 7.6 8.4" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "copy.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="5.3" y="5.3" width="7.7" height="7.7" rx="1.3" fill="none" stroke="black" stroke-width="1.4"/><path d="M10.7 3.6V3.9M3 10.7V4.3A1.3 1.3 0 0 1 4.3 3h6.3" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round"/></svg>"#
            }
            "log.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M4.2 2h5.3L12.8 5.3v8.5H4.2zM9.3 2v3.5h3.5M6.2 8.3h4.6M6.2 10.8h4.6" fill="none" stroke="black" stroke-width="1.3" stroke-linejoin="round"/></svg>"#
            }
            "offline.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1.8 6.2a9 9 0 0 1 12.4 0M4 8.6a6 6 0 0 1 8 0M6.2 10.9a3 3 0 0 1 3.6 0M2.5 2.5l11 11" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round"/><circle cx="8" cy="13" r="1"/></svg>"#
            }
            "pulse.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 8.5h3l1.6-4 2.6 8 2-6 1.2 2H15" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "ribbon.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="1.5" y="5.5" width="13" height="5" rx="2.5"/></svg>"#
            }
            "connect.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M4.2 11 8 4.6l3.8 6.4H4.2" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><circle cx="8" cy="4" r="1.9"/><circle cx="3.6" cy="11.6" r="1.9"/><circle cx="12.4" cy="11.6" r="1.9"/></svg>"#
            }
            "desktop.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="1.8" y="2.5" width="12.4" height="8.6" rx="1.3" fill="none" stroke="black" stroke-width="1.4"/><path d="M5.5 13.6h5M8 11.2v2.4" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round"/></svg>"#
            }
            "palette.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1.6a6.4 6.4 0 1 0 0 12.8c.9 0 1.3-.6 1.1-1.3-.3-.9.2-1.7 1.2-1.7h1.6c1.6 0 2.5-1.2 2.5-2.7C14.4 4.6 11.6 1.6 8 1.6z"/><g fill="white"><circle cx="4.6" cy="7.6" r="1.1"/><circle cx="6.6" cy="4.6" r="1.1"/><circle cx="10" cy="4.7" r="1.1"/></g></svg>"#
            }
            "bell.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1.8a4.2 4.2 0 0 0-4.2 4.2v2.6L2.6 11v.8h10.8V11l-1.2-2.4V6A4.2 4.2 0 0 0 8 1.8zM6.4 12.8a1.6 1.6 0 0 0 3.2 0z"/></svg>"#
            }
            "info.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="4.2" r="1.3"/><path d="M6.4 6.8h2.4v5.6h1.2v1.2H6.2v-1.2h1.2V8H6.4z"/></svg>"#
            }
            "updown.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M4.5 6 8 2.5 11.5 6M4.5 10 8 13.5 11.5 10" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "check.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3 8.5 6.5 12 13 4" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            }
            "minus.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3 8h10" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"/></svg>"#
            }
            "plus.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3 8h10M8 3v10" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"/></svg>"#
            }
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
