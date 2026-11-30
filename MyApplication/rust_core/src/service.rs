//! JSON-RPC style dispatcher. The C++/NAPI layer exposes a single async
//! `call(method, paramsJson)` which lands here; every operation stays in Rust.

use crate::api;
use crate::error::{kind, CoreError, Result};
use crate::model::*;
use crate::net::{HttpClient, MultipartRequest, UreqClient};
use crate::{parse, store};
use serde::Serialize;
use serde_json::{json, Value};
use sha3::{Digest, Keccak256};
use std::sync::Arc;

/// In-band envelope used by every `/api/...` endpoint:
/// `{"code": 0, "msg": "success", "data": ...}`; non-zero `code` is failure.
struct JandanEnvelope {
    code: i64,
    msg: String,
    data: Value,
}

impl JandanEnvelope {
    fn parse(body: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(body)
            .map_err(|e| CoreError::parse(format!("响应格式错误：{e}")))?;
        Ok(Self {
            code: value.get("code").and_then(Value::as_i64).unwrap_or(-1),
            msg: value
                .get("msg")
                .and_then(Value::as_str)
                .unwrap_or("请求失败")
                .to_string(),
            data: value.get("data").cloned().unwrap_or(Value::Null),
        })
    }
}

pub struct Service {
    client: Box<dyn HttpClient>,
    store: Arc<store::Store>,
}

fn to_value<T: Serialize>(value: &T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| CoreError::internal(e.to_string()))
}

fn str_param<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}

fn i64_param(params: &Value, key: &str) -> Option<i64> {
    params.get(key).and_then(Value::as_i64)
}

fn bool_param(params: &Value, key: &str) -> bool {
    params.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Re-label a cached page so the UI can show an "offline / cached" hint.
fn cached_payload(payload: &str, stale: bool) -> Option<Value> {
    let mut value: Value = serde_json::from_str(payload).ok()?;
    if let Some(object) = value.as_object_mut() {
        object.insert("fromCache".into(), json!(true));
        object.insert("stale".into(), json!(stale));
        if stale {
            object.insert("note".into(), json!("当前为离线缓存内容，下拉可刷新"));
        }
    }
    Some(value)
}

fn is_jandan_url(raw: &str) -> bool {
    url::Url::parse(raw).is_ok_and(|parsed| {
        parsed.scheme() == "https"
            && matches!(parsed.host_str(), Some("jandan.net" | "www.jandan.net"))
    })
}

impl Service {
    pub fn new(store: store::Store) -> Self {
        let cookie_path = store.root().join("cookies.json");
        Self {
            client: Box::new(UreqClient::with_cookies(15, 2, cookie_path)),
            store: Arc::new(store),
        }
    }

    pub fn with_client(store: store::Store, client: Box<dyn HttpClient>) -> Self {
        Self {
            client,
            store: Arc::new(store),
        }
    }

    /// # Errors
    /// Returns `CoreError::bad_request` for unknown methods or invalid params,
    /// and propagates storage/network/parse errors from the handlers.
    pub fn dispatch(&self, method: &str, params: &Value) -> Result<Value> {
        match method {
            "channels" => to_value(&api::channels()),
            "feed" => self.feed(params),
            "detail" => self.detail(params),
            "comments" => self.comments(params),
            "vote" => self.vote(params),
            "tucao.create" => self.tucao_create(params),
            "image" => self.image(params),
            "auth.captcha" => self.auth_captcha(),
            "auth.captchaVerify" => self.auth_captcha_verify(params),
            "auth.login" => self.auth_login(params),
            "auth.user" => self.auth_user(params),
            "auth.logout" => self.auth_logout(),
            "ugc.anonymousStatus" => self.ugc_anonymous_status(),
            "ugc.anonymousVerify" => self.ugc_anonymous_verify(),
            "ugc.upload" => self.ugc_upload(params),
            "ugc.publish" => self.ugc_publish(params),
            "favorites.list" => to_value(&self.store.favorites()?),
            "favorites.contains" => {
                let id = str_param(params, "id").unwrap_or("");
                Ok(json!({ "favorite": self.store.is_favorite(id)? }))
            }
            "favorites.toggle" => {
                let item: FeedItem =
                    serde_json::from_value(params.get("item").cloned().unwrap_or(Value::Null))
                        .map_err(|e| CoreError::bad_request(format!("item 无效：{e}")))?;
                if item.id.is_empty() {
                    return Err(CoreError::bad_request("item.id 不能为空"));
                }
                let favorite = self.store.toggle_favorite(&item)?;
                Ok(json!({ "favorite": favorite }))
            }
            "favorites.remove" => {
                let id = str_param(params, "id").unwrap_or("");
                self.store.remove_favorite(id)?;
                Ok(json!({ "removed": true }))
            }
            "settings.get" => to_value(&self.store.settings()?),
            "settings.set" => to_value(&self.store.update_settings(params)?),
            "cache.info" => to_value(&self.store.cache_info()?),
            "cache.clear" => {
                self.store.clear_images()?;
                self.store.clear_pages();
                to_value(&self.store.cache_info()?)
            }
            other => Err(CoreError::bad_request(format!("未知方法：{other}"))),
        }
    }

    // ----- feeds -----------------------------------------------------------

    fn resolve_page_id(&self, channel: &Channel) -> Result<String> {
        if !channel.page_id.is_empty() {
            return Ok(channel.page_id.clone());
        }
        if let Some(id) = self.store.page_id(&channel.id) {
            return Ok(id);
        }
        let url = api::absolute_url(&channel.path);
        let html = self.client.get_text(&url, Some(api::BASE))?;
        let (_, discovered) = parse::parse_channel_meta(&html);
        match discovered {
            Some(id) => {
                self.store.set_page_id(&channel.id, &id);
                Ok(id)
            }
            None => Err(CoreError::not_found("未能识别该频道的页面 ID")),
        }
    }

    fn feed(&self, params: &Value) -> Result<Value> {
        let channel_id = str_param(params, "channel").unwrap_or("news");
        let channel = api::channel(channel_id)
            .ok_or_else(|| CoreError::bad_request(format!("未知频道：{channel_id}")))?;
        let default_page = if channel.kind == "api" { 0 } else { 1 };
        let page = i64_param(params, "page").unwrap_or(default_page);
        let refresh = bool_param(params, "refresh");
        let key = format!("feed:{channel_id}:{page}");

        if !refresh {
            if let Some((payload, fresh)) = self.store.page_get(&key, store::Store::feed_ttl()) {
                if fresh {
                    if let Some(value) = cached_payload(&payload, false) {
                        return Ok(value);
                    }
                }
            }
        }

        let outcome: Result<FeedPage> = (|| {
            if channel.kind == "api" {
                let page_id = self.resolve_page_id(&channel)?;
                let url = api::comment_api_url(&page_id, page);
                let referer = api::absolute_url(&channel.path);
                let body = self.client.get_text(&url, Some(&referer))?;
                parse::parse_api_feed(&body, &channel, page)
            } else {
                let url = api::html_feed_url(&channel, page);
                let body = self.client.get_text(&url, Some(api::BASE))?;
                parse::parse_html_feed(&body, &channel.id, page)
            }
        })();

        match outcome {
            Ok(mut page) => {
                page.from_cache = false;
                page.stale = false;
                let value = to_value(&page)?;
                if let Ok(text) = serde_json::to_string(&value) {
                    self.store.page_put(&key, &text);
                }
                Ok(value)
            }
            Err(error) => {
                // Offline first: serve whatever we have, even if expired.
                if let Some((payload, _)) = self.store.page_get(&key, u64::MAX) {
                    if let Some(value) = cached_payload(&payload, true) {
                        return Ok(value);
                    }
                }
                Err(error)
            }
        }
    }

    // ----- detail ----------------------------------------------------------

    fn detail(&self, params: &Value) -> Result<Value> {
        let item: FeedItem =
            serde_json::from_value(params.get("item").cloned().unwrap_or(Value::Null))
                .unwrap_or_default();
        if item.kind == "image" {
            return to_value(&parse::detail_from_item(&item));
        }
        let url = if item.url.is_empty() {
            str_param(params, "url").unwrap_or("").to_string()
        } else {
            item.url.clone()
        };
        if !is_jandan_url(&url) {
            return Err(CoreError::bad_request("只允许访问煎蛋网的链接"));
        }
        let key = format!("detail:{url}");
        let outcome: Result<ArticleDetail> = (|| {
            let body = self.client.get_text(&url, Some(api::BASE))?;
            let mut detail = parse::parse_detail(&body, &url)?;
            if detail.comment_id.is_empty() {
                detail.comment_id = item.comment_id.clone();
            }
            detail.comment_count = item.comment_count;
            detail.top_comment = item.top_comment.clone();
            Ok(detail)
        })();

        match outcome {
            Ok(detail) => {
                let value = to_value(&detail)?;
                if let Ok(text) = serde_json::to_string(&value) {
                    self.store.page_put(&key, &text);
                }
                Ok(value)
            }
            Err(error) => {
                if let Some((payload, _)) = self.store.page_get(&key, u64::MAX) {
                    if let Some(mut value) = cached_payload(&payload, true) {
                        if let Some(object) = value.as_object_mut() {
                            object.insert("fromCache".into(), json!(true));
                        }
                        return Ok(value);
                    }
                }
                Err(error)
            }
        }
    }

    // ----- comments --------------------------------------------------------

    fn comments(&self, params: &Value) -> Result<Value> {
        let id = str_param(params, "commentId").unwrap_or("");
        if id.is_empty() {
            return to_value(&CommentPage {
                note: "暂无评论".into(),
                ..Default::default()
            });
        }
        let kind = str_param(params, "commentKind").unwrap_or("post");
        let default_page = if kind == "tucao" { 1 } else { 0 };
        let page = i64_param(params, "page").unwrap_or(default_page);
        let key = format!("comments:{kind}:{id}:{page}");
        let url = if kind == "tucao" {
            api::tucao_api_url(id, page)
        } else {
            api::comment_api_url(id, page)
        };
        let referer = format!("{}/", api::BASE);

        if let Some((payload, fresh)) = self.store.page_get(&key, store::Store::comment_ttl()) {
            if fresh {
                if let Some(value) = cached_payload(&payload, false) {
                    return Ok(value);
                }
            }
        }

        let outcome: Result<CommentPage> = (|| {
            let body = self.client.get_text(&url, Some(&referer))?;
            if kind == "tucao" {
                parse::parse_tucao(&body, page)
            } else {
                parse::parse_post_comments(&body, page)
            }
        })();

        match outcome {
            Ok(page) => {
                let value = to_value(&page)?;
                if let Ok(text) = serde_json::to_string(&value) {
                    self.store.page_put(&key, &text);
                }
                Ok(value)
            }
            Err(error) => {
                if let Some((payload, _)) = self.store.page_get(&key, u64::MAX) {
                    if let Some(value) = cached_payload(&payload, true) {
                        return Ok(value);
                    }
                }
                Err(error)
            }
        }
    }

    // ----- OO/XX votes + tucao (吐槽) ---------------------------------------

    /// The vote and tucao-create endpoints unmarshal `comment_id` as `uint64`;
    /// sending the id as a JSON string fails with 参数错误 / Unmarshal type
    /// error, so the digit string is validated and serialized as a number.
    fn comment_id_param(raw: &str) -> Result<u64> {
        raw.parse::<u64>()
            .map_err(|_| CoreError::bad_request("无效的评论 ID"))
    }

    /// OO/XX vote on a post comment (`data_type = "comment"`) or a tucao
    /// (`data_type = "tucao"`). The endpoint replies with `{error, msg}`
    /// instead of the usual `{code, msg, data}` envelope; local history
    /// dedups repeat votes like the web client's `hasVoted`.
    fn vote(&self, params: &Value) -> Result<Value> {
        let comment_id = str_param(params, "commentId").unwrap_or("").trim();
        if comment_id.is_empty() {
            return Err(CoreError::bad_request("缺少投票目标 ID"));
        }
        let like_type = str_param(params, "likeType").unwrap_or("");
        if !matches!(like_type, "pos" | "neg") {
            return Err(CoreError::bad_request("无效的投票类型"));
        }
        let data_type = str_param(params, "dataType").unwrap_or("comment");
        if !matches!(data_type, "comment" | "tucao") {
            return Err(CoreError::bad_request("无效的投票目标类型"));
        }
        if self.store.has_voted(data_type, comment_id) {
            return Err(CoreError::bad_request("你已经投过票了"));
        }
        let payload = json!({
            "comment_id": Self::comment_id_param(comment_id)?,
            "like_type": like_type,
            "data_type": data_type,
        })
        .to_string();
        let body = self.client.request_json(
            "POST",
            &api::comment_vote_url(),
            Some(api::BASE),
            Some(&payload),
        )?;
        let root: Value = serde_json::from_str(&body)
            .map_err(|e| CoreError::parse(format!("投票响应无效：{e}")))?;
        // Web client: only a numeric non-zero `error` counts as failure; also
        // tolerate the standard `{code}` envelope.
        if let Some(error) = root.get("error").and_then(Value::as_i64) {
            if error != 0 {
                let msg = root
                    .get("msg")
                    .and_then(Value::as_str)
                    .unwrap_or("投票失败");
                return Err(CoreError::bad_request(msg.to_string()));
            }
        } else if let Some(code) = root.get("code").and_then(Value::as_i64) {
            if code != 0 {
                let msg = root
                    .get("msg")
                    .and_then(Value::as_str)
                    .unwrap_or("投票失败");
                return Err(CoreError::bad_request(msg.to_string()));
            }
        }
        self.store.mark_voted(data_type, comment_id)?;
        Ok(json!({ "voted": true }))
    }

    /// Publishes a tucao on the given comment id; the server requires a
    /// logged-in member session, so guests are rejected up front.
    fn tucao_create(&self, params: &Value) -> Result<Value> {
        let comment_id = str_param(params, "commentId").unwrap_or("").trim();
        if comment_id.is_empty() {
            return Err(CoreError::bad_request("缺少吐槽目标 ID"));
        }
        let content = str_param(params, "content").unwrap_or("").trim();
        if content.is_empty() {
            return Err(CoreError::bad_request("吐槽内容不能为空"));
        }
        if content.chars().count() > 2000 {
            return Err(CoreError::bad_request("吐槽内容不能超过 2000 字"));
        }
        if !self.store.user().is_some_and(|user| user.is_logged_in()) {
            return Err(CoreError::auth("请先登录煎蛋账号"));
        }
        let payload = json!({
            "content": content,
            "comment_id": Self::comment_id_param(comment_id)?,
        })
        .to_string();
        let referer = format!("{}/", api::BASE);
        let body = self.client.request_json(
            "POST",
            &api::tucao_create_url(),
            Some(&referer),
            Some(&payload),
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        // The response may carry the new tucao id/url; parse tolerantly.
        let result: PublishResult = serde_json::from_value(envelope.data).unwrap_or_default();
        to_value(&result)
    }

    // ----- image download + cache -----------------------------------------

    fn image(&self, params: &Value) -> Result<Value> {
        let url = str_param(params, "url").unwrap_or("").trim();
        if url.is_empty() {
            return Err(CoreError::bad_request("图片地址为空"));
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(CoreError::bad_request("不支持的图片协议"));
        }
        let full = bool_param(params, "full");
        let target = if full {
            api::full_image_url(url)
        } else if let Some(rest) = url.strip_prefix("http://") {
            format!("https://{rest}")
        } else {
            url.to_string()
        };

        if let Some((path, bytes)) = self.store.image_hit(&target) {
            let file = path.to_string_lossy().into_owned();
            return to_value(&ImageResult {
                url: target.clone(),
                path: file.clone(),
                cached: true,
                bytes,
                mime: store::mime_of(&file),
            });
        }

        let body = self.client.get_bytes(&target, Some(api::BASE))?;
        let (path, bytes) = self.store.image_write(&target, &body)?;
        let limit = self.store.settings()?.max_image_cache_mb;
        let _ = self.store.crop_images(limit);
        let file = path.to_string_lossy().into_owned();
        to_value(&ImageResult {
            url: target.clone(),
            path: file.clone(),
            cached: false,
            bytes,
            mime: store::mime_of(&file),
        })
    }

    // ----- member auth -----------------------------------------------------

    fn auth_captcha(&self) -> Result<Value> {
        let url = api::captcha_challenge_url();
        let body = self
            .client
            .request_json("GET", &url, Some(api::BASE), None)?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        let challenge: CaptchaChallenge = serde_json::from_value(envelope.data)
            .map_err(|e| CoreError::parse(format!("验证码数据无效：{e}")))?;
        if challenge.image.is_empty() {
            return Err(CoreError::parse("验证码图片为空"));
        }
        to_value(&challenge)
    }

    fn auth_captcha_verify(&self, params: &Value) -> Result<Value> {
        let x = params.get("x").and_then(Value::as_f64);
        let y = params.get("y").and_then(Value::as_f64);
        let (x, y) = match (x, y) {
            (Some(x), Some(y)) => (x, y),
            _ => return Err(CoreError::bad_request("缺少验证码点击坐标")),
        };
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return Err(CoreError::bad_request("验证码点击坐标无效"));
        }
        let payload = json!({ "x": x, "y": y }).to_string();
        let body = self.client.request_json(
            "POST",
            &api::captcha_verify_url(),
            Some(api::BASE),
            Some(&payload),
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        Ok(json!({ "verified": true }))
    }

    fn fetch_user_info(&self) -> Result<UserInfo> {
        let body =
            self.client
                .request_json("GET", &api::member_info_url(), Some(api::BASE), None)?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            if matches!(envelope.code, 403 | 1 | 9999 | 10000) {
                return Err(CoreError::auth(envelope.msg));
            }
            return Err(CoreError::bad_request(envelope.msg));
        }
        let user: UserInfo = serde_json::from_value(envelope.data)
            .map_err(|e| CoreError::parse(format!("用户信息无效：{e}")))?;
        if !user.is_logged_in() {
            return Err(CoreError::auth("未登录"));
        }
        Ok(user)
    }

    fn auth_login(&self, params: &Value) -> Result<Value> {
        let username = str_param(params, "username").unwrap_or("").trim();
        let password = str_param(params, "password").unwrap_or("");
        if username.is_empty() {
            return Err(CoreError::bad_request("用户名不可以为空"));
        }
        if password.chars().count() < 6 {
            return Err(CoreError::bad_request("密码至少为6个字符"));
        }
        // The web client sends Keccak256(password) — CryptoJS
        // `SHA3(password, {outputLength: 256})` uses the original Keccak
        // padding, which matches RustCrypto's `Keccak256`, not FIPS-202
        // `Sha3_256`. The server rejects other formats with "密码格式错误".
        let digest = Keccak256::digest(password.as_bytes());
        let payload = json!({
            "username": username,
            "password": format!("{digest:x}"),
        })
        .to_string();
        let body = self.client.request_json(
            "POST",
            &api::member_login_url(),
            Some(api::BASE),
            Some(&payload),
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        let user = self
            .fetch_user_info()
            .map_err(|_| CoreError::auth("登录状态获取失败，请重试"))?;
        self.store.set_user(&user)?;
        to_value(&user)
    }

    fn auth_user(&self, params: &Value) -> Result<Value> {
        let refresh = bool_param(params, "refresh");
        if !refresh {
            let cached = self.store.user().unwrap_or_default();
            return to_value(&cached);
        }
        match self.fetch_user_info() {
            Ok(user) => {
                self.store.set_user(&user)?;
                to_value(&user)
            }
            Err(error) => {
                if error.kind == kind::AUTH {
                    let _ = self.store.clear_user();
                }
                Err(error)
            }
        }
    }

    fn auth_logout(&self) -> Result<Value> {
        self.client.clear_cookies();
        self.store.clear_user()?;
        Ok(json!({ "loggedOut": true }))
    }

    // ----- UGC (我要投稿) ----------------------------------------------------

    /// Guest sessions that passed the shape captcha + anonymous verify keep a
    /// server-side "verified" flag for a while; uploads require it.
    fn ugc_anonymous_status(&self) -> Result<Value> {
        let body = self.client.request_json(
            "GET",
            &api::upload_anonymous_status_url(),
            Some(api::BASE),
            None,
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        let status: AnonymousStatus = serde_json::from_value(envelope.data)
            .map_err(|e| CoreError::parse(format!("验证状态无效：{e}")))?;
        to_value(&status)
    }

    fn ugc_anonymous_verify(&self) -> Result<Value> {
        let body = self.client.request_json(
            "POST",
            &api::upload_anonymous_verify_url(),
            Some(api::BASE),
            Some("{}"),
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            return Err(CoreError::bad_request(envelope.msg));
        }
        Ok(json!({ "verified": true }))
    }

    fn ugc_upload(&self, params: &Value) -> Result<Value> {
        let path = str_param(params, "path").unwrap_or("").trim();
        if path.is_empty() {
            return Err(CoreError::bad_request("缺少图片文件路径"));
        }
        let post_id = str_param(params, "postId").unwrap_or("").trim().to_string();
        if post_id.is_empty() {
            return Err(CoreError::bad_request("缺少投稿目标版块 ID"));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| CoreError::bad_request(format!("读取图片失败：{e}")))?;
        let file_name = str_param(params, "fileName").unwrap_or("").trim();
        let file_name = if file_name.is_empty() {
            std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            file_name.to_string()
        };
        if file_name.is_empty() {
            return Err(CoreError::bad_request("图片文件名不能为空"));
        }
        let mime = str_param(params, "mime").unwrap_or("").trim();
        let mime = if mime.is_empty() {
            store::mime_of(path)
        } else {
            mime.to_string()
        };

        // The web client switches endpoints purely on the login state; the
        // locally cached profile is that state's source of truth in the app.
        let logged_in = self.store.user().is_some_and(|user| user.is_logged_in());
        let url = api::upload_files_url(logged_in);
        let referer = format!("{}/ugc/create?channel={post_id}", api::BASE);
        let upload = MultipartRequest {
            url: &url,
            referer: Some(&referer),
            fields: &[("post_id", post_id.as_str())],
            file_field: "files",
            file_name: &file_name,
            mime: &mime,
            file_bytes: &bytes,
        };
        let body = self.client.post_multipart(&upload)?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            // 10001-10003: guest verification missing/expired — surface it as
            // an auth error so the UI can offer the shape captcha again.
            if (10001..=10003).contains(&envelope.code) {
                return Err(CoreError::auth(envelope.msg));
            }
            return Err(CoreError::bad_request(envelope.msg));
        }
        let data: RawUploadData = serde_json::from_value(envelope.data)
            .map_err(|e| CoreError::parse(format!("上传响应无效：{e}")))?;
        let first = data
            .files
            .first()
            .ok_or_else(|| CoreError::parse("上传响应中没有文件信息"))?;
        to_value(&UploadFileResult::from_raw(first))
    }

    fn ugc_publish(&self, params: &Value) -> Result<Value> {
        let author = str_param(params, "author").unwrap_or("").trim().to_string();
        let email = str_param(params, "email").unwrap_or("").trim().to_string();
        let post_id = str_param(params, "postId").unwrap_or("").trim().to_string();
        let content = str_param(params, "content").unwrap_or("").to_string();
        let anonymous = bool_param(params, "anonymous");
        if content.trim().is_empty() {
            return Err(CoreError::bad_request("内容不能为空"));
        }
        if author.is_empty() {
            return Err(CoreError::bad_request("昵称不可以为空"));
        }
        if post_id.is_empty() {
            return Err(CoreError::bad_request("缺少投稿目标版块 ID"));
        }
        // Mirrors the web form: guests and logged-in-anonymous posters must
        // supply a nickname and an email; plain members send an empty email.
        let logged_in = self.store.user().is_some_and(|user| user.is_logged_in());
        if (!logged_in || anonymous) && email.is_empty() {
            return Err(CoreError::bad_request("邮箱不可以为空"));
        }
        let payload = json!({
            "author": author,
            "email": email,
            "comment_post_id": post_id,
            "content": content,
            "anonymous": anonymous,
        })
        .to_string();
        let referer = format!("{}/ugc/create?channel={post_id}", api::BASE);
        let body = self.client.request_json(
            "POST",
            &api::comment_create_url(),
            Some(&referer),
            Some(&payload),
        )?;
        let envelope = JandanEnvelope::parse(&body)?;
        if envelope.code != 0 {
            if (10001..=10003).contains(&envelope.code) {
                return Err(CoreError::auth(envelope.msg));
            }
            return Err(CoreError::bad_request(envelope.msg));
        }
        // The response may carry the new comment id/url; parse tolerantly.
        let result: PublishResult = serde_json::from_value(envelope.data).unwrap_or_default();
        to_value(&result)
    }
}
