use thiserror::Error;

#[derive(Debug, Error)]
pub enum VeiledError {
    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("WebSocket transport error: {0}")]
    WebSocket(#[from] Box<tokio_tungstenite::tungstenite::Error>),

    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Zlib decompression error: {0}")]
    Zlib(String),

    #[error("Veiled API error (HTTP {status}, code {code:?}): {message}")]
    Api {
        status: u16,
        code: Option<i64>,
        message: String,
        body: String,
    },

    #[error("Rate limit retries exhausted after {attempts} attempts")]
    RateLimitExhausted { attempts: u32 },

    #[error("Invalid header value: {0}")]
    InvalidHeader(String),

    #[error("Gateway closed unexpectedly: {0}")]
    GatewayClosed(String),
}

impl From<tokio_tungstenite::tungstenite::Error> for VeiledError {
    fn from(err: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::WebSocket(Box::new(err))
    }
}

pub type Result<T> = std::result::Result<T, VeiledError>;
