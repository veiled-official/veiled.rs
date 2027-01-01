use std::time::Duration;

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, USER_AGENT};
use reqwest::multipart::{Form, Part};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Result, VeiledError};
use crate::models::*;
use crate::VeiledConfig;

const AUDIT_LOG_REASON_HEADER: &str = "X-Audit-Log-Reason";
const DEFAULT_USER_AGENT: &str = "VeiledRs (https://veiled.lol, 0.1.0)";

#[derive(Debug, Clone)]
pub struct VeiledRestClient {
    http: reqwest::Client,
    config: VeiledConfig,
    max_retries: u32,
}

impl VeiledRestClient {
    pub fn new(token: impl Into<String>) -> Self {
        Self::from_config(VeiledConfig::new(token))
    }

    pub fn from_config(config: VeiledConfig) -> Self {
        Self {
            http: reqwest::Client::new(),
            config,
            max_retries: 5,
        }
    }

    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    pub fn config(&self) -> &VeiledConfig {
        &self.config
    }

    fn build_headers(&self, audit_log_reason: Option<&str>) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&self.config.authorization_header())
                .map_err(|e| VeiledError::InvalidHeader(e.to_string()))?,
        );
        headers.insert(USER_AGENT, HeaderValue::from_static(DEFAULT_USER_AGENT));

        if let Some(reason) = audit_log_reason {
            let encoded = utf8_percent_encode(reason, NON_ALPHANUMERIC).to_string();
            headers.insert(
                HeaderName::from_static("x-audit-log-reason"),
                HeaderValue::from_str(&encoded)
                    .map_err(|e| VeiledError::InvalidHeader(e.to_string()))?,
            );
        }

        let _ = AUDIT_LOG_REASON_HEADER;
        Ok(headers)
    }

    async fn execute_with_retry<F>(&self, mut make_request: F) -> Result<reqwest::Response>
    where
        F: FnMut() -> reqwest::RequestBuilder,
    {
        for attempt in 0..=self.max_retries {
            let resp = make_request().send().await?;
            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                if attempt == self.max_retries {
                    return Err(VeiledError::RateLimitExhausted {
                        attempts: self.max_retries + 1,
                    });
                }
                let header_delay = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<f64>().ok());

                let body_text = resp.text().await.unwrap_or_default();
                let body_delay = serde_json::from_str::<Value>(&body_text)
                    .ok()
                    .and_then(|v| v.get("retry_after").and_then(Value::as_f64));

                let wait_secs = header_delay.or(body_delay).unwrap_or(0.5).max(0.0);
                tokio::time::sleep(Duration::from_secs_f64(wait_secs)).await;
                continue;
            }
            return Ok(resp);
        }
        Err(VeiledError::RateLimitExhausted {
            attempts: self.max_retries + 1,
        })
    }

    async fn parse_response<T: DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            let parsed = serde_json::from_str::<Value>(&text).ok();
            let code = parsed
                .as_ref()
                .and_then(|v| v.get("code"))
                .and_then(Value::as_i64);
            let message = parsed
                .as_ref()
                .and_then(|v| v.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("API request failed")
                .to_string();
            return Err(VeiledError::Api {
                status: status.as_u16(),
                code,
                message,
                body: text,
            });
        }
        Ok(serde_json::from_str(&text)?)
    }

    async fn check_empty_response(resp: reqwest::Response) -> Result<()> {
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let text = resp.text().await.unwrap_or_default();
        let parsed = serde_json::from_str::<Value>(&text).ok();
        let code = parsed
            .as_ref()
            .and_then(|v| v.get("code"))
            .and_then(Value::as_i64);
        let message = parsed
            .as_ref()
            .and_then(|v| v.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("API request failed")
            .to_string();
        Err(VeiledError::Api {
            status: status.as_u16(),
            code,
            message,
            body: text,
        })
    }

    pub async fn request_json<B, T>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
        audit_log_reason: Option<&str>,
    ) -> Result<T>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let url = self.config.route_url(path);
        let headers = self.build_headers(audit_log_reason)?;
        let serialized = match body {
            Some(b) => Some(serde_json::to_vec(b)?),
            None => None,
        };

        let resp = self
            .execute_with_retry(|| {
                let mut req = self
                    .http
                    .request(method.clone(), &url)
                    .headers(headers.clone());
                if let Some(bytes) = &serialized {
                    req = req
                        .header("content-type", "application/json")
                        .body(bytes.clone());
                }
                req
            })
            .await?;

        Self::parse_response(resp).await
    }

    pub async fn request_no_content<B>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
        audit_log_reason: Option<&str>,
    ) -> Result<()>
    where
        B: Serialize + ?Sized,
    {
        let url = self.config.route_url(path);
        let headers = self.build_headers(audit_log_reason)?;
        let serialized = match body {
            Some(b) => Some(serde_json::to_vec(b)?),
            None => None,
        };

        let resp = self
            .execute_with_retry(|| {
                let mut req = self
                    .http
                    .request(method.clone(), &url)
                    .headers(headers.clone());
                if let Some(bytes) = &serialized {
                    req = req
                        .header("content-type", "application/json")
                        .body(bytes.clone());
                }
                req
            })
            .await?;

        Self::check_empty_response(resp).await
    }

    pub async fn get_current_user(&self) -> Result<User> {
        self.request_json::<Value, User>(Method::GET, "/users/@me", None, None)
            .await
    }

    pub async fn modify_current_user(&self, payload: &Value) -> Result<User> {
        self.request_json(Method::PATCH, "/users/@me", Some(payload), None)
            .await
    }

    pub async fn get_guild(&self, guild_id: &str) -> Result<Guild> {
        self.request_json::<Value, Guild>(Method::GET, &format!("/guilds/{guild_id}"), None, None)
            .await
    }

    pub async fn get_channel(&self, channel_id: &str) -> Result<Channel> {
        self.request_json::<Value, Channel>(
            Method::GET,
            &format!("/channels/{channel_id}"),
            None,
            None,
        )
        .await
    }

    pub async fn create_message(&self, channel_id: &str, payload: &Value) -> Result<Message> {
        self.request_json(
            Method::POST,
            &format!("/channels/{channel_id}/messages"),
            Some(payload),
            None,
        )
        .await
    }

    pub async fn create_message_with_file(
        &self,
        channel_id: &str,
        payload_json: &Value,
        filename: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<Message> {
        let url = self
            .config
            .route_url(&format!("/channels/{channel_id}/messages"));
        let headers = self.build_headers(None)?;
        let payload_str = serde_json::to_string(payload_json)?;
        let filename_owned = filename.to_string();
        let ct_owned = content_type.to_string();

        let resp = self
            .execute_with_retry(|| {
                let file_part = Part::bytes(bytes.clone())
                    .file_name(filename_owned.clone())
                    .mime_str(&ct_owned)
                    .unwrap_or_else(|_| Part::bytes(bytes.clone()));
                let form = Form::new()
                    .text("payload_json", payload_str.clone())
                    .part("files[0]", file_part);
                self.http
                    .post(&url)
                    .headers(headers.clone())
                    .multipart(form)
            })
            .await?;

        Self::parse_response(resp).await
    }

    pub async fn edit_message(
        &self,
        channel_id: &str,
        message_id: &str,
        payload: &Value,
    ) -> Result<Message> {
        self.request_json(
            Method::PATCH,
            &format!("/channels/{channel_id}/messages/{message_id}"),
            Some(payload),
            None,
        )
        .await
    }

    pub async fn delete_message(
        &self,
        channel_id: &str,
        message_id: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request_no_content::<Value>(
            Method::DELETE,
            &format!("/channels/{channel_id}/messages/{message_id}"),
            None,
            reason,
        )
        .await
    }

    pub async fn get_poll_answer_voters(
        &self,
        channel_id: &str,
        message_id: &str,
        answer_id: u64,
    ) -> Result<PollAnswerVoters> {
        self.request_json::<Value, PollAnswerVoters>(
            Method::GET,
            &format!("/channels/{channel_id}/polls/{message_id}/answers/{answer_id}"),
            None,
            None,
        )
        .await
    }

    pub async fn expire_poll(&self, channel_id: &str, message_id: &str) -> Result<Message> {
        self.request_json(
            Method::POST,
            &format!("/channels/{channel_id}/polls/{message_id}/expire"),
            Some(&json!({})),
            None,
        )
        .await
    }

    pub async fn create_global_command(
        &self,
        application_id: &str,
        payload: &Value,
    ) -> Result<ApplicationCommand> {
        self.request_json(
            Method::POST,
            &format!("/applications/{application_id}/commands"),
            Some(payload),
            None,
        )
        .await
    }

    pub async fn bulk_overwrite_global_commands(
        &self,
        application_id: &str,
        commands: &[Value],
    ) -> Result<Vec<ApplicationCommand>> {
        self.request_json(
            Method::PUT,
            &format!("/applications/{application_id}/commands"),
            Some(commands),
            None,
        )
        .await
    }

    pub async fn edit_application_command_permissions(
        &self,
        application_id: &str,
        guild_id: &str,
        command_id: &str,
        permissions: &[Value],
    ) -> Result<GuildApplicationCommandPermissions> {
        self.request_json(
            Method::PUT,
            &format!(
                "/applications/{application_id}/guilds/{guild_id}/commands/{command_id}/permissions"
            ),
            Some(&json!({ "permissions": permissions })),
            None,
        )
        .await
    }

    pub async fn add_guild_member(
        &self,
        guild_id: &str,
        user_id: &str,
        access_token: &str,
        nick: Option<&str>,
        roles: Option<&[String]>,
    ) -> Result<GuildMember> {
        let mut body = json!({ "access_token": access_token });
        if let Some(n) = nick {
            body["nick"] = json!(n);
        }
        if let Some(r) = roles {
            body["roles"] = json!(r);
        }
        self.request_json(
            Method::PUT,
            &format!("/guilds/{guild_id}/members/{user_id}"),
            Some(&body),
            None,
        )
        .await
    }

    pub async fn modify_guild_member(
        &self,
        guild_id: &str,
        user_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<GuildMember> {
        self.request_json(
            Method::PATCH,
            &format!("/guilds/{guild_id}/members/{user_id}"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn bulk_guild_ban(
        &self,
        guild_id: &str,
        user_ids: &[String],
        delete_message_seconds: Option<u32>,
        reason: Option<&str>,
    ) -> Result<BulkBanResult> {
        let mut body = json!({ "user_ids": user_ids });
        if let Some(secs) = delete_message_seconds {
            body["delete_message_seconds"] = json!(secs);
        }
        self.request_json(
            Method::POST,
            &format!("/guilds/{guild_id}/bulk-ban"),
            Some(&body),
            reason,
        )
        .await
    }

    pub async fn get_guild_prune_count(&self, guild_id: &str, days: u32) -> Result<PruneResult> {
        self.request_json::<Value, PruneResult>(
            Method::GET,
            &format!("/guilds/{guild_id}/prune?days={days}"),
            None,
            None,
        )
        .await
    }

    pub async fn begin_guild_prune(
        &self,
        guild_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<PruneResult> {
        self.request_json(
            Method::POST,
            &format!("/guilds/{guild_id}/prune"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn list_default_soundboard_sounds(&self) -> Result<Vec<SoundboardSound>> {
        self.request_json::<Value, Vec<SoundboardSound>>(
            Method::GET,
            "/soundboard-default-sounds",
            None,
            None,
        )
        .await
    }

    pub async fn list_guild_soundboard_sounds(&self, guild_id: &str) -> Result<SoundboardList> {
        self.request_json::<Value, SoundboardList>(
            Method::GET,
            &format!("/guilds/{guild_id}/soundboard-sounds"),
            None,
            None,
        )
        .await
    }

    pub async fn create_guild_soundboard_sound(
        &self,
        guild_id: &str,
        payload: &CreateSoundboardSound,
        reason: Option<&str>,
    ) -> Result<SoundboardSound> {
        self.request_json(
            Method::POST,
            &format!("/guilds/{guild_id}/soundboard-sounds"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn modify_guild_soundboard_sound(
        &self,
        guild_id: &str,
        sound_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<SoundboardSound> {
        self.request_json(
            Method::PATCH,
            &format!("/guilds/{guild_id}/soundboard-sounds/{sound_id}"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn delete_guild_soundboard_sound(
        &self,
        guild_id: &str,
        sound_id: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request_no_content::<Value>(
            Method::DELETE,
            &format!("/guilds/{guild_id}/soundboard-sounds/{sound_id}"),
            None,
            reason,
        )
        .await
    }

    pub async fn send_soundboard_sound(
        &self,
        channel_id: &str,
        sound_id: &str,
        source_guild_id: Option<&str>,
    ) -> Result<()> {
        let mut body = json!({ "sound_id": sound_id });
        if let Some(gid) = source_guild_id {
            body["source_guild_id"] = json!(gid);
        }
        self.request_no_content(
            Method::POST,
            &format!("/channels/{channel_id}/send-soundboard-sound"),
            Some(&body),
            None,
        )
        .await
    }

    pub async fn list_auto_moderation_rules(&self, guild_id: &str) -> Result<Vec<AutoModRule>> {
        self.request_json::<Value, Vec<AutoModRule>>(
            Method::GET,
            &format!("/guilds/{guild_id}/auto-moderation/rules"),
            None,
            None,
        )
        .await
    }

    pub async fn create_auto_moderation_rule(
        &self,
        guild_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<AutoModRule> {
        self.request_json(
            Method::POST,
            &format!("/guilds/{guild_id}/auto-moderation/rules"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn modify_auto_moderation_rule(
        &self,
        guild_id: &str,
        rule_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<AutoModRule> {
        self.request_json(
            Method::PATCH,
            &format!("/guilds/{guild_id}/auto-moderation/rules/{rule_id}"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn delete_auto_moderation_rule(
        &self,
        guild_id: &str,
        rule_id: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request_no_content::<Value>(
            Method::DELETE,
            &format!("/guilds/{guild_id}/auto-moderation/rules/{rule_id}"),
            None,
            reason,
        )
        .await
    }

    pub async fn get_guild_audit_log(&self, guild_id: &str) -> Result<AuditLog> {
        self.request_json::<Value, AuditLog>(
            Method::GET,
            &format!("/guilds/{guild_id}/audit-logs"),
            None,
            None,
        )
        .await
    }

    pub async fn create_stage_instance(
        &self,
        channel_id: &str,
        topic: &str,
        privacy_level: u8,
        reason: Option<&str>,
    ) -> Result<StageInstance> {
        self.request_json(
            Method::POST,
            "/stage-instances",
            Some(&json!({
                "channel_id": channel_id,
                "topic": topic,
                "privacy_level": privacy_level,
            })),
            reason,
        )
        .await
    }

    pub async fn get_stage_instance(&self, channel_id: &str) -> Result<StageInstance> {
        self.request_json::<Value, StageInstance>(
            Method::GET,
            &format!("/stage-instances/{channel_id}"),
            None,
            None,
        )
        .await
    }

    pub async fn modify_stage_instance(
        &self,
        channel_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<StageInstance> {
        self.request_json(
            Method::PATCH,
            &format!("/stage-instances/{channel_id}"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn delete_stage_instance(
        &self,
        channel_id: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request_no_content::<Value>(
            Method::DELETE,
            &format!("/stage-instances/{channel_id}"),
            None,
            reason,
        )
        .await
    }

    pub async fn create_webhook(
        &self,
        channel_id: &str,
        name: &str,
        avatar: Option<&str>,
        reason: Option<&str>,
    ) -> Result<Webhook> {
        let mut body = json!({ "name": name });
        if let Some(av) = avatar {
            body["avatar"] = json!(av);
        }
        self.request_json(
            Method::POST,
            &format!("/channels/{channel_id}/webhooks"),
            Some(&body),
            reason,
        )
        .await
    }

    pub async fn get_webhook(&self, webhook_id: &str) -> Result<Webhook> {
        self.request_json::<Value, Webhook>(
            Method::GET,
            &format!("/webhooks/{webhook_id}"),
            None,
            None,
        )
        .await
    }

    pub async fn modify_webhook(
        &self,
        webhook_id: &str,
        payload: &Value,
        reason: Option<&str>,
    ) -> Result<Webhook> {
        self.request_json(
            Method::PATCH,
            &format!("/webhooks/{webhook_id}"),
            Some(payload),
            reason,
        )
        .await
    }

    pub async fn delete_webhook(&self, webhook_id: &str, reason: Option<&str>) -> Result<()> {
        self.request_no_content::<Value>(
            Method::DELETE,
            &format!("/webhooks/{webhook_id}"),
            None,
            reason,
        )
        .await
    }

    pub async fn execute_webhook(
        &self,
        webhook_id: &str,
        webhook_token: &str,
        payload: &Value,
    ) -> Result<Message> {
        self.request_json(
            Method::POST,
            &format!("/webhooks/{webhook_id}/{webhook_token}"),
            Some(payload),
            None,
        )
        .await
    }

    pub async fn update_role_connection_metadata(
        &self,
        application_id: &str,
        records: &[RoleConnectionMetadata],
    ) -> Result<Vec<RoleConnectionMetadata>> {
        self.request_json(
            Method::PUT,
            &format!("/applications/{application_id}/role-connections/metadata"),
            Some(records),
            None,
        )
        .await
    }

    pub async fn create_test_entitlement(
        &self,
        application_id: &str,
        sku_id: &str,
        owner_id: &str,
        owner_type: u8,
    ) -> Result<Entitlement> {
        self.request_json(
            Method::POST,
            &format!("/applications/{application_id}/entitlements"),
            Some(&json!({
                "sku_id": sku_id,
                "owner_id": owner_id,
                "owner_type": owner_type,
            })),
            None,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread;

    use super::*;

    type MockResponse = (u16, Vec<(&'static str, &'static str)>, String);

    fn spawn_mock_http_server(
        responses: Vec<MockResponse>,
    ) -> (String, Arc<AtomicUsize>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("local addr").port();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        let handle = thread::spawn(move || {
            for (status, headers, body) in responses {
                let (mut stream, _) = listener.accept().expect("accept connection");
                hits_clone.fetch_add(1, Ordering::SeqCst);

                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);

                let reason = match status {
                    200 => "OK",
                    400 => "Bad Request",
                    401 => "Unauthorized",
                    403 => "Forbidden",
                    404 => "Not Found",
                    429 => "Too Many Requests",
                    500 => "Internal Server Error",
                    501 => "Not Implemented",
                    _ => "Status",
                };

                let mut raw = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                for (k, v) in headers {
                    raw.push_str(&format!("{k}: {v}\r\n"));
                }
                raw.push_str("\r\n");
                raw.push_str(&body);
                stream.write_all(raw.as_bytes()).expect("write response");
                let _ = stream.flush();
            }
        });

        (format!("http://127.0.0.1:{port}/api/v10"), hits, handle)
    }

    #[tokio::test]
    async fn api_error_normalization_for_4xx_and_5xx() {
        let cases: Vec<(u16, Option<i64>, &str)> = vec![
            (400, Some(50035), "Invalid Form Body"),
            (401, Some(0), "401: Unauthorized"),
            (403, Some(50013), "Missing Permissions"),
            (404, Some(10003), "Unknown Channel"),
            (500, None, "Internal Server Error"),
            (501, None, "Not Implemented"),
        ];

        let responses = cases
            .iter()
            .map(|(status, code, msg)| {
                let body = match code {
                    Some(c) => json!({ "code": c, "message": msg }).to_string(),
                    None => json!({ "message": msg }).to_string(),
                };
                (*status, vec![], body)
            })
            .collect();

        let (base_url, hits, handle) = spawn_mock_http_server(responses);
        let client = VeiledRestClient::from_config(
            VeiledConfig::new("100001.test-secret").with_api_base(&base_url),
        )
        .with_max_retries(0);

        for (expected_status, expected_code, expected_msg) in cases {
            let err = client
                .request_json::<Value, Value>(
                    Method::GET,
                    &format!("/err/{expected_status}"),
                    None,
                    None,
                )
                .await
                .expect_err("expected VeiledError::Api");

            match err {
                VeiledError::Api {
                    status,
                    code,
                    message,
                    body,
                } => {
                    assert_eq!(status, expected_status);
                    assert_eq!(code, expected_code);
                    assert_eq!(message, expected_msg);
                    assert!(body.contains(expected_msg));
                }
                other => panic!("expected VeiledError::Api, got {other:?}"),
            }
        }

        handle.join().expect("server thread");
        assert_eq!(hits.load(Ordering::SeqCst), 6);
    }

    #[tokio::test]
    async fn rate_limit_exhausted_after_max_retries() {
        let body = json!({
            "message": "You are being rate limited.",
            "retry_after": 0.01
        })
        .to_string();

        let responses = vec![
            (429, vec![("Retry-After", "0.01")], body.clone()),
            (429, vec![("Retry-After", "0.01")], body.clone()),
            (429, vec![("Retry-After", "0.01")], body),
        ];

        let (base_url, hits, handle) = spawn_mock_http_server(responses);
        let client = VeiledRestClient::from_config(
            VeiledConfig::new("100001.test-secret").with_api_base(&base_url),
        )
        .with_max_retries(2);

        let err = client
            .request_json::<Value, Value>(Method::GET, "/test/ratelimit", None, None)
            .await
            .expect_err("expected RateLimitExhausted");

        match err {
            VeiledError::RateLimitExhausted { attempts } => assert_eq!(attempts, 3),
            other => panic!("expected RateLimitExhausted, got {other:?}"),
        }

        handle.join().expect("server thread");
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn rate_limit_retries_and_succeeds() {
        let responses = vec![
            (
                429,
                vec![("Retry-After", "0.01")],
                json!({ "retry_after": 0.01 }).to_string(),
            ),
            (200, vec![], json!({ "ok": true }).to_string()),
        ];

        let (base_url, hits, handle) = spawn_mock_http_server(responses);
        let client = VeiledRestClient::from_config(
            VeiledConfig::new("100001.test-secret").with_api_base(&base_url),
        )
        .with_max_retries(2);

        let val: Value = client
            .request_json::<Value, Value>(Method::GET, "/test/ratelimit", None, None)
            .await
            .expect("expected success after retry");

        assert_eq!(val["ok"], json!(true));
        handle.join().expect("server thread");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }
}
