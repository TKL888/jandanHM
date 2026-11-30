//! Host-side tests. Fixtures reproduce the real jandan.net markup / API shapes
//! captured during development, so selector regressions are caught by CI.

use jandan_core::api;
use jandan_core::error::CoreError;
use jandan_core::model::FeedItem;
use jandan_core::net::HttpClient;
use jandan_core::service::Service;
use jandan_core::store::Store;
use jandan_core::{parse, store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const HOME_HTML: &str = r#"
<html><head><title>煎蛋 - 地球上没有新鲜事</title></head><body>
<main class="main col-md-8 col-12" data-jd-param-page-id="home">
<div class="post-list">
  <div class="row date-row"><div class="col-12">11月7日</div></div>
  <div class="post-item row"><div class="col-12 position-relative">
    <h2 class="post-title"><a href="/p/124276/" target="_blank">一千个root的理由？GPT-6 Cyber发现948个Linux漏洞</a></h2>
    <div class="post-excerpt">OpenAI推出专注网络安全的GPT-6 Cyber</div>
    <div class="post-tucao"><img src="https://cdn.jandan.net/static/avatar/200.png" alt=""><span class="nick">fosidea:</span> 其实是9480个 </div>
    <div class="post-comment-count position-absolute d-sm-block"> 12 </div>
    <div class="post-thumb position-absolute d-none d-sm-block"><img src="https://img.wangmoyu.com/thumb180/c5573169f8631ed819a1deda1da2d593.jpg" alt="Thumbnail"></div>
  </div></div>
  <div class="post-item row"><div class="col-12 position-relative">
    <h2 class="post-title"><a href="/p/124274/" target="_blank">法国团队提出猫态量子方案</a></h2>
    <div class="post-excerpt">量子破译门槛暴跌40倍</div>
    <div class="post-comment-count position-absolute d-sm-block"> 4 </div>
  </div></div>
</div>
<div class="page-navi"><a href="/page/2" data-jd-click="page_next" data-jd-param-page-no="2"> 更多文章 &gt;&gt; </a></div>
</main></body></html>
"#;

const DETAIL_HTML: &str = r#"
<html><head><title>一千个root的理由 - 煎蛋</title>
<meta property="og:title" content="一千个root的理由？GPT-6 Cyber发现948个Linux漏洞"/>
</head><body>
<h1 class="post-h1 p-2">一千个root的理由？GPT-6 Cyber发现948个Linux漏洞</h1>
<div class="post" data-jd-param-content-id="124276">
  <div class="post-meta"><a class="post-author" href="/p/author/sein">sein</a> 发布于 2026.11.07 , 11:32</div>
  <div class="post-content">
    <blockquote><p>OpenAI推出专注网络安全的GPT-6 Cyber。</p></blockquote>
    <p>模型已协助发现 81 个此前未知的高危漏洞。</p>
    <p><strong>漏洞利用能力提升51%</strong></p>
    <p><img src="https://img.wangmoyu.com/mw600/aaa.jpg" /></p>
    <script>alert('ads')</script>
  </div>
</div>
<script>const PAGE = { id: 124276 };</script>
</body></html>
"#;

const API_FEED_JSON: &str = r#"
{"code":0,"msg":"success","data":{"total":0,"total_pages":8255,"current_page":8255,
"list":[
 {"id":6241091,"post_id":26402,"author":"蛋友A","date_gmt":"2026-11-07T22:16:21+08:00",
  "content":"这条鱼还会跟我提出要休息了？\n\u003cimg src=\"https://img.wangmoyu.com/mw600/10a6f308869eb70709e294c92cff428e.jpg\" /\u003e",
  "vote_positive":3,"vote_negative":1,"sub_comment_count":2,"images":null,
  "post_title":"无聊图","ip_location":"南宁","avatar_ref":"/static/avatar/100.png",
  "tags":[{"name":"猫"},{"name":"段子"}]},
 {"id":6241090,"post_id":26402,"author":"蛋友B","date_gmt":"2026-11-07T22:11:46+08:00",
  "content":"\u003cimg src=\"https://img.wangmoyu.com/mw1024/bbb.jpg\" /\u003e","images":null,
  "sub_comment_count":0,"post_title":"无聊图"}
]}}
"#;

const TUCAO_JSON: &str = r#"
{"code":0,"hot_tucao":[],"tucao":[
 {"comment_ID":14545443,"comment_author":"一条狗","comment_date":"2026-11-07 22:17:54",
  "comment_content":"大肥鱼在对话的时候一直把握不准时间","vote_positive":0,"vote_negative":0,
  "sub_comment_count":0,"avatar_ref":"https://avatar.wangmoyu.com/a.webp","ip_location":"大同"}
],"has_next_page":true}
"#;

#[test]
fn parses_home_feed_with_pagination() {
    let page = parse::parse_html_feed(HOME_HTML, "news", 1).expect("parse");
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].id, "p124276");
    assert_eq!(page.items[0].comment_count, 12);
    assert_eq!(page.items[0].date, "11月7日");
    assert_eq!(page.items[0].comment_id, "124276");
    assert_eq!(page.items[0].comment_kind, "post");
    assert!(page.items[0].thumbnail.contains("thumb180"));
    assert!(page.items[0].top_comment.contains("9480"));
    assert_eq!(page.items[1].comment_count, 4);
    assert_eq!(page.next_page, 2);
    assert!(page.has_more);
}

#[test]
fn parses_article_detail_into_blocks() {
    let detail = parse::parse_detail(DETAIL_HTML, "https://jandan.net/p/124276/").expect("parse");
    assert_eq!(detail.id, "124276");
    assert_eq!(detail.author, "sein");
    assert!(detail.date.starts_with("2026.11.07"));
    assert_eq!(detail.comment_id, "124276");
    assert!(detail.blocks.iter().any(|b| b.kind == "quote"));
    assert!(detail.blocks.iter().all(|b| b.kind != "heading"));
    assert_eq!(detail.images.len(), 1);
    assert!(detail.images[0].contains("mw1024"));
    assert!(!detail.blocks.iter().any(|b| b.text.contains("alert")));
}

#[test]
fn parses_image_channel_feed() {
    let channel = api::channel("pic").unwrap();
    let page = parse::parse_api_feed(API_FEED_JSON, &channel, 0).expect("parse");
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].id, "c6241091");
    assert_eq!(page.items[0].kind, "image");
    assert_eq!(page.items[0].comment_kind, "tucao");
    assert_eq!(page.items[0].likes, 3);
    assert_eq!(page.items[0].comment_count, 2);
    assert_eq!(page.items[0].tags, vec!["猫", "段子"]);
    assert!(page.items[0].title.contains("这条鱼"));
    assert_eq!(page.items[0].images.len(), 1);
    assert_eq!(page.items[1].images.len(), 1);
    assert_eq!(page.next_page, 8254);
    assert!(page.has_more);
}

#[test]
fn handles_api_error_and_empty_data_gracefully() {
    let channel = api::channel("pic").unwrap();
    let auth = r#"{"code":1000,"msg":"较老的数据仅对登陆用户开放访问","data":null}"#;
    let err = parse::parse_api_feed(auth, &channel, 2).unwrap_err();
    assert_eq!(err.kind, "auth");

    let empty = r#"{"code":0,"msg":"success","data":null}"#;
    let page = parse::parse_post_comments(empty, 0).expect("no panic");
    assert!(page.items.is_empty());
    assert!(!page.note.is_empty());

    let denied = r#"{"code":1,"msg":"读取评论列表出错2","data":null}"#;
    let page = parse::parse_post_comments(denied, 0).expect("no panic");
    assert!(page.items.is_empty());
}

#[test]
fn parses_tucao_sub_comments() {
    let page = parse::parse_tucao(TUCAO_JSON, 1).expect("parse");
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].id, "14545443");
    assert_eq!(page.items[0].author, "一条狗");
    assert!(page.has_more);
    assert_eq!(page.next_page, 2);
}

#[test]
fn discovers_channel_page_id() {
    let html = r#"<h1 class="post-h1 p-2">无聊图</h1><script>const PAGE = { id: 26402 };</script>"#;
    let (title, id) = parse::parse_channel_meta(html);
    assert_eq!(title, "无聊图");
    assert_eq!(id, Some("26402".into()));
}

// ---------------------------------------------------------------------------
// Service tests with an injected HTTP client (no network needed)
// ---------------------------------------------------------------------------

/// One recorded multipart upload: (url, post_id, file_field, file_name, mime, bytes).
type UploadRecord = (String, String, String, String, String, Vec<u8>);

struct MockClient {
    texts: Mutex<HashMap<String, String>>,
    bytes: Mutex<Vec<u8>>,
    fail: Arc<AtomicBool>,
    /// Recorded multipart uploads.
    uploads: Arc<Mutex<Vec<UploadRecord>>>,
    /// Recorded `/api/comment/create_new` JSON payloads.
    published: Arc<Mutex<Vec<Value>>>,
    /// Recorded `/api/comment/vote` JSON payloads.
    votes: Arc<Mutex<Vec<Value>>>,
}

impl MockClient {
    fn new() -> Self {
        let mut texts = HashMap::new();
        texts.insert("https://jandan.net/".into(), HOME_HTML.into());
        texts.insert(
            "https://jandan.net/api/comment/post/26402?order=desc&page=0&cdn_line=default".into(),
            API_FEED_JSON.into(),
        );
        Self {
            texts: Mutex::new(texts),
            bytes: Mutex::new(vec![1, 2, 3, 4]),
            fail: Arc::new(AtomicBool::new(false)),
            uploads: Arc::new(Mutex::new(Vec::new())),
            published: Arc::new(Mutex::new(Vec::new())),
            votes: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl HttpClient for MockClient {
    fn get_text(&self, url: &str, _referer: Option<&str>) -> Result<String, CoreError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(CoreError::network("offline"));
        }
        self.texts
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| CoreError::network(format!("unmocked url {url}")))
    }

    fn get_bytes(&self, _url: &str, _referer: Option<&str>) -> Result<Vec<u8>, CoreError> {
        Ok(self.bytes.lock().unwrap().clone())
    }

    fn request_json(
        &self,
        method: &str,
        url: &str,
        _referer: Option<&str>,
        body: Option<&str>,
    ) -> Result<String, CoreError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(CoreError::network("offline"));
        }
        let key = format!("{method} {url}");
        let texts = self.texts.lock().unwrap();
        if let Some(text) = texts.get(&key).cloned() {
            return Ok(text);
        }
        if url.contains("/api/member/login") {
            let body = body.unwrap_or("{}");
            let value: serde_json::Value = serde_json::from_str(body).unwrap();
            // Keccak-256 hex, matching the web client's CryptoJS SHA3 hashing.
            assert_eq!(value["password"].as_str().map(str::len), Some(64));
            return Ok(r#"{"code":0,"msg":"success","data":null}"#.into());
        }
        if url.contains("/api/member/get_info") {
            return Ok(
                r#"{"code":0,"msg":"success","data":{"id":42,"nickname":"煎蛋君","membership":1,"avatar_ref":""}}"#
                    .into(),
            );
        }
        if url.contains("/api/captcha/challenge") {
            return Ok(
                r#"{"code":0,"msg":"success","data":{"image":"data:image/png;base64,AAA","prompt":"请点击图中最大的三棱锥","ttl":120}}"#
                    .into(),
            );
        }
        if url.contains("/api/captcha/verify") {
            return Ok(r#"{"code":0,"msg":"success","data":null}"#.into());
        }
        if url.contains("/api/upload/anonymous/status") {
            return Ok(r#"{"code":0,"msg":"success","data":{"valid":false}}"#.into());
        }
        if url.contains("/api/upload/anonymous/verify") {
            return Ok(r#"{"code":0,"msg":"success","data":null}"#.into());
        }
        if url.contains("/api/comment/create_new") {
            let value: serde_json::Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
            self.published.lock().unwrap().push(value);
            return Ok(
                r#"{"code":0,"msg":"success","data":{"comment_id":6241099,"url":"https://jandan.net/pic/c6241099"}}"#
                    .into(),
            );
        }
        if url.contains("/api/comment/vote") {
            let value: serde_json::Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
            self.votes.lock().unwrap().push(value);
            return Ok(r#"{"error":0,"msg":"sucess"}"#.into());
        }
        if url.contains("/api/tucao/create") {
            let value: serde_json::Value = serde_json::from_str(body.unwrap_or("{}")).unwrap();
            self.published.lock().unwrap().push(value);
            return Ok(
                r#"{"code":0,"msg":"success","data":{"comment_id":7001234,"url":"https://jandan.net/t/6241099#comment-7001234"}}"#
                    .into(),
            );
        }
        Err(CoreError::network(format!("unmocked json url {url}")))
    }

    fn post_multipart(
        &self,
        request: &jandan_core::net::MultipartRequest,
    ) -> Result<String, CoreError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(CoreError::network("offline"));
        }
        let post_id = request
            .fields
            .iter()
            .find(|(name, _)| *name == "post_id")
            .map(|(_, value)| value.to_string())
            .unwrap_or_default();
        self.uploads.lock().unwrap().push((
            request.url.to_string(),
            post_id,
            request.file_field.to_string(),
            request.file_name.to_string(),
            request.mime.to_string(),
            request.file_bytes.to_vec(),
        ));
        Ok(
            r#"{"code":0,"msg":"success","data":{"files":[{"file_name":"stored.jpg","url":"https://img.jandan.net/mw1024/stored.jpg","thumb_url":"https://img.jandan.net/thumb180/stored.jpg","md5":"d41d8cd98f00b204e9800998ecf8427e","urls":{"mw600":"https://img.jandan.net/mw600/stored.jpg","mw1024":"https://img.jandan.net/mw1024/stored.jpg"}}]}}"#
                .into(),
        )
    }
}

fn temp_store(tag: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("jandan_core_test_{}_{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&dir);
    Store::new(dir).expect("store")
}

#[test]
fn service_feed_serves_cache_when_offline() {
    let store = temp_store("offline");
    let client = MockClient::new();
    let offline = client.fail.clone();
    let service = Service::with_client(store, Box::new(client));

    let first = service
        .dispatch("feed", &json!({ "channel": "news", "page": 1 }))
        .expect("first load");
    assert_eq!(first["items"].as_array().unwrap().len(), 2);

    offline.store(true, Ordering::SeqCst);
    let stale = service
        .dispatch(
            "feed",
            &json!({ "channel": "news", "page": 1, "refresh": true }),
        )
        .expect("offline load");
    assert_eq!(stale["fromCache"].as_bool(), Some(true));
    assert_eq!(stale["stale"].as_bool(), Some(true));
    assert_eq!(stale["items"].as_array().unwrap().len(), 2);
}

#[test]
fn service_image_download_is_cached_on_disk() {
    let store = temp_store("image");
    let service = Service::with_client(store, Box::new(MockClient::new()));
    let params = json!({ "url": "https://img.wangmoyu.com/mw600/pic.jpg" });
    let first = service.dispatch("image", &params).expect("download");
    assert_eq!(first["cached"].as_bool(), Some(false));
    let second = service.dispatch("image", &params).expect("cache hit");
    assert_eq!(second["cached"].as_bool(), Some(true));
    assert_eq!(first["path"], second["path"]);
}

#[test]
fn image_url_only_rewrites_scheme_prefix() {
    let service = Service::with_client(temp_store("imagequery"), Box::new(MockClient::new()));
    let result = service
        .dispatch(
            "image",
            &json!({ "url": "http://img.wangmoyu.com/pic.jpg?next=http://other" }),
        )
        .expect("download");
    assert_eq!(
        result["url"].as_str(),
        Some("https://img.wangmoyu.com/pic.jpg?next=http://other")
    );
}

#[test]
fn service_favorites_and_settings_persist() {
    let store = temp_store("prefs");
    let service = Service::with_client(store, Box::new(MockClient::new()));
    let item = FeedItem {
        id: "p124276".into(),
        title: "测试文章".into(),
        ..Default::default()
    };
    let result = service
        .dispatch("favorites.toggle", &json!({ "item": item }))
        .expect("toggle");
    assert_eq!(result["favorite"], true);
    let list = service
        .dispatch("favorites.list", &json!({}))
        .expect("list");
    assert_eq!(list.as_array().unwrap().len(), 1);

    service
        .dispatch("settings.set", &json!({ "darkMode": true, "fontScale": 2 }))
        .expect("set");
    let settings = service.dispatch("settings.get", &json!({})).expect("get");
    assert_eq!(settings["darkMode"], true);
    assert_eq!(settings["fontScale"], 2);
}

#[test]
fn service_auth_login_flow_persists_user() {
    let dir = std::env::temp_dir().join(format!("jandan_core_test_{}_auth", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let service = Service::with_client(
        Store::new(&dir).expect("store"),
        Box::new(MockClient::new()),
    );

    // logged out by default
    let user = service.dispatch("auth.user", &json!({})).expect("user");
    assert_eq!(user["id"], 0);

    // captcha challenge
    let captcha = service
        .dispatch("auth.captcha", &json!({}))
        .expect("captcha");
    assert_eq!(captcha["prompt"], "请点击图中最大的三棱锥");
    assert!(captcha["image"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));

    // verify the click position
    let verified = service
        .dispatch("auth.captchaVerify", &json!({ "x": 0.5, "y": 0.4 }))
        .expect("verify");
    assert_eq!(verified["verified"], true);

    // login; the mock asserts the password is sent as a 64-char Keccak-256 hex
    let user = service
        .dispatch(
            "auth.login",
            &json!({ "username": "jandan", "password": "secret123" }),
        )
        .expect("login");
    assert_eq!(user["id"], 42);
    assert_eq!(user["nickname"], "煎蛋君");

    // the cached profile survives a restart on the same data dir
    let service2 = Service::with_client(
        Store::new(&dir).expect("store"),
        Box::new(MockClient::new()),
    );
    let user = service2
        .dispatch("auth.user", &json!({}))
        .expect("cached user");
    assert_eq!(user["id"], 42);

    // logout clears the local profile
    service2
        .dispatch("auth.logout", &json!({}))
        .expect("logout");
    let user = service2.dispatch("auth.user", &json!({})).expect("user");
    assert_eq!(user["id"], 0);
}

#[test]
fn service_auth_validates_input() {
    let service = Service::with_client(temp_store("auth_bad"), Box::new(MockClient::new()));
    let err = service
        .dispatch(
            "auth.login",
            &json!({ "username": "", "password": "secret123" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch("auth.login", &json!({ "username": "u", "password": "123" }))
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch("auth.captchaVerify", &json!({ "x": 1.5, "y": 0.5 }))
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
}

#[test]
fn rejects_unknown_method_and_bad_params() {
    let service = Service::with_client(temp_store("errors"), Box::new(MockClient::new()));
    let err = service.dispatch("nope", &json!({})).unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch("image", &json!({ "url": "javascript:alert(1)" }))
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
}

#[test]
fn rejects_lookalike_detail_hosts() {
    let service = Service::with_client(temp_store("host"), Box::new(MockClient::new()));
    for url in [
        "https://jandan.net.evil.com/p/1/",
        "https://jandan.net@127.0.0.1/p/1/",
    ] {
        let err = service
            .dispatch("detail", &json!({ "item": { "url": url } }))
            .unwrap_err();
        assert_eq!(err.kind, "badRequest");
    }
}

#[test]
fn cache_info_matches_stored_files() {
    let service = Service::with_client(temp_store("info"), Box::new(MockClient::new()));
    service
        .dispatch(
            "image",
            &json!({ "url": "https://img.wangmoyu.com/pic.webp" }),
        )
        .expect("download");
    let info: Value = service.dispatch("cache.info", &json!({})).expect("info");
    assert_eq!(info["imageCount"].as_u64(), Some(1));
}

#[test]
fn mime_detection() {
    assert_eq!(store::mime_of("/tmp/a.png"), "image/png");
    assert_eq!(store::mime_of("/tmp/a.webp"), "image/webp");
    assert_eq!(store::mime_of("/tmp/a"), "image/jpeg");
}

// ---------------------------------------------------------------------------
// UGC (我要投稿) service tests
// ---------------------------------------------------------------------------

/// The upload path must live inside the sandbox the ArkTS layer manages.
fn sandbox_image(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "jandan_core_test_{}_{}.jpg",
        std::process::id(),
        tag
    ));
    std::fs::write(&path, bytes).expect("write fixture");
    path
}

#[test]
fn service_ugc_guest_flow_uploads_and_publishes() {
    let store = temp_store("ugc_guest");
    let client = MockClient::new();
    let uploads = client.uploads.clone();
    let published = client.published.clone();
    let service = Service::with_client(store, Box::new(client));

    // Guest verification state.
    let status = service
        .dispatch("ugc.anonymousStatus", &json!({}))
        .expect("status");
    assert_eq!(status["valid"], false);
    let verified = service
        .dispatch("ugc.anonymousVerify", &json!({}))
        .expect("verify");
    assert_eq!(verified["verified"], true);

    // Guest upload goes through the anonymous endpoint.
    let file = sandbox_image("guest", b"\xff\xd8fakejpg");
    let upload = service
        .dispatch(
            "ugc.upload",
            &json!({
                "path": file.to_string_lossy(),
                "postId": "26402",
                "fileName": "cat.jpg",
                "mime": "image/jpeg",
            }),
        )
        .expect("upload");
    assert_eq!(upload["fileName"], "stored.jpg");
    assert_eq!(
        upload["mw600"].as_str(),
        Some("https://img.jandan.net/mw600/stored.jpg")
    );
    let recorded = uploads.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0].0,
        "https://jandan.net/api/upload/anonymous/files"
    );
    assert_eq!(recorded[0].1, "26402");
    assert_eq!(recorded[0].2, "files");
    assert_eq!(recorded[0].3, "cat.jpg");
    assert_eq!(recorded[0].4, "image/jpeg");
    assert_eq!(recorded[0].5, b"\xff\xd8fakejpg");
    drop(recorded);

    // Guests must supply nickname and email.
    let err = service
        .dispatch(
            "ugc.publish",
            &json!({ "content": "hi", "postId": "26402" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let result = service
        .dispatch(
            "ugc.publish",
            &json!({
                "author": "游客甲",
                "email": "guest@example.com",
                "postId": "26402",
                "content": "看看这只猫\nhttps://img.jandan.net/mw600/stored.jpg",
                "anonymous": false,
            }),
        )
        .expect("publish");
    assert_eq!(result["commentId"], 6241099);
    let published = published.lock().unwrap();
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["comment_post_id"], "26402");
    assert_eq!(published[0]["author"], "游客甲");
    assert_eq!(published[0]["anonymous"], false);
}

#[test]
fn service_ugc_validates_input() {
    let service = Service::with_client(temp_store("ugc_bad"), Box::new(MockClient::new()));

    let err = service
        .dispatch("ugc.upload", &json!({ "postId": "26402" }))
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch(
            "ugc.upload",
            &json!({ "path": "Z:/missing.jpg", "postId": "26402" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");

    let err = service
        .dispatch(
            "ugc.publish",
            &json!({ "author": "a", "email": "a@b.c", "postId": "26402", "content": "  " }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch(
            "ugc.publish",
            &json!({ "author": "a", "email": "a@b.c", "content": "hi" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
}

#[test]
fn service_ugc_member_upload_uses_member_endpoint() {
    let store = temp_store("ugc_member");
    let client = MockClient::new();
    let uploads = client.uploads.clone();
    let service = Service::with_client(store, Box::new(client));

    // Log in first so the store knows the member state.
    service
        .dispatch(
            "auth.login",
            &json!({ "username": "jandan", "password": "secret123" }),
        )
        .expect("login");

    let file = sandbox_image("member", b"\xff\xd8fakejpg");
    service
        .dispatch(
            "ugc.upload",
            &json!({ "path": file.to_string_lossy(), "postId": "26402" }),
        )
        .expect("upload");
    let recorded = uploads.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, "https://jandan.net/api/upload/files");
    // fileName/mime fall back to the path when not supplied.
    assert!(recorded[0].3.ends_with(".jpg"));
    assert_eq!(recorded[0].4, "image/jpeg");
}

#[test]
fn ureq_client_rejects_oversized_uploads_before_network() {
    let client = jandan_core::net::UreqClient::new(1, 0);
    let oversized = vec![0u8; jandan_core::net::MAX_UPLOAD_BYTES + 1];
    let err = client
        .post_multipart(&jandan_core::net::MultipartRequest {
            url: "https://jandan.net/api/upload/files",
            referer: None,
            fields: &[("post_id", "26402")],
            file_field: "files",
            file_name: "big.jpg",
            mime: "image/jpeg",
            file_bytes: &oversized,
        })
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
}

#[test]
fn service_vote_parses_error_envelope_and_dedups() {
    let client = MockClient::new();
    let votes = client.votes.clone();
    let service = Service::with_client(temp_store("vote"), Box::new(client));

    // OO on a post comment; reply uses the {error, msg} envelope.
    let params = json!({ "commentId": "6241099", "likeType": "pos", "dataType": "comment" });
    let first = service.dispatch("vote", &params).expect("vote");
    assert_eq!(first["voted"], json!(true));

    // The API unmarshals comment_id as uint64; it must be a JSON number.
    let recorded = votes.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0]["comment_id"], json!(6241099_u64));
    assert_eq!(recorded[0]["like_type"], "pos");
    drop(recorded);

    // Same target again is rejected by the local history.
    let err = service.dispatch("vote", &params).unwrap_err();
    assert_eq!(err.kind, "badRequest");
    assert_eq!(err.message, "你已经投过票了");

    // Invalid like_type / dataType.
    let err = service
        .dispatch("vote", &json!({ "commentId": "1", "likeType": "up" }))
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
    let err = service
        .dispatch(
            "vote",
            &json!({ "commentId": "1", "likeType": "pos", "dataType": "post" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");

    // A tucao vote lives in a separate dedup namespace.
    let tucao = service
        .dispatch(
            "vote",
            &json!({ "commentId": "6241099", "likeType": "neg", "dataType": "tucao" }),
        )
        .expect("tucao vote");
    assert_eq!(tucao["voted"], json!(true));
}

#[test]
fn service_vote_history_survives_restart() {
    let store = temp_store("vote_restart");
    let path = store.root().join("votes.json");
    let params = json!({ "commentId": "6241099", "likeType": "pos", "dataType": "comment" });

    let service = Service::with_client(store, Box::new(MockClient::new()));
    service.dispatch("vote", &params).expect("vote");
    assert!(path.exists());

    // A fresh service over the same sandbox still remembers the vote.
    let service = Service::with_client(
        Store::new(path.parent().unwrap()).expect("store"),
        Box::new(MockClient::new()),
    );
    let err = service.dispatch("vote", &params).unwrap_err();
    assert_eq!(err.kind, "badRequest");
    assert_eq!(err.message, "你已经投过票了");
}

#[test]
fn service_tucao_create_requires_login_and_trims_content() {
    let store = temp_store("tucao");
    let client = MockClient::new();
    let published = client.published.clone();
    let service = Service::with_client(store, Box::new(client));

    // Guests are rejected up front.
    let err = service
        .dispatch(
            "tucao.create",
            &json!({ "commentId": "6241099", "content": "哈哈" }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "auth");

    // Log in, then publish; content is trimmed before sending.
    service
        .dispatch(
            "auth.login",
            &json!({ "username": "jandan", "password": "secret123" }),
        )
        .expect("login");
    let result = service
        .dispatch(
            "tucao.create",
            &json!({ "commentId": "6241099", "content": "  哈哈  " }),
        )
        .expect("tucao");
    assert_eq!(result["commentId"], 7001234);

    let published = published.lock().unwrap();
    assert_eq!(published.len(), 1);
    // The API unmarshals comment_id as uint64; it must be a JSON number.
    assert_eq!(published[0]["comment_id"], json!(6241099_u64));
    assert_eq!(published[0]["content"], "哈哈");
    drop(published);

    // Empty content never reaches the network.
    let err = service
        .dispatch(
            "tucao.create",
            &json!({ "commentId": "6241099", "content": "   " }),
        )
        .unwrap_err();
    assert_eq!(err.kind, "badRequest");
}
