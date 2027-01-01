use crate::{DEFAULT_API_BASE, DEFAULT_CDN_URL, DEFAULT_GATEWAY_URL};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VeiledCompatConfig {
    pub api_base: String,
    pub gateway_url: String,
    pub cdn_url: String,
}

impl Default for VeiledCompatConfig {
    fn default() -> Self {
        Self {
            api_base: DEFAULT_API_BASE.to_string(),
            gateway_url: DEFAULT_GATEWAY_URL.to_string(),
            cdn_url: DEFAULT_CDN_URL.to_string(),
        }
    }
}

impl VeiledCompatConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = api_base.into();
        self
    }

    pub fn with_gateway_url(mut self, gateway_url: impl Into<String>) -> Self {
        self.gateway_url = gateway_url.into();
        self
    }

    pub fn with_cdn_url(mut self, cdn_url: impl Into<String>) -> Self {
        self.cdn_url = cdn_url.into();
        self
    }

    pub fn twilight_proxy_url(&self) -> String {
        let trimmed = self.api_base.trim_end_matches('/');
        trimmed
            .strip_suffix("/api/v10")
            .unwrap_or(trimmed)
            .to_string()
    }

    pub fn twilight_proxy_host(&self) -> String {
        let origin = self.twilight_proxy_url();
        origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
            .unwrap_or(&origin)
            .to_string()
    }

    pub fn twilight_use_http(&self) -> bool {
        self.api_base.trim().starts_with("http://")
    }

    pub fn twilight_gateway_proxy_url(&self) -> String {
        let base = self
            .gateway_url
            .split('?')
            .next()
            .unwrap_or(&self.gateway_url);
        base.trim_end_matches('/').to_string()
    }

    pub fn serenity_base_url(&self) -> String {
        self.api_base.trim_end_matches('/').to_string()
    }

    pub fn serenity_proxy_url(&self) -> String {
        self.twilight_proxy_url()
    }

    pub fn gateway_url(&self) -> &str {
        &self.gateway_url
    }

    pub fn cdn_url(&self) -> &str {
        &self.cdn_url
    }

    pub fn env_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("VEILED_API_BASE", self.serenity_base_url()),
            ("VEILED_GATEWAY_URL", self.gateway_url.clone()),
            ("VEILED_CDN_URL", self.cdn_url.clone()),
            ("TWILIGHT_HTTP_PROXY", self.twilight_proxy_url()),
            ("TWILIGHT_HTTP_PROXY_HOST", self.twilight_proxy_host()),
            ("SERENITY_API_BASE", self.serenity_base_url()),
            ("SERENITY_HTTP_PROXY", self.serenity_proxy_url()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_twilight_and_serenity_urls() {
        let compat = VeiledCompatConfig::default();
        assert_eq!(compat.twilight_proxy_url(), "https://api.veiled.lol");
        assert_eq!(compat.twilight_proxy_host(), "api.veiled.lol");
        assert!(!compat.twilight_use_http());
        assert_eq!(
            compat.twilight_gateway_proxy_url(),
            "wss://gateway.veiled.lol"
        );
        assert_eq!(compat.serenity_base_url(), "https://api.veiled.lol/api/v10");
        assert_eq!(compat.serenity_proxy_url(), "https://api.veiled.lol");
        assert_eq!(
            compat.gateway_url(),
            "wss://gateway.veiled.lol/?v=10&encoding=json&compress=zlib-stream"
        );
        assert_eq!(compat.cdn_url(), "https://cdn.veiled.lol");
    }

    #[test]
    fn supports_custom_self_hosted_endpoints() {
        let compat = VeiledCompatConfig::new()
            .with_api_base("http://127.0.0.1:4910/api/v10/")
            .with_gateway_url("ws://127.0.0.1:4910/?v=10&encoding=json&compress=zlib-stream");
        assert_eq!(compat.twilight_proxy_url(), "http://127.0.0.1:4910");
        assert_eq!(compat.twilight_proxy_host(), "127.0.0.1:4910");
        assert!(compat.twilight_use_http());
        assert_eq!(compat.twilight_gateway_proxy_url(), "ws://127.0.0.1:4910");
        assert_eq!(compat.serenity_base_url(), "http://127.0.0.1:4910/api/v10");
        assert_eq!(compat.serenity_proxy_url(), "http://127.0.0.1:4910");
    }
}
