//! Site endpoints and URL construction. Selectors live in `parse.rs`; keeping
//! the endpoints here makes upstream changes a single-file edit.

use crate::model::Channel;
use std::time::{SystemTime, UNIX_EPOCH};

pub const BASE: &str = "https://jandan.net";
pub const CDN_LINE: &str = "default";
pub const USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 12; HarmonyOS) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Mobile Safari/537.36";

/// Channels requested by the product spec. The page ids are the WordPress page
/// ids found in `const PAGE = { id: ... }` on each channel page; if the site
/// changes them, `parse::parse_channel_meta` re-discovers them at runtime.
pub fn channels() -> Vec<Channel> {
    vec![
        Channel {
            id: "news".into(),
            name: "新鲜事".into(),
            path: "/".into(),
            page_id: String::new(),
            kind: "html".into(),
        },
        Channel {
            id: "pic".into(),
            name: "无聊图".into(),
            path: "/pic".into(),
            page_id: "26402".into(),
            kind: "api".into(),
        },
        Channel {
            id: "girls".into(),
            name: "女装".into(),
            // The site split the old 妹子图 channel: /ooxx is now "随手拍"
            // (page 21183) while "女装" lives at /beauty (page 108629).
            path: "/beauty".into(),
            page_id: "108629".into(),
            kind: "api".into(),
        },
        Channel {
            id: "treehole".into(),
            name: "树洞".into(),
            path: "/treehole".into(),
            page_id: "102312".into(),
            kind: "api".into(),
        },
    ]
}

pub fn channel(id: &str) -> Option<Channel> {
    channels().into_iter().find(|c| c.id == id)
}

pub fn absolute_url(href: &str) -> String {
    if let Some(rest) = href.strip_prefix("http://") {
        return format!("https://{rest}");
    }
    if href.starts_with("https://") {
        return href.to_string();
    }
    if href.starts_with("//") {
        return format!("https:{href}");
    }
    let path = if href.starts_with('/') {
        href.to_string()
    } else {
        format!("/{href}")
    };
    format!("{BASE}{path}")
}

/// HTML channels: page 1 is the channel root, page N is `/page/N` (or
/// `/{slug}/page/N` for future server-rendered channels).
pub fn html_feed_url(ch: &Channel, page: i64) -> String {
    let page = page.max(1);
    if page == 1 {
        return absolute_url(&ch.path);
    }
    let root = ch.path.trim_end_matches('/');
    format!("{BASE}{root}/page/{page}")
}

/// `page = 0` asks the API for the newest page; the response contains the real
/// absolute page number in `data.current_page`. Older pages may require login.
pub fn comment_api_url(page_id: &str, page: i64) -> String {
    format!("{BASE}/api/comment/post/{page_id}?order=desc&page={page}&cdn_line={CDN_LINE}")
}

pub fn tucao_api_url(comment_id: &str, page: i64) -> String {
    format!("{BASE}/api/tucao/list/{comment_id}?page={page}&cdn_line={CDN_LINE}")
}

// ----- member/auth endpoints -------------------------------------------

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Shape captcha challenge: `{prompt, image, ttl}` plus a `captcha_data`
/// cookie that tracks the challenge server-side.
pub fn captcha_challenge_url() -> String {
    format!("{BASE}/api/captcha/challenge?t={}", now_millis())
}

/// Shape captcha verification with the click position normalized to 0..1.
pub fn captcha_verify_url() -> String {
    format!("{BASE}/api/captcha/verify")
}

pub fn member_login_url() -> String {
    format!("{BASE}/api/member/login")
}

pub fn member_info_url() -> String {
    format!("{BASE}/api/member/get_info")
}

// ----- UGC (我要投稿) endpoints -----------------------------------------

/// Whether the current guest session still holds a valid anonymous-upload
/// verification (issued by the shape captcha + `anonymous/verify`).
pub fn upload_anonymous_status_url() -> String {
    format!("{BASE}/api/upload/anonymous/status")
}

/// Marks the session as verified for anonymous uploads; must be called right
/// after the shape captcha challenge + verify succeed.
pub fn upload_anonymous_verify_url() -> String {
    format!("{BASE}/api/upload/anonymous/verify")
}

/// Multipart image upload. Logged-in members and verified guests use
/// different endpoints; both take `files` + `post_id` form fields.
pub fn upload_files_url(logged_in: bool) -> String {
    if logged_in {
        format!("{BASE}/api/upload/files")
    } else {
        format!("{BASE}/api/upload/anonymous/files")
    }
}

/// Publishes the assembled content as a new comment on the channel page.
pub fn comment_create_url() -> String {
    format!("{BASE}/api/comment/create_new")
}

/// OO/XX vote on a comment (posts and tucao alike): JSON body
/// `{comment_id, like_type: "pos"|"neg", data_type: "comment"|"tucao"}`.
/// Unlike other endpoints the reply envelope is `{error, msg}` (no `code`).
pub fn comment_vote_url() -> String {
    format!("{BASE}/api/comment/vote")
}

/// Publishes a tucao (sub-comment) on the given comment id; requires a
/// logged-in member session.
pub fn tucao_create_url() -> String {
    format!("{BASE}/api/tucao/create")
}

fn upgrade_image_size(url: &str, marker: &str) -> Option<String> {
    let pos = url.find(marker)?;
    let rest = &url[pos + marker.len()..];
    let (digits, tail) = rest.split_once('/')?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}/mw1024/{}", &url[..pos], tail))
}

/// jandan serves resized images under `/mwNNN/` or `/thumbNNN/`. `mw1024` is
/// the largest variant the CDN actually serves (`mw2000` returns 404), so it
/// is used for the image viewer while the original small URL stays as the
/// list thumbnail.
pub fn full_image_url(url: &str) -> String {
    let mut out = match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    };
    if let Some(stripped) = out.strip_prefix("//") {
        out = format!("https://{stripped}");
    }
    for marker in ["/mw", "/thumb"] {
        if out.contains(marker) {
            if let Some(upgraded) = upgrade_image_size(&out, marker) {
                out = upgraded;
            }
            break;
        }
    }
    out
}

pub fn is_image_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    !lower.starts_with("data:")
        && !lower.contains("logo")
        && !lower.contains("ad")
        && (lower.contains(".jpg")
            || lower.contains(".jpeg")
            || lower.contains(".png")
            || lower.contains(".webp")
            || lower.contains(".gif")
            || lower.contains("/mw")
            || lower.contains("/thumb"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_page_urls() {
        let ch = channel("news").unwrap();
        assert_eq!(html_feed_url(&ch, 1), "https://jandan.net/");
        assert_eq!(html_feed_url(&ch, 3), "https://jandan.net/page/3");
    }

    #[test]
    fn upgrades_image_size() {
        assert_eq!(
            full_image_url("http://img.wangmoyu.com/mw600/abc.jpg"),
            "https://img.wangmoyu.com/mw1024/abc.jpg"
        );
    }

    #[test]
    fn leaves_malformed_size_segment_unchanged() {
        assert_eq!(
            full_image_url("https://img.wangmoyu.com/mw600"),
            "https://img.wangmoyu.com/mw600"
        );
        assert_eq!(
            full_image_url("https://img.wangmoyu.com/thumb180"),
            "https://img.wangmoyu.com/thumb180"
        );
    }

    #[test]
    fn only_rewrites_the_scheme_prefix() {
        assert_eq!(
            absolute_url("https://example.com/?next=http://other"),
            "https://example.com/?next=http://other"
        );
        assert_eq!(
            absolute_url("http://example.com/?next=http://other"),
            "https://example.com/?next=http://other"
        );
        assert_eq!(
            full_image_url("https://img.example.com/mw600/a.jpg?next=http://other"),
            "https://img.example.com/mw1024/a.jpg?next=http://other"
        );
    }

    #[test]
    fn builds_ugc_urls() {
        assert_eq!(
            upload_anonymous_status_url(),
            "https://jandan.net/api/upload/anonymous/status"
        );
        assert_eq!(
            upload_anonymous_verify_url(),
            "https://jandan.net/api/upload/anonymous/verify"
        );
        assert_eq!(
            upload_files_url(true),
            "https://jandan.net/api/upload/files"
        );
        assert_eq!(
            upload_files_url(false),
            "https://jandan.net/api/upload/anonymous/files"
        );
        assert_eq!(
            comment_create_url(),
            "https://jandan.net/api/comment/create_new"
        );
    }
}
