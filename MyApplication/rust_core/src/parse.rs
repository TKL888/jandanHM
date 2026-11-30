//! All scraping / JSON parsing lives here. Parsers are pure functions over
//! strings so they can be unit-tested on the host without an OHOS device.

use crate::api;
use crate::error::{CoreError, Result};
use crate::html;
use crate::model::*;
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;
use std::sync::OnceLock;

fn post_id_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"/(?:p|t)/(\d+)").expect("literal post id regex"))
}

fn page_link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"/page/(\d+)").expect("literal page link regex"))
}

fn date_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\d{4}\.\d{2}\.\d{2}\s*,\s*\d{2}:\d{2}").expect("literal date regex")
    })
}

fn sel(css: &str) -> Result<Selector> {
    Selector::parse(css).map_err(|e| CoreError::internal(format!("bad selector {css}: {e:?}")))
}

fn attr<'a>(el: ElementRef<'a>, name: &str) -> &'a str {
    el.value().attr(name).unwrap_or("")
}

fn img_src(el: ElementRef<'_>) -> Option<String> {
    let src = el
        .value()
        .attr("data-original")
        .or_else(|| el.value().attr("data-src"))
        .or_else(|| el.value().attr("src"))
        .unwrap_or("");
    if src.is_empty() || !api::is_image_url(src) {
        None
    } else {
        Some(api::absolute_url(src))
    }
}

fn post_id_from_url(url: &str) -> Option<String> {
    post_id_re().captures(url).map(|c| c[1].to_string())
}

fn as_i64(v: &Value) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn as_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn id_of(v: &Value, keys: &[&str]) -> String {
    for key in keys {
        let n = as_i64(&v[key]);
        if n != 0 {
            return n.to_string();
        }
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Server-rendered article list (首页 / 新鲜事)
// ---------------------------------------------------------------------------

/// Parse a server-rendered article list page.
///
/// # Errors
/// Returns `CoreError::internal` if one of the built-in CSS selectors is invalid.
/// Malformed markup is treated as an empty list rather than an error.
pub fn parse_html_feed(html: &str, channel_id: &str, page: i64) -> Result<FeedPage> {
    let doc = Html::parse_document(html);
    let group_sel = sel(".post-list > div.row")?;
    let mut items: Vec<FeedItem> = Vec::new();
    let mut current_date = String::new();

    for group in doc.select(&group_sel) {
        let class = attr(group, "class");
        if class.contains("date-row") {
            current_date = html::text_of(group);
            continue;
        }
        if class.contains("post-item") {
            if let Some(item) = parse_post_item(group, channel_id, &current_date) {
                items.push(item);
            }
        }
    }

    // Fallback for older jandan themes / alternate markup.
    if items.is_empty() {
        for css in [".post-item", ".post.f.list-post", ".list-post"] {
            let s = sel(css)?;
            for el in doc.select(&s) {
                if let Some(item) = parse_post_item(el, channel_id, &current_date) {
                    items.push(item);
                }
            }
            if !items.is_empty() {
                break;
            }
        }
    }

    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert(i.id.clone()));

    let next_page = parse_next_page(&doc, page);
    Ok(FeedPage {
        channel_id: channel_id.to_string(),
        items,
        next_page,
        has_more: next_page > 0,
        from_cache: false,
        stale: false,
        note: String::new(),
    })
}

fn parse_post_item(el: ElementRef<'_>, channel_id: &str, date: &str) -> Option<FeedItem> {
    let link_sel = sel("h2.post-title a, h2 a, .post-title a").ok()?;
    let link = el.select(&link_sel).next()?;
    let title = html::text_of(link);
    if title.is_empty() {
        return None;
    }
    let url = api::absolute_url(attr(link, "href"));
    let numeric_id = post_id_from_url(&url).unwrap_or_else(|| url.clone());
    let id = format!("p{numeric_id}");

    let summary = {
        let s = sel(".post-excerpt").ok()?;
        el.select(&s).next().map(html::text_of).unwrap_or_default()
    };

    let mut top_comment = String::new();
    if let Ok(s) = sel(".post-tucao") {
        if let Some(node) = el.select(&s).next() {
            let full = html::text_of(node);
            let nick = sel(".nick")
                .ok()
                .and_then(|ns| node.select(&ns).next().map(html::text_of))
                .unwrap_or_default();
            let mut rest = full.trim_start_matches(&nick).trim_start().to_string();
            if rest.starts_with(':') || rest.starts_with('：') {
                rest = rest.chars().skip(1).collect();
            }
            top_comment = html::truncate(&html::clean_comment_text(rest.trim()), 160);
        }
    }

    let comment_count = sel(".post-comment-count")
        .ok()
        .and_then(|s| el.select(&s).next().map(html::text_of))
        .map(|t| html::first_number(&t))
        .unwrap_or(0);

    let mut thumbnail = sel(".post-thumb img")
        .ok()
        .and_then(|s| el.select(&s).next().and_then(img_src))
        .unwrap_or_default();
    if thumbnail.is_empty() {
        thumbnail = sel("img")
            .ok()
            .and_then(|s| el.select(&s).next().and_then(img_src))
            .unwrap_or_default();
    }

    Some(FeedItem {
        id,
        title,
        summary,
        url: url.clone(),
        thumbnail: thumbnail.clone(),
        images: if thumbnail.is_empty() {
            Vec::new()
        } else {
            vec![thumbnail]
        },
        author: String::new(),
        date: date.to_string(),
        comment_count,
        likes: 0,
        dislikes: 0,
        channel_id: channel_id.to_string(),
        kind: "article".into(),
        comment_id: numeric_id,
        comment_kind: "post".into(),
        top_comment,
        tags: Vec::new(),
    })
}

fn parse_next_page(doc: &Html, current: i64) -> i64 {
    let re = page_link_re();
    for css in [
        ".page-navi a[href]",
        ".nav-prev a[href]",
        ".wp-pagenavi a[href]",
        "a[data-jd-click='page_next'][href]",
    ] {
        if let Ok(s) = sel(css) {
            if let Some(a) = doc.select(&s).next() {
                let href = attr(a, "href");
                if let Some(caps) = re.captures(href) {
                    return caps[1].parse().unwrap_or(-1);
                }
                if let Ok(n) = attr(a, "data-jd-param-page-no").parse::<i64>() {
                    return n;
                }
            }
        }
    }
    // Some themes only expose a "next" link without a numeric path.
    if let Ok(s) = sel("a[rel='next']") {
        if doc.select(&s).next().is_some() {
            return current + 1;
        }
    }
    -1
}

// ---------------------------------------------------------------------------
// Article detail
// ---------------------------------------------------------------------------

/// Parse an article detail page.
///
/// # Errors
/// This implementation does not currently return an error: selector failures
/// are ignored and missing fields fall back to defaults. The `Result` is kept
/// so parsing failures can be reported without an API change.
pub fn parse_detail(html: &str, url: &str) -> Result<ArticleDetail> {
    let doc = Html::parse_document(html);
    let title = sel("h1.post-h1")
        .ok()
        .and_then(|s| doc.select(&s).next().map(html::text_of))
        .filter(|t| !t.is_empty())
        .or_else(|| {
            sel("meta[property='og:title']").ok().and_then(|s| {
                doc.select(&s)
                    .next()
                    .map(|e| attr(e, "content").to_string())
            })
        })
        .unwrap_or_else(|| "煎蛋".to_string());

    let meta_text = sel(".post-meta")
        .ok()
        .and_then(|s| doc.select(&s).next().map(html::text_of))
        .unwrap_or_default();
    let author = sel(".post-author")
        .ok()
        .and_then(|s| doc.select(&s).next().map(html::text_of))
        .unwrap_or_default();
    let date = date_re()
        .find(&meta_text)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();

    let mut blocks: Vec<ContentBlock> = Vec::new();
    if let Ok(s) = sel(".post-content, .entry, article .content") {
        if let Some(content) = doc.select(&s).next() {
            blocks = parse_blocks(content);
        }
    }

    if blocks.is_empty() {
        // Last resort: show the og:description rather than an empty page.
        let desc = sel("meta[name='description']")
            .ok()
            .and_then(|s| {
                doc.select(&s)
                    .next()
                    .map(|e| attr(e, "content").to_string())
            })
            .unwrap_or_default();
        if !desc.is_empty() {
            blocks.push(ContentBlock {
                kind: "paragraph".into(),
                text: desc,
                url: String::new(),
            });
        }
    }

    let images: Vec<String> = blocks
        .iter()
        .filter(|b| b.kind == "image")
        .map(|b| b.url.clone())
        .collect();
    let comment_id = html::page_id_from_html(html)
        .or_else(|| post_id_from_url(url))
        .unwrap_or_default();

    Ok(ArticleDetail {
        id: post_id_from_url(url).unwrap_or_else(|| url.to_string()),
        title,
        author,
        date,
        url: url.to_string(),
        blocks,
        images,
        comment_id,
        comment_kind: "post".into(),
        comment_count: 0,
        top_comment: String::new(),
        from_cache: false,
    })
}

fn parse_blocks(content: ElementRef<'_>) -> Vec<ContentBlock> {
    let mut blocks = Vec::new();
    for child in html::direct_children(content) {
        let name = child.value().name();
        if matches!(name, "script" | "style" | "noscript" | "ins") {
            continue;
        }
        let kind = match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
            "blockquote" => "quote",
            _ => "paragraph",
        };
        let text = html::clean_comment_text(&html::text_of(child));
        if !text.is_empty() {
            blocks.push(ContentBlock {
                kind: kind.to_string(),
                text,
                url: String::new(),
            });
        }
        if name == "img" {
            if let Some(src) = img_src(child) {
                blocks.push(ContentBlock {
                    kind: "image".into(),
                    text: String::new(),
                    url: api::full_image_url(&src),
                });
            }
        } else if let Ok(img_sel) = sel("img") {
            for img in child.select(&img_sel) {
                if let Some(src) = img_src(img) {
                    blocks.push(ContentBlock {
                        kind: "image".into(),
                        text: String::new(),
                        url: api::full_image_url(&src),
                    });
                }
            }
        }
    }
    blocks
}

/// Image-channel items are already complete; synthesize a detail page so both
/// kinds of content share the same ArkTS detail view.
pub fn detail_from_item(item: &FeedItem) -> ArticleDetail {
    let mut blocks = Vec::new();
    if !item.title.is_empty() {
        blocks.push(ContentBlock {
            kind: "heading".into(),
            text: item.title.clone(),
            url: String::new(),
        });
    }
    if !item.summary.is_empty() {
        blocks.push(ContentBlock {
            kind: "paragraph".into(),
            text: item.summary.clone(),
            url: String::new(),
        });
    }
    for url in &item.images {
        blocks.push(ContentBlock {
            kind: "image".into(),
            text: String::new(),
            url: api::full_image_url(url),
        });
    }
    if !item.top_comment.is_empty() {
        blocks.push(ContentBlock {
            kind: "quote".into(),
            text: item.top_comment.clone(),
            url: String::new(),
        });
    }
    ArticleDetail {
        id: item.id.clone(),
        title: item.title.clone(),
        author: item.author.clone(),
        date: item.date.clone(),
        url: item.url.clone(),
        blocks,
        images: item.images.iter().map(|u| api::full_image_url(u)).collect(),
        comment_id: item.comment_id.clone(),
        comment_kind: item.comment_kind.clone(),
        comment_count: item.comment_count,
        top_comment: item.top_comment.clone(),
        from_cache: false,
    }
}

// ---------------------------------------------------------------------------
// Channel page metadata (SPA channels)
// ---------------------------------------------------------------------------

pub fn parse_channel_meta(html: &str) -> (String, Option<String>) {
    let doc = Html::parse_document(html);
    let title = sel("h1.post-h1")
        .ok()
        .and_then(|s| doc.select(&s).next().map(html::text_of))
        .unwrap_or_default();
    (title, html::page_id_from_html(html))
}

// ---------------------------------------------------------------------------
// JSON API responses
// ---------------------------------------------------------------------------

fn api_error(root: &Value) -> Option<CoreError> {
    let code = root["code"].as_i64().unwrap_or(-1);
    if code == 0 {
        return None;
    }
    let msg = as_str(&root["msg"]);
    if code == 1000 || msg.contains("登陆") || msg.contains("登录") {
        Some(CoreError::auth(if msg.is_empty() {
            "较老的内容仅对登录用户开放".to_string()
        } else {
            msg
        }))
    } else {
        Some(CoreError::network(if msg.is_empty() {
            format!("接口返回 code={code}")
        } else {
            msg
        }))
    }
}

fn extra_images(v: &Value, into: &mut Vec<String>) {
    if let Some(arr) = v.as_array() {
        for entry in arr {
            let url = match entry {
                Value::String(s) => s.clone(),
                _ => {
                    let src = as_str(&entry["src"]);
                    if src.is_empty() {
                        as_str(&entry["url"])
                    } else {
                        src
                    }
                }
            };
            if !url.is_empty() && api::is_image_url(&url) {
                let absolute = api::absolute_url(&url);
                if !into.contains(&absolute) {
                    into.push(absolute);
                }
            }
        }
    }
}

fn fragment_of(v: &Value) -> html::Fragment {
    let raw = as_str(&v["content"]);
    let fallback = as_str(&v["comment_content"]);
    let mut f = html::fragment(if raw.is_empty() { &fallback } else { &raw });
    extra_images(&v["images"], &mut f.images);
    f
}

pub fn comment_from_value(v: &Value) -> Comment {
    let frag = fragment_of(v);
    let avatar = as_str(&v["avatar_ref"]);
    Comment {
        id: id_of(v, &["id", "comment_ID"]),
        author: {
            let a = as_str(&v["author"]);
            if a.is_empty() {
                as_str(&v["comment_author"])
            } else {
                a
            }
        },
        date: {
            let d = as_str(&v["date_gmt"]);
            let fallback = as_str(&v["comment_date"]);
            html::short_date(if d.is_empty() { &fallback } else { &d })
        },
        text: frag.text,
        images: frag.images,
        avatar: if avatar.is_empty() {
            String::new()
        } else {
            api::absolute_url(&avatar)
        },
        likes: as_i64(&v["vote_positive"]),
        dislikes: as_i64(&v["vote_negative"]),
        sub_count: as_i64(&v["sub_comment_count"]),
        location: as_str(&v["ip_location"]),
    }
}

fn tags_of(v: &Value) -> Vec<String> {
    v["tags"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|t| as_str(&t["name"]))
                .filter(|s| !s.is_empty())
                .take(3)
                .collect()
        })
        .unwrap_or_default()
}

fn feed_item_from_comment(v: &Value, channel: &Channel) -> Option<FeedItem> {
    let cid = id_of(v, &["id"]);
    if cid.is_empty() {
        return None;
    }
    let frag = fragment_of(v);
    let lines: Vec<&str> = frag.text.lines().collect();
    let post_title = as_str(&v["post_title"]);
    let title = lines
        .first()
        .map(|s| html::truncate(s.trim(), 60))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if post_title.is_empty() {
                channel.name.clone()
            } else {
                post_title.clone()
            }
        });
    let summary = if lines.len() > 1 {
        html::truncate(&lines[1..].join(" "), 140)
    } else {
        String::new()
    };
    let url = format!("{}/t/{cid}", api::BASE);
    Some(FeedItem {
        id: format!("c{cid}"),
        title,
        summary,
        url,
        thumbnail: frag.images.first().cloned().unwrap_or_default(),
        images: frag.images,
        author: as_str(&v["author"]),
        date: html::short_date(&as_str(&v["date_gmt"])),
        comment_count: as_i64(&v["sub_comment_count"]),
        likes: as_i64(&v["vote_positive"]),
        dislikes: as_i64(&v["vote_negative"]),
        channel_id: channel.id.clone(),
        kind: "image".into(),
        comment_id: cid,
        comment_kind: "tucao".into(),
        top_comment: String::new(),
        tags: tags_of(v),
    })
}

/// `data.list` of `/api/comment/post/{id}` rendered as a channel feed.
/// # Errors
/// Returns `CoreError::parse` when the body is not valid JSON, and the
/// upstream `code != 0` error as `CoreError::auth` or `CoreError::network`.
pub fn parse_api_feed(json: &str, channel: &Channel, requested_page: i64) -> Result<FeedPage> {
    let root: Value = serde_json::from_str(json).map_err(|e| CoreError::parse(e.to_string()))?;
    if let Some(err) = api_error(&root) {
        return Err(err);
    }
    let data = &root["data"];
    if !data.is_object() {
        return Ok(FeedPage {
            channel_id: channel.id.clone(),
            next_page: -1,
            has_more: false,
            note: "暂无内容".into(),
            ..Default::default()
        });
    }
    let current = as_i64(&data["current_page"]);
    let current = if current > 0 {
        current
    } else {
        requested_page.max(1)
    };
    let next_page = if current > 1 { current - 1 } else { -1 };
    let items: Vec<FeedItem> = data["list"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| feed_item_from_comment(v, channel))
                .collect()
        })
        .unwrap_or_default();

    Ok(FeedPage {
        channel_id: channel.id.clone(),
        items,
        next_page,
        has_more: next_page > 0,
        from_cache: false,
        stale: false,
        note: String::new(),
    })
}

/// `data.list` of `/api/comment/post/{id}` rendered as article comments.
/// # Errors
/// Returns `CoreError::parse` only when the body is not valid JSON. Upstream
/// `code != 0` responses are degraded to an empty page with a note.
pub fn parse_post_comments(json: &str, requested_page: i64) -> Result<CommentPage> {
    let root: Value = serde_json::from_str(json).map_err(|e| CoreError::parse(e.to_string()))?;
    if let Some(err) = api_error(&root) {
        // The upstream API currently answers article comment requests with
        // code=1. Degrade to a friendly empty state instead of an error screen.
        let page = CommentPage {
            note: err.message,
            ..Default::default()
        };
        return Ok(page);
    }
    let data = &root["data"];
    if !data.is_object() {
        let page = CommentPage {
            note: "暂无评论".into(),
            ..Default::default()
        };
        return Ok(page);
    }
    let current = as_i64(&data["current_page"]);
    let current = if current > 0 {
        current
    } else {
        requested_page.max(1)
    };
    let next_page = if current > 1 { current - 1 } else { -1 };
    let items: Vec<Comment> = data["list"]
        .as_array()
        .map(|arr| arr.iter().map(comment_from_value).collect())
        .unwrap_or_default();
    Ok(CommentPage {
        items,
        next_page,
        has_more: next_page > 0,
        note: String::new(),
    })
}

/// `/api/tucao/list/{id}` (sub comments of an image / treehole entry).
/// # Errors
/// Returns `CoreError::parse` when the body is not valid JSON and propagates
/// upstream `code != 0` errors (`auth` or `network`).
pub fn parse_tucao(json: &str, page: i64) -> Result<CommentPage> {
    let root: Value = serde_json::from_str(json).map_err(|e| CoreError::parse(e.to_string()))?;
    if let Some(err) = api_error(&root) {
        return Err(err);
    }
    let mut items: Vec<Comment> = Vec::new();
    for key in ["hot_tucao", "tucao"] {
        if let Some(arr) = root[key].as_array() {
            for v in arr {
                let c = comment_from_value(v);
                if !c.id.is_empty() && !items.iter().any(|x| x.id == c.id) {
                    items.push(c);
                }
            }
        }
    }
    let has_more = root["has_next_page"].as_bool().unwrap_or(false);
    Ok(CommentPage {
        items,
        next_page: if has_more { page + 1 } else { -1 },
        has_more,
        note: if has_more {
            String::new()
        } else {
            "已经到底啦".into()
        },
    })
}
