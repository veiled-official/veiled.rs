use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use ed25519_dalek::{Signer, SigningKey};
use reqwest::Method;
use serde_json::{json, Value};
use veiled_rs::{
    opcode, verify_interaction_signature, CreateSoundboardSound, RoleConnectionMetadata,
    VeiledCompatConfig, VeiledConfig, VeiledError, VeiledGatewayClient, VeiledRestClient,
};

const TEST_TOKEN: &str = "100001.test-secret";

struct ConformanceServerGuard {
    child: Child,
    port: u16,
}

impl ConformanceServerGuard {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        drop(listener);

        let server_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("veiled-sdk-conformance")
            .join("server")
            .join("conformance-server.mjs");

        assert!(
            server_path.exists(),
            "Conformance server not found at {}",
            server_path.display()
        );

        let bootstrap = r#"
import { pathToFileURL } from 'node:url';
const mod = await import(pathToFileURL(process.argv[1]).href);
const srv = mod.createConformanceServer({ port: Number(process.env.PORT || 0) });
await srv.start();
"#;

        let child = Command::new("node")
            .arg("--input-type=module")
            .arg("-e")
            .arg(bootstrap)
            .arg(&server_path)
            .env("PORT", port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn node conformance server");

        let guard = Self { child, port };
        let health_url = format!("http://127.0.0.1:{port}/health");
        let http = reqwest::Client::new();
        for _ in 0..50 {
            if let Ok(resp) = http.get(&health_url).send().await {
                if resp.status().is_success() {
                    return guard;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("Conformance server failed to become healthy on port {port}");
    }

    fn api_base(&self) -> String {
        format!("http://127.0.0.1:{}/api/v10", self.port)
    }

    fn gateway_url(&self) -> String {
        format!(
            "ws://127.0.0.1:{}/?v=10&encoding=json&compress=zlib-stream",
            self.port
        )
    }

    fn report_url(&self) -> String {
        format!("http://127.0.0.1:{}/__conformance/report", self.port)
    }
}

impl Drop for ConformanceServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn compat_config_exposes_twilight_serenity_and_gateway_urls() {
    let default_compat = VeiledCompatConfig::default();
    assert_eq!(
        default_compat.twilight_proxy_url(),
        "https://api.veiled.lol"
    );
    assert_eq!(
        default_compat.serenity_base_url(),
        "https://api.veiled.lol/api/v10"
    );
    assert_eq!(
        default_compat.gateway_url(),
        "wss://gateway.veiled.lol/?v=10&encoding=json&compress=zlib-stream"
    );

    let local = VeiledCompatConfig::new()
        .with_api_base("http://127.0.0.1:4910/api/v10")
        .with_gateway_url("ws://127.0.0.1:4910/?v=10&encoding=json&compress=zlib-stream");
    assert_eq!(local.twilight_proxy_url(), "http://127.0.0.1:4910");
    assert_eq!(local.serenity_base_url(), "http://127.0.0.1:4910/api/v10");
    assert_eq!(
        local.gateway_url(),
        "ws://127.0.0.1:4910/?v=10&encoding=json&compress=zlib-stream"
    );
}

#[test]
fn ed25519_interaction_signature_verification() {
    let signing_key = SigningKey::from_bytes(&[42u8; 32]);
    let pub_hex = hex::encode(signing_key.verifying_key().as_bytes());
    let timestamp = "1735689600";
    let body = br#"{"id":"1","type":1,"token":"abc"}"#;

    let mut payload = Vec::new();
    payload.extend_from_slice(timestamp.as_bytes());
    payload.extend_from_slice(body);
    let sig_hex = hex::encode(signing_key.sign(&payload).to_bytes());

    assert!(verify_interaction_signature(
        &pub_hex, &sig_hex, timestamp, body
    ));
    assert!(!verify_interaction_signature(
        &pub_hex,
        &sig_hex,
        timestamp,
        br#"{"id":"1","type":2,"token":"abc"}"#
    ));
}

#[tokio::test]
async fn live_loopback_conformance_rest_and_gateway_zlib_stream() {
    let server = ConformanceServerGuard::start().await;
    let config = VeiledConfig::new(TEST_TOKEN)
        .with_api_base(server.api_base())
        .with_gateway_url(server.gateway_url());
    let rest = VeiledRestClient::from_config(config.clone());

    let me = rest.get_current_user().await.expect("get_current_user");
    assert_eq!(me.id, "100001");
    assert_eq!(me.username, "veiled_test_bot");

    let updated = rest
        .modify_current_user(&json!({
            "username": "veiled_rs_bot",
            "avatar": "data:image/png;base64,iVBORw0KGgo="
        }))
        .await
        .expect("modify_current_user");
    assert_eq!(updated.avatar.as_deref(), Some("avatar_hash_1"));

    let rl: Value = rest
        .request_json::<Value, Value>(Method::GET, "/test/ratelimit", None, None)
        .await
        .expect("429 retry should succeed on second attempt");
    assert_eq!(rl["ok"], json!(true));

    let err = rest
        .get_guild("99999999999999999999999999")
        .await
        .expect_err("oversized snowflake must return 400");
    match err {
        VeiledError::Api { status, code, .. } => {
            assert_eq!(status, 400);
            assert_eq!(code, Some(50035));
        }
        other => panic!("expected VeiledError::Api 400, got {other:?}"),
    }

    let guild = rest.get_guild("200001").await.expect("get_guild");
    assert_eq!(guild.id, "200001");
    let channel = rest.get_channel("400001").await.expect("get_channel");
    assert_eq!(channel.id, "400001");

    let msg = rest
        .create_message("400001", &json!({ "content": "Hello from veiled-rs!" }))
        .await
        .expect("create_message");
    let edited = rest
        .edit_message("400001", &msg.id, &json!({ "content": "Edited!" }))
        .await
        .expect("edit_message");
    assert_eq!(edited.content, "Edited!");
    rest.delete_message("400001", &msg.id, Some("cleanup"))
        .await
        .expect("delete_message");

    let uploaded = rest
        .create_message_with_file(
            "400001",
            &json!({ "content": "File attached" }),
            "hello.txt",
            b"hello veiled".to_vec(),
            "text/plain",
        )
        .await
        .expect("multipart upload");
    assert!(!uploaded.id.is_empty());

    let poll_msg = rest
        .create_message(
            "400001",
            &json!({
                "content": "Vote now",
                "poll": {
                    "question": { "text": "Best language?" },
                    "answers": [{ "answer_id": 1, "poll_media": { "text": "Rust" } }]
                }
            }),
        )
        .await
        .expect("create_poll");
    let voters = rest
        .get_poll_answer_voters("400001", &poll_msg.id, 1)
        .await
        .expect("poll_voters");
    assert_eq!(voters.users.len(), 1);
    let expired = rest
        .expire_poll("400001", &poll_msg.id)
        .await
        .expect("expire_poll");
    assert!(expired.poll.is_some());

    let cmds = rest
        .bulk_overwrite_global_commands(
            "100001",
            &[json!({ "name": "ping", "description": "Ping command" })],
        )
        .await
        .expect("register_commands");
    assert_eq!(cmds.len(), 1);
    let perms = rest
        .edit_application_command_permissions(
            "100001",
            "200001",
            &cmds[0].id,
            &[json!({ "id": "300001", "type": 2, "permission": true })],
        )
        .await
        .expect("command_permissions_v2");
    assert_eq!(perms.permissions.len(), 1);

    let joined = rest
        .add_guild_member("200001", "300002", "oauth_tok", Some("Newbie"), None)
        .await
        .expect("guilds_join");
    assert_eq!(joined.nick.as_deref(), Some("Newbie"));

    let patched = rest
        .modify_guild_member(
            "200001",
            "300002",
            &json!({ "flags": 4, "communication_disabled_until": "2027-01-01T00:00:00Z" }),
            Some("timeout test"),
        )
        .await
        .expect("patch_member");
    assert_eq!(patched.flags, 4);

    let ban_res = rest
        .bulk_guild_ban("200001", &["300002".to_string()], Some(3600), Some("spam"))
        .await
        .expect("bulk_ban");
    assert_eq!(ban_res.banned_users, vec!["300002"]);

    let prune = rest
        .begin_guild_prune("200001", &json!({ "days": 7 }), Some("prune"))
        .await
        .expect("guild_prune");
    assert_eq!(prune.pruned, Some(2));

    let defaults = rest
        .list_default_soundboard_sounds()
        .await
        .expect("soundboard_defaults");
    assert!(!defaults.is_empty());

    let created_sound = rest
        .create_guild_soundboard_sound(
            "200001",
            &CreateSoundboardSound {
                name: "airhorn".to_string(),
                sound: "data:audio/ogg;base64,T2dnUw==".to_string(),
                volume: Some(0.75),
                emoji_id: None,
                emoji_name: None,
            },
            Some("add sound"),
        )
        .await
        .expect("soundboard_create");
    assert!((created_sound.volume - 0.75).abs() < f64::EPSILON);

    let guild_sounds = rest
        .list_guild_soundboard_sounds("200001")
        .await
        .expect("soundboard_list");
    assert_eq!(guild_sounds.items.len(), 1);

    rest.send_soundboard_sound("400001", &created_sound.sound_id, Some("200001"))
        .await
        .expect("soundboard_send");

    let rule = rest
        .create_auto_moderation_rule(
            "200001",
            &json!({
                "name": "No bad words",
                "event_type": 1,
                "trigger_type": 1,
                "enabled": true,
                "actions": [{ "type": 1 }]
            }),
            Some("automod setup"),
        )
        .await
        .expect("automod_create");
    assert_eq!(rule.id, "800001");
    let rules = rest
        .list_auto_moderation_rules("200001")
        .await
        .expect("automod_list");
    assert_eq!(rules.len(), 1);

    let audit = rest
        .get_guild_audit_log("200001")
        .await
        .expect("audit_logs");
    assert!(audit.audit_log_entries.is_empty());

    let stage = rest
        .create_stage_instance("400002", "Town Hall", 2, Some("open stage"))
        .await
        .expect("stage_create");
    assert_eq!(stage.topic, "Town Hall");

    let wh = rest
        .create_webhook("400001", "DeployHook", None, Some("webhook"))
        .await
        .expect("webhook_create");
    let wh_msg = rest
        .execute_webhook(
            &wh.id,
            wh.token.as_deref().expect("webhook token"),
            &json!({ "content": "Deployed!" }),
        )
        .await
        .expect("webhook_execute");
    assert_eq!(wh_msg.content, "Deployed!");

    let meta = rest
        .update_role_connection_metadata(
            "100001",
            &[RoleConnectionMetadata {
                kind: 2,
                key: "level".to_string(),
                name: "Level".to_string(),
                description: "Minimum level".to_string(),
            }],
        )
        .await
        .expect("role_connections_meta");
    assert_eq!(meta.len(), 1);

    let ent = rest
        .create_test_entitlement("100001", "999001", "300001", 2)
        .await
        .expect("entitlement_create");
    assert_eq!(ent.sku_id, "999001");

    let mut gw = VeiledGatewayClient::connect(&config.gateway_url, TEST_TOKEN, 513)
        .await
        .expect("connect gateway");

    let hello = gw.next_payload().await.expect("read HELLO").expect("HELLO");
    assert_eq!(hello.op, opcode::HELLO);
    assert_eq!(gw.heartbeat_interval_ms(), Some(45_000));

    gw.identify().await.expect("send IDENTIFY");
    let ready = gw.next_payload().await.expect("read READY").expect("READY");
    assert_eq!(ready.op, opcode::DISPATCH);
    assert_eq!(ready.t.as_deref(), Some("READY"));
    assert_eq!(gw.session_id(), Some("conformance-session-1"));

    gw.send_heartbeat().await.expect("send HEARTBEAT");
    let ack = gw
        .next_payload()
        .await
        .expect("read HEARTBEAT_ACK")
        .expect("HEARTBEAT_ACK");
    assert_eq!(ack.op, opcode::HEARTBEAT_ACK);

    gw.request_guild_members("200001", "", 10)
        .await
        .expect("request_guild_members");
    let chunk = gw
        .next_payload()
        .await
        .expect("read GUILD_MEMBERS_CHUNK")
        .expect("GUILD_MEMBERS_CHUNK");
    assert_eq!(chunk.t.as_deref(), Some("GUILD_MEMBERS_CHUNK"));

    gw.update_voice_state("200001", Some("400002"), false, false)
        .await
        .expect("update_voice_state");

    gw.resume("conformance-session-1", gw.last_sequence().unwrap_or(1))
        .await
        .expect("send RESUME");
    let resumed = gw
        .next_payload()
        .await
        .expect("read RESUMED")
        .expect("RESUMED");
    assert_eq!(resumed.t.as_deref(), Some("RESUMED"));

    gw.close().await.expect("close gateway");

    let report: Value = reqwest::get(server.report_url())
        .await
        .expect("fetch report")
        .json()
        .await
        .expect("parse report");
    let count = report["count"].as_u64().unwrap_or(0);
    assert!(
        count >= 28,
        "expected >= 28 conformance scenarios recorded, got {count}: {report}"
    );
}
