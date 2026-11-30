//! Blocking HTTP client with timeouts, bounded retries and a size cap.
//! The interface is a trait so the whole service can be driven by a mock in
//! host tests without touching the network.

use crate::api;
use crate::error::{CoreError, Result};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const MAX_IMAGE_BYTES: usize = 24 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
/// Site-side limit for UGC image uploads (matches the web upload zone).
pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;

pub trait HttpClient: Send + Sync {
    /// # Errors
    /// Returns `CoreError::http` for non-success status codes and
    /// `CoreError::timeout` / `CoreError::network` for transport failures.
    fn get_text(&self, url: &str, referer: Option<&str>) -> Result<String>;

    /// # Errors
    /// Returns `CoreError::http` for non-success status codes,
    /// `CoreError::timeout` / `CoreError::network` for transport failures,
    /// `CoreError::empty` for an empty body, and `CoreError::network` when the
    /// image exceeds the size cap.
    fn get_bytes(&self, url: &str, referer: Option<&str>) -> Result<Vec<u8>>;

    /// JSON API call (`GET` or `POST`). Unlike `get_text`, the response body is
    /// returned even for non-2xx statuses: the jandan API reports failures
    /// in-band as `{"code":..,"msg":..}`. Only transport failures produce
    /// errors. Cookies are tracked across calls.
    ///
    /// # Errors
    /// Returns `CoreError::bad_request` for an unsupported method,
    /// `CoreError::timeout` / `CoreError::network` for transport failures and
    /// `CoreError::parse` when the body is not valid UTF-8 sized JSON.
    fn request_json(
        &self,
        method: &str,
        url: &str,
        referer: Option<&str>,
        body: Option<&str>,
    ) -> Result<String>;

    /// Multipart form upload (one file part plus scalar text fields). The
    /// response body is returned for any status so in-band
    /// `{"code":..,"msg":..}` errors can be reported by the caller.
    ///
    /// # Errors
    /// Returns `CoreError::bad_request` when the file exceeds
    /// [`MAX_UPLOAD_BYTES`], `CoreError::timeout` / `CoreError::network` for
    /// transport failures and `CoreError::parse` for non-UTF-8 bodies.
    fn post_multipart(&self, request: &MultipartRequest) -> Result<String>;

    /// Drops every tracked cookie (used by logout).
    fn clear_cookies(&self) {}
}

/// One multipart upload: scalar text fields plus a single binary file part.
pub struct MultipartRequest<'a> {
    pub url: &'a str,
    pub referer: Option<&'a str>,
    pub fields: &'a [(&'a str, &'a str)],
    pub file_field: &'a str,
    pub file_name: &'a str,
    pub mime: &'a str,
    pub file_bytes: &'a [u8],
}

/// Builds a `multipart/form-data` body with an explicit boundary. Kept as a
/// free function so the encoding can be unit-tested without a network.
pub fn encode_multipart(boundary: &str, request: &MultipartRequest) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in request.fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
            request.file_field, request.file_name, request.mime
        )
        .as_bytes(),
    );
    body.extend_from_slice(request.file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Minimal cookie jar scoped to `*.jandan.net`. Set-Cookie attributes other
/// than `name=value` are ignored; the jar optionally persists itself as a JSON
/// object so the login session survives an app restart.
pub struct CookieJar {
    cookies: Mutex<BTreeMap<String, String>>,
    path: Option<PathBuf>,
}

impl CookieJar {
    pub fn in_memory() -> Self {
        Self {
            cookies: Mutex::new(BTreeMap::new()),
            path: None,
        }
    }

    pub fn persistent(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let cookies = Self::load(&path);
        Self {
            cookies: Mutex::new(cookies),
            path: Some(path),
        }
    }

    fn load(path: &Path) -> BTreeMap<String, String> {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn is_jandan_host(host: &str) -> bool {
        host == "jandan.net" || host.ends_with(".jandan.net")
    }

    /// `Cookie: a=1; b=2` header value for the given request host.
    pub fn header_value(&self, host: &str) -> Option<String> {
        if !Self::is_jandan_host(host) {
            return None;
        }
        let map = self.cookies.lock().ok()?;
        if map.is_empty() {
            return None;
        }
        Some(
            map.iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<String>>()
                .join("; "),
        )
    }

    /// Stores raw `Set-Cookie` header values (`name=value; Path=/; ...`).
    pub fn store(&self, set_cookies: &[String]) {
        if set_cookies.is_empty() {
            return;
        }
        let mut changed = false;
        if let Ok(mut map) = self.cookies.lock() {
            for raw in set_cookies {
                let Some((name, rest)) = raw.split_once('=') else {
                    continue;
                };
                let name = name.trim();
                if name.is_empty() {
                    continue;
                }
                let value = rest.split(';').next().unwrap_or("").trim();
                map.insert(name.to_string(), value.to_string());
                changed = true;
            }
        }
        if changed {
            self.save();
        }
    }

    pub fn clear(&self) {
        if let Ok(mut map) = self.cookies.lock() {
            map.clear();
        }
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Ok(map) = self.cookies.lock() {
            if let Ok(bytes) = serde_json::to_vec(&*map) {
                let _ = fs::write(path, bytes);
            }
        }
    }
}

fn transport_error(err: ureq::Error, url: &str) -> CoreError {
    let message = err.to_string();
    let lower = message.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("timeout") {
        CoreError::timeout(format!("请求超时：{url}"))
    } else {
        CoreError::network(format!("网络请求失败：{message}"))
    }
}

/// Cheap per-process random hex source for the multipart boundary; the exact
/// value only needs to differ between calls, not be cryptographically strong.
fn rand_boundary() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut seed = STATE.fetch_add(1, Ordering::Relaxed);
    // xorshift64* keeps this dependency-free and deterministic per call site.
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    // Fold the wall clock in so restarts do not repeat the sequence.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ now
}

pub struct UreqClient {
    agent: ureq::Agent,
    retries: u32,
    jar: Arc<CookieJar>,
}

impl UreqClient {
    pub fn new(timeout_secs: u64, retries: u32) -> Self {
        Self::build(timeout_secs, retries, CookieJar::in_memory())
    }

    pub fn with_cookies(timeout_secs: u64, retries: u32, cookie_path: impl Into<PathBuf>) -> Self {
        Self::build(timeout_secs, retries, CookieJar::persistent(cookie_path))
    }

    fn build(timeout_secs: u64, retries: u32, jar: CookieJar) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(timeout_secs))
            .timeout_connect(Duration::from_secs(6))
            .timeout_read(Duration::from_secs(timeout_secs))
            .redirects(3)
            .user_agent(api::USER_AGENT)
            .build();
        Self {
            agent,
            retries,
            jar: Arc::new(jar),
        }
    }

    fn call(&self, url: &str, referer: Option<&str>) -> Result<ureq::Response> {
        let mut last: Option<CoreError> = None;
        for attempt in 0..=self.retries {
            let mut request = self
                .agent
                .get(url)
                .set(
                    "Accept",
                    "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
                )
                .set("Accept-Language", "zh-CN,zh;q=0.9")
                .set("Accept-Encoding", "gzip");
            if let Some(referer) = referer {
                request = request.set("Referer", referer);
            }
            match request.call() {
                Ok(response) => return Ok(response),
                Err(ureq::Error::Status(code, _)) => {
                    return Err(CoreError::http(code, url));
                }
                Err(err) => {
                    last = Some(transport_error(err, url));
                }
            }
            if attempt < self.retries {
                std::thread::sleep(Duration::from_millis(250 * (1 << attempt)));
            }
        }
        Err(last.unwrap_or_else(|| CoreError::network("未知网络错误")))
    }

    /// Single JSON API attempt. Non-2xx statuses are NOT errors: the body is
    /// returned so the caller can read the in-band `{code, msg}` envelope.
    fn api_attempt(
        &self,
        method: &str,
        url: &str,
        referer: Option<&str>,
        body: Option<&str>,
    ) -> Result<String> {
        let verb = match method.to_ascii_uppercase().as_str() {
            "GET" => "GET",
            "POST" => "POST",
            other => {
                return Err(CoreError::bad_request(format!("不支持的请求方法：{other}")));
            }
        };
        let host = url::Url::parse(url)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_string))
            .unwrap_or_default();

        let mut request = self
            .agent
            .request(verb, url)
            .set("Accept", "application/json")
            .set("Accept-Language", "zh-CN,zh;q=0.9")
            .set("Accept-Encoding", "gzip")
            .set("X-Requested-With", "XMLHttpRequest");
        if let Some(referer) = referer {
            request = request.set("Referer", referer);
        }
        if let Some(cookie) = self.jar.header_value(&host) {
            request = request.set("Cookie", cookie.as_str());
        }

        let result = if verb == "POST" {
            let payload = body.unwrap_or("{}");
            request
                .set("Content-Type", "application/json")
                .send_string(payload)
        } else {
            request.call()
        };

        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_code, response)) => response,
            Err(err) => return Err(transport_error(err, url)),
        };

        let set_cookies: Vec<String> = response
            .all("set-cookie")
            .iter()
            .map(|value| value.to_string())
            .collect();
        self.jar.store(&set_cookies);

        let mut reader = response.into_reader().take(MAX_TEXT_BYTES as u64);
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| CoreError::network(format!("读取响应失败：{e}")))?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

impl HttpClient for UreqClient {
    fn post_multipart(&self, request: &MultipartRequest) -> Result<String> {
        let file_bytes = request.file_bytes;
        if file_bytes.is_empty() {
            return Err(CoreError::bad_request("上传的文件为空"));
        }
        if file_bytes.len() > MAX_UPLOAD_BYTES {
            return Err(CoreError::bad_request("文件超过 10MB，无法上传"));
        }
        if request.file_name.is_empty() || request.file_field.is_empty() {
            return Err(CoreError::bad_request("上传文件名不能为空"));
        }
        // Boundary collision with the payload is practically impossible for a
        // random hex value; the server only needs it to not appear in content.
        let boundary = format!("jandan{:016x}", rand_boundary());
        let body = encode_multipart(&boundary, request);
        let host = url::Url::parse(request.url)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_string))
            .unwrap_or_default();

        let mut req = self
            .agent
            .post(request.url)
            .set("Accept", "application/json")
            .set("Accept-Language", "zh-CN,zh;q=0.9")
            .set("X-Requested-With", "XMLHttpRequest")
            .set(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}").as_str(),
            );
        if let Some(referer) = request.referer {
            req = req.set("Referer", referer);
        }
        if let Some(cookie) = self.jar.header_value(&host) {
            req = req.set("Cookie", cookie.as_str());
        }

        let result = req.send_bytes(&body);
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_code, response)) => response,
            Err(err) => return Err(transport_error(err, request.url)),
        };
        let set_cookies: Vec<String> = response
            .all("set-cookie")
            .iter()
            .map(|value| value.to_string())
            .collect();
        self.jar.store(&set_cookies);

        let mut reader = response.into_reader().take(MAX_TEXT_BYTES as u64);
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| CoreError::network(format!("读取响应失败：{e}")))?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn get_text(&self, url: &str, referer: Option<&str>) -> Result<String> {
        let response = self.call(url, referer)?;
        let mut reader = response.into_reader().take(MAX_TEXT_BYTES as u64);
        let mut body = Vec::new();
        reader
            .read_to_end(&mut body)
            .map_err(|e| CoreError::network(format!("读取响应失败：{e}")))?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    fn get_bytes(&self, url: &str, referer: Option<&str>) -> Result<Vec<u8>> {
        let response = self.call(url, referer)?;
        let mut reader = response.into_reader().take((MAX_IMAGE_BYTES + 1) as u64);
        let mut body = Vec::new();
        reader
            .read_to_end(&mut body)
            .map_err(|e| CoreError::network(format!("读取图片失败：{e}")))?;
        if body.len() > MAX_IMAGE_BYTES {
            return Err(CoreError::network("图片超过 24MB，已跳过"));
        }
        if body.is_empty() {
            return Err(CoreError::empty("图片内容为空"));
        }
        Ok(body)
    }

    fn request_json(
        &self,
        method: &str,
        url: &str,
        referer: Option<&str>,
        body: Option<&str>,
    ) -> Result<String> {
        let mut last: Option<CoreError> = None;
        for attempt in 0..=self.retries {
            match self.api_attempt(method, url, referer, body) {
                Ok(text) => return Ok(text),
                Err(error) => {
                    if error.kind == crate::error::kind::BAD_REQUEST {
                        return Err(error);
                    }
                    last = Some(error);
                }
            }
            if attempt < self.retries {
                std::thread::sleep(Duration::from_millis(250 * (1 << attempt)));
            }
        }
        Err(last.unwrap_or_else(|| CoreError::network("未知网络错误")))
    }

    fn clear_cookies(&self) {
        self.jar.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_multipart_body() {
        let request = MultipartRequest {
            url: "https://jandan.net/api/upload/files",
            referer: None,
            fields: &[("post_id", "26402")],
            file_field: "files",
            file_name: "cat.jpg",
            mime: "image/jpeg",
            file_bytes: b"\xff\xd8fake",
        };
        let body = encode_multipart("bnd", &request);
        // The binary payload makes the body non-UTF-8; header checks use a
        // lossy conversion, payload checks use raw byte windows.
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains(
            "--bnd\r\nContent-Disposition: form-data; name=\"post_id\"\r\n\r\n26402\r\n"
        ));
        assert!(text.contains("name=\"files\"; filename=\"cat.jpg\""));
        assert!(text.contains("Content-Type: image/jpeg\r\n\r\n"));
        assert!(text.ends_with("\r\n--bnd--\r\n"));
        assert!(body.ends_with(b"\r\n--bnd--\r\n"));
        // Binary payload must survive untouched.
        assert!(body.windows(6).any(|w| w == b"\xff\xd8fake"));
    }

    #[test]
    fn boundaries_differ_between_calls() {
        assert_ne!(rand_boundary(), rand_boundary());
    }
}
