pub mod compat;
pub mod ed25519;
pub mod error;
pub mod gateway;
pub mod models;
pub mod rest;

pub use compat::VeiledCompatConfig;
pub use ed25519::verify_interaction_signature;
pub use error::{Result, VeiledError};
pub use gateway::{opcode, VeiledGatewayClient};
pub use models::*;
pub use rest::VeiledRestClient;

pub const DEFAULT_API_BASE: &str = "https://api.veiled.lol/api/v10";
pub const DEFAULT_GATEWAY_URL: &str =
    "wss://gateway.veiled.lol/?v=10&encoding=json&compress=zlib-stream";
pub const DEFAULT_CDN_URL: &str = "https://cdn.veiled.lol";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VeiledConfig {
    pub token: String,
    pub api_base: String,
    pub gateway_url: String,
}

impl VeiledConfig {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            api_base: DEFAULT_API_BASE.to_string(),
            gateway_url: DEFAULT_GATEWAY_URL.to_string(),
        }
    }

    pub fn with_api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = api_base.into();
        self
    }

    pub fn with_gateway_url(mut self, gateway_url: impl Into<String>) -> Self {
        self.gateway_url = gateway_url.into();
        self
    }

    pub fn authorization_header(&self) -> String {
        if self.token.starts_with("Bot ") {
            self.token.clone()
        } else {
            format!("Bot {}", self.token)
        }
    }

    pub fn route_url(&self, path: &str) -> String {
        let base = self.api_base.trim_end_matches('/');
        let rel = path.trim_start_matches('/');
        format!("{base}/{rel}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_v10_urls_and_bot_auth_header() {
        let cfg = VeiledConfig::new("123456789.secret_token");
        assert_eq!(cfg.authorization_header(), "Bot 123456789.secret_token");
        assert_eq!(
            cfg.route_url("/guilds/42/auto-moderation/rules"),
            "https://api.veiled.lol/api/v10/guilds/42/auto-moderation/rules"
        );
        assert_eq!(
            cfg.route_url("soundboard-default-sounds"),
            "https://api.veiled.lol/api/v10/soundboard-default-sounds"
        );
    }

    #[test]
    fn preserves_existing_bot_prefix() {
        let cfg = VeiledConfig::new("Bot 123456789.secret_token");
        assert_eq!(cfg.authorization_header(), "Bot 123456789.secret_token");
    }
}
