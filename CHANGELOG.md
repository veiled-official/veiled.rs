# Changelog

All notable changes to `veiled-rs` will be documented in this file.

## [0.1.0] - 2026-12-31

### Added
- Full async Rust 2021 Bot API v10 REST client (`VeiledRestClient`) using `reqwest`, `tokio`, and `serde_json`.
- Automatic HTTP `429 Too Many Requests` `Retry-After` backoff and `X-Audit-Log-Reason` header support.
- Full coverage of users (`@me` + data-URI avatar), guilds, channels, messages CRUD + multipart uploads, polls, commands & permissions v2, members (`guilds.join`, flags/timeout, bulk-ban, prune), soundboard CRUD + float volume + send, AutoMod CRUD, audit logs, stage instances, webhooks CRUD + execute, role-connections metadata, and test entitlements.
- Async Raw Gateway v10 client (`VeiledGatewayClient`) using `tokio-tungstenite` + persistent `flate2` `zlib-stream` decompression (`HELLO`, `IDENTIFY`, `HEARTBEAT`/`ACK`, `RESUME`, `REQUEST_GUILD_MEMBERS`, `VOICE_STATE_UPDATE`).
- Ed25519 interaction signature verification (`verify_interaction_signature`) via `ed25519-dalek` + `hex`.
- Zero-code-change `twilight` and `serenity` migration configuration (`VeiledCompatConfig`).
- Open-source reference bot example (`examples/reference_bot.rs`) and live loopback conformance test suite (`tests/conformance_test.rs`).
