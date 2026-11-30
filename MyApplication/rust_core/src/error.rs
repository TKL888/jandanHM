//! Unified, serializable error type. Errors cross the FFI boundary as JSON so
//! the ArkTS layer can classify them (network / empty / auth / parse ...).

use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreError {
    /// Machine readable category. See `ErrorKind` constants below.
    pub kind: String,
    /// Human readable message, safe to show in the UI.
    pub message: String,
    /// Whether a retry button should be offered.
    pub retryable: bool,
}

pub mod kind {
    pub const NETWORK: &str = "network";
    pub const TIMEOUT: &str = "timeout";
    pub const HTTP: &str = "http";
    pub const PARSE: &str = "parse";
    pub const EMPTY: &str = "empty";
    pub const AUTH: &str = "auth";
    pub const NOT_FOUND: &str = "notFound";
    pub const STORAGE: &str = "storage";
    pub const BAD_REQUEST: &str = "badRequest";
    pub const INTERNAL: &str = "internal";
}

impl CoreError {
    pub fn new(kind: &str, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            kind: kind.to_string(),
            message: message.into(),
            retryable,
        }
    }

    pub fn network(msg: impl Into<String>) -> Self {
        Self::new(kind::NETWORK, msg, true)
    }

    pub fn timeout(msg: impl Into<String>) -> Self {
        Self::new(kind::TIMEOUT, msg, true)
    }

    pub fn http(status: u16, url: &str) -> Self {
        let retryable = status == 429 || status >= 500;
        Self::new(
            kind::HTTP,
            format!("服务器返回 {status}（{url}）"),
            retryable,
        )
    }

    pub fn parse(msg: impl Into<String>) -> Self {
        Self::new(kind::PARSE, msg, false)
    }

    pub fn empty(msg: impl Into<String>) -> Self {
        Self::new(kind::EMPTY, msg, false)
    }

    pub fn auth(msg: impl Into<String>) -> Self {
        Self::new(kind::AUTH, msg, false)
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(kind::NOT_FOUND, msg, false)
    }

    pub fn storage(msg: impl Into<String>) -> Self {
        Self::new(kind::STORAGE, msg, false)
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(kind::BAD_REQUEST, msg, false)
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(kind::INTERNAL, msg, true)
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.kind, self.message)
    }
}

impl std::error::Error for CoreError {}

pub type Result<T> = std::result::Result<T, CoreError>;
