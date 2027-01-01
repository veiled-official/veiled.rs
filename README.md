# veiled-rs

Official async Rust 2021 Bot API v10 client, Raw Gateway v10 client (`zlib-stream`), Ed25519 interaction verifier, and zero-code-change `twilight` / `serenity` migration adapter for **[Veiled](https://veiled.lol)**.

## Features

- **Full REST v10 (`VeiledRestClient`)** — `reqwest` + `tokio` + `serde_json` covering users (`@me` + data-URI avatars), guilds, channels, messages CRUD + multipart uploads, polls, application commands & permissions v2, members (`guilds.join`, flags/timeouts, bulk-ban, prune), soundboard CRUD + float volume + send, AutoMod CRUD, audit logs, stage instances, webhooks CRUD + execute, role-connections metadata, and test entitlements.
- **Automatic `429` Backoff & Audit Reasons** — honors `Retry-After` headers / JSON `retry_after` fields automatically and encodes `X-Audit-Log-Reason` headers.
- **Raw Gateway v10 (`VeiledGatewayClient`)** — `tokio-tungstenite` + persistent `flate2` `zlib-stream` decompression (`?v=10&encoding=json&compress=zlib-stream`) with `HELLO`, `IDENTIFY`, `HEARTBEAT`/`ACK`, `RESUME`, `REQUEST_GUILD_MEMBERS`, and `VOICE_STATE_UPDATE`.
- **Ed25519 Interaction Verification** — `verify_interaction_signature` powered by `ed25519-dalek` + `hex`.
- **Zero-Code-Change Migration (`VeiledCompatConfig`)** — drop-in endpoint & proxy configuration for `twilight` (`twilight_proxy_url()`) and `serenity` (`serenity_base_url()`, `gateway_url()`).

## Installation

```toml
[dependencies]
veiled-rs = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
serde_json = "1"
```

## Quickstart

```rust
use serde_json::json;
use veiled_rs::{opcode, VeiledConfig, VeiledGatewayClient, VeiledRestClient};

#[tokio::main]
async fn main() -> veiled_rs::Result<()> {
    let token = std::env::var("VEILED_TOKEN").expect("VEILED_TOKEN not set");
    let config = VeiledConfig::new(&token);
    let rest = VeiledRestClient::from_config(config.clone());

    let me = rest.get_current_user().await?;
    println!("Authenticated as {} ({})", me.username, me.id);

    let mut gw = VeiledGatewayClient::connect(&config.gateway_url, &token, 513).await?;
    while let Some(payload) = gw.next_payload().await? {
        if payload.op == opcode::HELLO {
            gw.identify().await?;
        } else if payload.t.as_deref() == Some("READY") {
            println!("Connected! Session: {:?}", gw.session_id());
            break;
        }
    }
    Ok(())
}
```

## Migrating `twilight` or `serenity` Bots

```rust
use veiled_rs::VeiledCompatConfig;

let compat = VeiledCompatConfig::default();

// twilight-http expects host:port without scheme plus use_http:
let twilight_host = compat.twilight_proxy_host();
let twilight_use_http = compat.twilight_use_http();
let twilight_gw = compat.twilight_gateway_proxy_url();

// serenity HttpBuilder::proxy expects scheme+host without /api/v10 and ratelimiter_disabled(true):
let serenity_proxy = compat.serenity_proxy_url();
```

For `serenity` 0.12, construct `HttpBuilder::new(token).proxy(compat.serenity_proxy_url()).ratelimiter_disabled(true).build()` and pass it to `ClientBuilder::new_with_http(http, intents)`.

## Reference Bot

See [examples/reference_bot.rs](examples/reference_bot.rs):

```bash
VEILED_BOT_TOKEN="123456789.secret" cargo run --example reference_bot
```

Optional overrides: `VEILED_API_BASE` and `VEILED_GATEWAY_URL` (`VEILED_TOKEN` is also accepted as a fallback).

## Development & Verification

Run standalone library unit tests (no external conformance server required):

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib
cargo check --examples
```

When `../veiled-sdk-conformance` is cloned alongside this repository, run the full integration and conformance suite:

```bash
cargo test
```

## License

MIT — see [LICENSE](LICENSE).
