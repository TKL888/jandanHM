//! Sandbox persistence: favorites, settings, feed/comment page cache and an
//! LRU-by-size image cache. All paths are supplied by ArkTS (`context.filesDir`),
//! so no hard-coded absolute paths or extra OHOS permissions are needed.

use crate::error::{CoreError, Result};
use crate::model::{CacheInfo, FeedItem, Settings, UserInfo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const FEED_TTL_SECS: u64 = 300;
const COMMENT_TTL_SECS: u64 = 120;
/// How long an OO/XX vote is remembered for local dedup, mirroring the web
/// client's 7-day `hasVoted` localStorage history.
const VOTE_TTL_SECS: u64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct CachedPage {
    ts: u64,
    payload: String,
}

pub struct Store {
    root: PathBuf,
    image_dir: PathBuf,
    feed_dir: PathBuf,
    favorites: Mutex<Vec<FeedItem>>,
    settings: Mutex<Settings>,
    page_ids: Mutex<HashMap<String, String>>,
    user: Mutex<Option<UserInfo>>,
    /// `{data_type}:{comment_id}` → vote timestamp; local OO/XX dedup.
    votes: Mutex<HashMap<String, u64>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fnv1a(value: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| CoreError::storage("invalid cache path"))?;
    fs::create_dir_all(parent).map_err(|e| CoreError::storage(e.to_string()))?;
    let tmp = path.with_extension("tmp");
    let body = serde_json::to_vec(value).map_err(|e| CoreError::storage(e.to_string()))?;
    fs::write(&tmp, body).map_err(|e| CoreError::storage(e.to_string()))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| CoreError::storage(e.to_string()))?;
    Ok(())
}

fn read_json(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn extension_of(url: &str) -> String {
    let clean = url.split('?').next().unwrap_or(url);
    let name = clean.rsplit('/').next().unwrap_or("");
    let ext = name.rsplit('.').next().unwrap_or("");
    let ext: String = ext
        .chars()
        .take(5)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" => ext.to_ascii_lowercase(),
        _ => "jpg".to_string(),
    }
}

pub fn mime_of(path: &str) -> String {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        _ => "image/jpeg",
    }
    .to_string()
}

impl Store {
    /// # Errors
    /// Returns `CoreError::storage` if the cache directories cannot be created.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let image_dir = root.join("imgcache");
        let feed_dir = root.join("pagecache");
        fs::create_dir_all(&image_dir).map_err(|e| CoreError::storage(e.to_string()))?;
        fs::create_dir_all(&feed_dir).map_err(|e| CoreError::storage(e.to_string()))?;

        let favorites: Vec<FeedItem> = read_json(&root.join("favorites.json"))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let settings: Settings = read_json(&root.join("settings.json"))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let user: Option<UserInfo> = read_json(&root.join("user.json"))
            .and_then(|v| serde_json::from_value(v).ok())
            .filter(|u: &UserInfo| u.is_logged_in());
        let now = now_secs();
        let votes: HashMap<String, u64> = read_json(&root.join("votes.json"))
            .and_then(|v| serde_json::from_value::<HashMap<String, u64>>(v).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, ts)| now.saturating_sub(*ts) <= VOTE_TTL_SECS)
            .collect();

        Ok(Self {
            root,
            image_dir,
            feed_dir,
            favorites: Mutex::new(favorites),
            settings: Mutex::new(settings),
            page_ids: Mutex::new(HashMap::new()),
            user: Mutex::new(user),
            votes: Mutex::new(votes),
        })
    }

    /// Sandbox root supplied by ArkTS (`context.filesDir`).
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn lock<T>(mutex: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>> {
        mutex
            .lock()
            .map_err(|_| CoreError::internal("数据锁已损坏"))
    }

    // ----- favorites -------------------------------------------------------

    /// # Errors
    /// Returns `CoreError::internal` if the favorites lock is poisoned.
    pub fn favorites(&self) -> Result<Vec<FeedItem>> {
        Ok(Self::lock(&self.favorites)?.clone())
    }

    /// # Errors
    /// Returns `CoreError::internal` if the favorites lock is poisoned.
    pub fn is_favorite(&self, id: &str) -> Result<bool> {
        Ok(Self::lock(&self.favorites)?.iter().any(|i| i.id == id))
    }

    /// Returns the new favorite state.
    ///
    /// # Errors
    /// Returns `CoreError::internal` if the favorites lock is poisoned, or
    /// `CoreError::storage` if the updated list cannot be persisted.
    pub fn toggle_favorite(&self, item: &FeedItem) -> Result<bool> {
        let mut list = Self::lock(&self.favorites)?;
        if let Some(pos) = list.iter().position(|i| i.id == item.id) {
            list.remove(pos);
            drop(list);
            self.persist_favorites()?;
            Ok(false)
        } else {
            list.insert(0, item.clone());
            drop(list);
            self.persist_favorites()?;
            Ok(true)
        }
    }

    /// # Errors
    /// Returns `CoreError::internal` if the favorites lock is poisoned, or
    /// `CoreError::storage` if the updated list cannot be persisted.
    pub fn remove_favorite(&self, id: &str) -> Result<()> {
        Self::lock(&self.favorites)?.retain(|i| i.id != id);
        self.persist_favorites()
    }

    fn persist_favorites(&self) -> Result<()> {
        let list = Self::lock(&self.favorites)?.clone();
        let value = serde_json::to_value(list).map_err(|e| CoreError::storage(e.to_string()))?;
        write_json(&self.root.join("favorites.json"), &value)
    }

    // ----- settings --------------------------------------------------------

    /// # Errors
    /// Returns `CoreError::internal` if the settings lock is poisoned.
    pub fn settings(&self) -> Result<Settings> {
        Ok(Self::lock(&self.settings)?.clone())
    }

    /// # Errors
    /// Returns `CoreError::internal` if the settings lock is poisoned, or
    /// `CoreError::storage` if the settings cannot be serialized or written.
    pub fn update_settings(&self, value: &Value) -> Result<Settings> {
        let mut current = Self::lock(&self.settings)?;
        if let Some(v) = value.get("darkMode").and_then(Value::as_bool) {
            current.dark_mode = v;
        }
        if let Some(v) = value.get("wifiOnly").and_then(Value::as_bool) {
            current.wifi_only = v;
        }
        if let Some(v) = value.get("imageQuality").and_then(Value::as_str) {
            current.image_quality = v.to_string();
        }
        if let Some(v) = value.get("fontScale").and_then(Value::as_i64) {
            current.font_scale = v as i32;
        }
        if let Some(v) = value.get("maxImageCacheMb").and_then(Value::as_u64) {
            current.max_image_cache_mb = v.clamp(32, 1024);
        }
        let snapshot = current.clone();
        drop(current);
        let json =
            serde_json::to_value(&snapshot).map_err(|e| CoreError::storage(e.to_string()))?;
        write_json(&self.root.join("settings.json"), &json)?;
        Ok(snapshot)
    }

    // ----- discovered SPA page ids ----------------------------------------

    pub fn page_id(&self, channel_id: &str) -> Option<String> {
        Self::lock(&self.page_ids).ok()?.get(channel_id).cloned()
    }

    pub fn set_page_id(&self, channel_id: &str, id: &str) {
        if let Ok(mut map) = Self::lock(&self.page_ids) {
            map.insert(channel_id.to_string(), id.to_string());
        }
    }

    // ----- page cache ------------------------------------------------------

    fn page_path(&self, key: &str) -> PathBuf {
        self.feed_dir.join(format!("{}.json", fnv1a(key)))
    }

    /// `Ok(Some((payload, fresh)))`; stale payloads are still returned so the
    /// service can serve them when the network is unavailable.
    pub fn page_get(&self, key: &str, ttl: u64) -> Option<(String, bool)> {
        let value = read_json(&self.page_path(key))?;
        let cached: CachedPage = serde_json::from_value(value).ok()?;
        let fresh = now_secs().saturating_sub(cached.ts) <= ttl;
        Some((cached.payload, fresh))
    }

    pub fn page_put(&self, key: &str, payload: &str) {
        let _ = write_json(
            &self.page_path(key),
            &json!({ "ts": now_secs(), "payload": payload }),
        );
    }

    pub fn feed_ttl() -> u64 {
        FEED_TTL_SECS
    }

    pub fn comment_ttl() -> u64 {
        COMMENT_TTL_SECS
    }

    // ----- image cache -----------------------------------------------------

    pub fn image_path(&self, url: &str) -> PathBuf {
        self.image_dir
            .join(format!("{}.{}", fnv1a(url), extension_of(url)))
    }

    pub fn image_hit(&self, url: &str) -> Option<(PathBuf, u64)> {
        let path = self.image_path(url);
        let size = fs::metadata(&path).ok()?.len();
        if size == 0 {
            return None;
        }
        Some((path, size))
    }

    /// # Errors
    /// Returns `CoreError::storage` if the image file cannot be written.
    pub fn image_write(&self, url: &str, bytes: &[u8]) -> Result<(PathBuf, u64)> {
        let path = self.image_path(url);
        fs::write(&path, bytes).map_err(|e| CoreError::storage(e.to_string()))?;
        Ok((path, bytes.len() as u64))
    }

    /// # Errors
    /// Currently never returns an error: directory scan and removal failures
    /// are ignored. The `Result` is kept for future IO error reporting.
    pub fn crop_images(&self, max_mb: u64) -> Result<()> {
        let limit = max_mb.saturating_mul(1024 * 1024);
        let mut entries: Vec<(PathBuf, u64, u64)> = Vec::new();
        let mut total = 0u64;
        if let Ok(dir) = fs::read_dir(&self.image_dir) {
            for entry in dir.flatten() {
                if let Ok(meta) = entry.metadata() {
                    let modified = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    total = total.saturating_add(meta.len());
                    entries.push((entry.path(), meta.len(), modified));
                }
            }
        }
        if total <= limit {
            return Ok(());
        }
        entries.sort_by_key(|e| e.2);
        for (path, size, _) in entries {
            if total <= limit {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
        Ok(())
    }

    /// # Errors
    /// Currently never returns an error: directory scan and removal failures
    /// are ignored. The `Result` is kept for future IO error reporting.
    pub fn clear_images(&self) -> Result<()> {
        if let Ok(dir) = fs::read_dir(&self.image_dir) {
            for entry in dir.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }

    pub fn clear_pages(&self) {
        if let Ok(dir) = fs::read_dir(&self.feed_dir) {
            for entry in dir.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    // ----- logged-in user ---------------------------------------------------

    /// Locally cached `UserInfo`; `None` when logged out.
    pub fn user(&self) -> Option<UserInfo> {
        Self::lock(&self.user).ok()?.clone()
    }

    /// # Errors
    /// Returns `CoreError::internal` if the user lock is poisoned, or
    /// `CoreError::storage` if the profile cannot be persisted.
    pub fn set_user(&self, user: &UserInfo) -> Result<()> {
        *Self::lock(&self.user)? = Some(user.clone());
        let value = serde_json::to_value(user).map_err(|e| CoreError::storage(e.to_string()))?;
        write_json(&self.root.join("user.json"), &value)
    }

    /// # Errors
    /// Returns `CoreError::internal` if the user lock is poisoned, or
    /// `CoreError::storage` if the profile file cannot be removed.
    pub fn clear_user(&self) -> Result<()> {
        *Self::lock(&self.user)? = None;
        let path = self.root.join("user.json");
        if path.exists() {
            fs::remove_file(&path).map_err(|e| CoreError::storage(e.to_string()))?;
        }
        Ok(())
    }

    // ----- OO/XX vote history ----------------------------------------------

    /// Whether this comment (or tucao) was already voted recently.
    pub fn has_voted(&self, data_type: &str, comment_id: &str) -> bool {
        let key = format!("{data_type}:{comment_id}");
        match Self::lock(&self.votes) {
            Ok(map) => map
                .get(&key)
                .is_some_and(|ts| now_secs().saturating_sub(*ts) <= VOTE_TTL_SECS),
            Err(_) => false,
        }
    }

    /// Records a successful vote; prunes expired entries while persisting.
    ///
    /// # Errors
    /// Returns `CoreError::internal` if the votes lock is poisoned, or
    /// `CoreError::storage` if the history cannot be written.
    pub fn mark_voted(&self, data_type: &str, comment_id: &str) -> Result<()> {
        let snapshot = {
            let mut map = Self::lock(&self.votes)?;
            let now = now_secs();
            map.retain(|_, ts| now.saturating_sub(*ts) <= VOTE_TTL_SECS);
            map.insert(format!("{data_type}:{comment_id}"), now);
            map.clone()
        };
        let value =
            serde_json::to_value(&snapshot).map_err(|e| CoreError::storage(e.to_string()))?;
        write_json(&self.root.join("votes.json"), &value)
    }

    /// # Errors
    /// Returns `CoreError::internal` if the favorites lock is poisoned.
    pub fn cache_info(&self) -> Result<CacheInfo> {
        let mut image_count = 0u64;
        let mut image_bytes = 0u64;
        if let Ok(dir) = fs::read_dir(&self.image_dir) {
            for entry in dir.flatten() {
                if let Ok(meta) = entry.metadata() {
                    image_count += 1;
                    image_bytes += meta.len();
                }
            }
        }
        let feed_entries = fs::read_dir(&self.feed_dir)
            .map(|d| d.count() as u64)
            .unwrap_or(0);
        let favorite_count = Self::lock(&self.favorites)?.len() as u64;
        Ok(CacheInfo {
            image_count,
            image_bytes,
            feed_entries,
            favorite_count,
        })
    }
}
