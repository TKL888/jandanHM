//! Data models shared with the ArkTS UI layer. Every struct is serialized with
//! camelCase field names; the `.d.ts` / ArkTS interfaces mirror these shapes.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Channel {
    /// Stable id used as the feed cache key.
    pub id: String,
    pub name: String,
    /// Site path, e.g. `/pic`.
    pub path: String,
    /// WordPress page id used by the JSON comment API (empty for HTML channels).
    pub page_id: String,
    /// `html` (server rendered) or `api` (JSON endpoint).
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FeedItem {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub url: String,
    pub thumbnail: String,
    pub images: Vec<String>,
    pub author: String,
    pub date: String,
    pub comment_count: i64,
    pub likes: i64,
    pub dislikes: i64,
    pub channel_id: String,
    /// `article` -> fetch detail HTML; `image` -> render from the item itself.
    pub kind: String,
    /// Id used to load comments (`post` id for articles, comment id for images).
    pub comment_id: String,
    /// `post` -> /api/comment/post/{id}; `tucao` -> /api/tucao/list/{id}.
    pub comment_kind: String,
    pub top_comment: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FeedPage {
    pub channel_id: String,
    pub items: Vec<FeedItem>,
    /// Absolute page number for the next request. `-1` means "no more".
    pub next_page: i64,
    pub has_more: bool,
    pub from_cache: bool,
    /// Set when stale cache is served because the network failed.
    pub stale: bool,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ContentBlock {
    /// `paragraph` | `heading` | `quote` | `image`.
    pub kind: String,
    pub text: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ArticleDetail {
    pub id: String,
    pub title: String,
    pub author: String,
    pub date: String,
    pub url: String,
    pub blocks: Vec<ContentBlock>,
    pub images: Vec<String>,
    pub comment_id: String,
    pub comment_kind: String,
    pub comment_count: i64,
    pub top_comment: String,
    pub from_cache: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub images: Vec<String>,
    pub avatar: String,
    pub likes: i64,
    pub dislikes: i64,
    pub sub_count: i64,
    pub location: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CommentPage {
    pub items: Vec<Comment>,
    pub next_page: i64,
    pub has_more: bool,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub dark_mode: bool,
    /// Only download full-size images on unmetered networks.
    pub wifi_only: bool,
    /// `auto` | `low` | `high`.
    pub image_quality: String,
    /// 0 = small, 1 = normal, 2 = large.
    pub font_scale: i32,
    pub max_image_cache_mb: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark_mode: false,
            wifi_only: false,
            image_quality: "auto".to_string(),
            font_scale: 1,
            max_image_cache_mb: 256,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageResult {
    pub url: String,
    /// Absolute path inside the app sandbox; load with `file://` + path.
    pub path: String,
    pub cached: bool,
    pub bytes: u64,
    pub mime: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CacheInfo {
    pub image_count: u64,
    pub image_bytes: u64,
    pub feed_entries: u64,
    pub favorite_count: u64,
}

/// Shape captcha returned by `/api/captcha/challenge`.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CaptchaChallenge {
    /// `data:image/png;base64,...` rendered directly by the UI.
    pub image: String,
    /// e.g. `请点击图中最大的三棱锥`.
    pub prompt: String,
    pub ttl: i64,
}

/// Logged-in member profile from `/api/member/get_info`.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UserInfo {
    pub id: i64,
    pub nickname: String,
    pub membership: i64,
    pub avatar_ref: String,
}

impl UserInfo {
    pub fn is_logged_in(&self) -> bool {
        self.id > 0
    }
}

// ----- UGC (我要投稿) ----------------------------------------------------

/// `GET /api/upload/anonymous/status` response.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AnonymousStatus {
    pub valid: bool,
}

/// Raw shape of one entry in the `data.files` array returned by the upload
/// endpoints. `urls` maps size variants (`mw600`, `mw1024`, ...) to URLs.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case", default)]
pub struct RawUploadFile {
    pub file_name: String,
    pub url: String,
    pub thumb_url: String,
    pub md5: String,
    pub urls: std::collections::BTreeMap<String, String>,
}

/// Raw shape of the upload endpoints' `data` payload.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RawUploadData {
    pub files: Vec<RawUploadFile>,
}

/// Flattened upload result handed to the UI: the web client only ever uses
/// the `mw600` variant (content insertion) plus `thumb_url` (preview).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UploadFileResult {
    pub file_name: String,
    pub url: String,
    pub thumb_url: String,
    pub md5: String,
    /// `urls.mw600` when present, otherwise `url`.
    pub mw600: String,
}

impl UploadFileResult {
    pub fn from_raw(raw: &RawUploadFile) -> Self {
        let mw600 = raw
            .urls
            .get("mw600")
            .cloned()
            .unwrap_or_else(|| raw.url.clone());
        Self {
            file_name: raw.file_name.clone(),
            url: raw.url.clone(),
            thumb_url: raw.thumb_url.clone(),
            md5: raw.md5.clone(),
            mw600,
        }
    }
}

/// `POST /api/comment/create_new` response. The site's exact key casing is
/// unstable across endpoints, so both camelCase and snake_case are accepted.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PublishResult {
    #[serde(alias = "comment_id")]
    pub comment_id: i64,
    pub url: String,
}

/// Response envelope returned by every `jd_call`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CoreErrorJson>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreErrorJson {
    pub kind: String,
    pub message: String,
    pub retryable: bool,
}
