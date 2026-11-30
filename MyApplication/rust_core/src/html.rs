//! Small, dependency-light HTML helpers shared by all parsers.

use crate::api;
use regex::Regex;
use scraper::node::Node;
use scraper::{ElementRef, Html};
use std::sync::OnceLock;

#[derive(Debug, Default, Clone)]
pub struct Fragment {
    pub text: String,
    pub images: Vec<String>,
}

/// Trim and collapse whitespace while preserving meaningful line breaks.
pub fn normalize_ws(input: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut last_space = false;
    for ch in input.chars() {
        if ch == '\n' || ch == '\r' {
            let trimmed = line.trim().to_string();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
            line.clear();
            last_space = false;
        } else if ch.is_whitespace() {
            if !last_space && !line.is_empty() {
                line.push(' ');
            }
            last_space = true;
        } else {
            if last_space && !line.is_empty() && !line.ends_with(' ') {
                line.push(' ');
            }
            line.push(ch);
            last_space = false;
        }
    }
    let trimmed = line.trim().to_string();
    if !trimmed.is_empty() {
        out.push(trimmed);
    }
    out.join("\n")
}

pub fn text_of(el: ElementRef<'_>) -> String {
    normalize_ws(&el.text().collect::<Vec<_>>().join(" "))
}

pub fn direct_children<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

/// Parse an untrusted HTML fragment into plain text + ordered image URLs.
/// Text nodes and `<img>` tags are the only content we keep: everything else
/// (scripts, inline styles, event handlers) is dropped before it reaches ArkUI.
pub fn fragment(input: &str) -> Fragment {
    let doc = Html::parse_fragment(input);
    let mut raw = String::new();
    let mut images: Vec<String> = Vec::new();

    for node in doc.root_element().descendants() {
        match node.value() {
            Node::Text(text) => raw.push_str(&text.text),
            Node::Element(el) => {
                let name = el.name();
                if name == "br" || name == "p" || name == "div" || name == "li" {
                    raw.push('\n');
                }
                if name == "img" {
                    let src = el
                        .attr("data-original")
                        .or_else(|| el.attr("data-src"))
                        .or_else(|| el.attr("src"))
                        .unwrap_or("");
                    if !src.is_empty() && api::is_image_url(src) {
                        let url = api::absolute_url(src);
                        // jandan stores the resized url in `src`; keep that for
                        // list thumbnails, the viewer upgrades it on demand.
                        images.push(url);
                        raw.push_str(" [图片] ");
                    }
                }
            }
            _ => {}
        }
    }
    Fragment {
        text: clean_comment_text(&normalize_ws(&raw)),
        images,
    }
}

fn reply_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"#@\[([^\]]+)\]\d+#").expect("literal reply regex"))
}

fn page_const_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?s)const\s+PAGE\s*=\s*\{[^}]*?\bid\s*:\s*(\d+)").expect("literal PAGE regex")
    })
}

fn content_id_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"data-jd-param-content-id="(\d+)""#).expect("literal content id regex")
    })
}

/// Turn the site's `#@[nick]123456#` reply markers into readable mentions and
/// drop the `[图片]` placeholders from the plain-text representation.
pub fn clean_comment_text(text: &str) -> String {
    reply_re()
        .replace_all(text, "@$1")
        .replace("[图片]", "")
        .trim()
        .to_string()
}

/// Extract `const PAGE = { id: 26402 }` from a channel / article page.
pub fn page_id_from_html(html: &str) -> Option<String> {
    if let Some(caps) = page_const_re().captures(html) {
        return Some(caps[1].to_string());
    }
    content_id_re()
        .captures(html)
        .map(|caps| caps[1].to_string())
}

pub fn first_number(text: &str) -> i64 {
    let mut buf = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            buf.push(ch);
        } else if !buf.is_empty() {
            break;
        }
    }
    buf.parse().unwrap_or(0)
}

/// `2026-11-07T22:16:21+08:00` -> `11-07 22:16`, `2026-11-07 22:17:54` idem.
pub fn short_date(value: &str) -> String {
    if !value.is_ascii() || value.len() < 16 {
        return value.to_string();
    }
    let month = &value[5..7];
    let day = &value[8..10];
    let hour = &value[11..13];
    let minute = &value[14..16];
    if month.chars().all(|c| c.is_ascii_digit()) && day.chars().all(|c| c.is_ascii_digit()) {
        return format!("{month}-{day} {hour}:{minute}");
    }
    value.to_string()
}

pub fn truncate(value: &str, max: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max {
        return value.to_string();
    }
    let mut s: String = chars[..max].iter().collect();
    s.push('…');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_whitespace() {
        assert_eq!(normalize_ws("  a \n  b\t c  "), "a\nb c");
    }

    #[test]
    fn extracts_images_and_text() {
        let f = fragment("你好<br/><img src=\"https://img.wangmoyu.com/mw600/a.jpg\" />\n第二行");
        assert_eq!(f.images.len(), 1);
        assert!(f.text.contains("你好"));
        assert!(f.text.contains("第二行"));
    }

    #[test]
    fn discovers_page_id() {
        let html = "<script>const PAGE = {\nid: 26402  };</script>";
        assert_eq!(page_id_from_html(html), Some("26402".into()));
    }

    #[test]
    fn short_date_handles_ascii_and_localized_values() {
        assert_eq!(short_date("2026-11-07 22:16:21"), "11-07 22:16");
        assert_eq!(short_date("2026年11月07日 22:16"), "2026年11月07日 22:16");
    }
}
