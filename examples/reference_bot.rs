use serde_json::json;
use veiled_rs::{
    opcode, verify_interaction_signature, VeiledCompatConfig, VeiledConfig, VeiledGatewayClient,
    VeiledRestClient,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let token = std::env::var("VEILED_TOKEN")
        .unwrap_or_else(|_| "100001.replace-with-your-bot-token".to_string());

    let compat = VeiledCompatConfig::default();
    println!("Twilight proxy URL: {}", compat.twilight_proxy_url());
    println!("Serenity base URL:  {}", compat.serenity_base_url());
    println!("Gateway v10 URL:    {}", compat.gateway_url());

    let _valid = verify_interaction_signature(
        "0000000000000000000000000000000000000000000000000000000000000000",
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        "1735689600",
        br#"{"type":1}"#,
    );

    let config = VeiledConfig::new(&token);
    let rest = VeiledRestClient::from_config(config.clone());

    let me = rest.get_current_user().await?;
    println!("Logged in as {} (id={})", me.username, me.id);

    let _cmd = rest
        .create_global_command(
            &me.id,
            &json!({
                "name": "ping",
                "description": "Replies with Pong from veiled-rs!"
            }),
        )
        .await?;

    let intents = (1 << 0) | (1 << 9) | (1 << 15);
    let mut gateway = VeiledGatewayClient::connect(&config.gateway_url, &token, intents).await?;

    while let Some(payload) = gateway.next_payload().await? {
        match payload.op {
            opcode::HELLO => {
                println!(
                    "Gateway HELLO (heartbeat_interval={}ms)",
                    gateway.heartbeat_interval_ms().unwrap_or(45_000)
                );
                gateway.identify().await?;
            }
            opcode::DISPATCH => {
                if payload.t.as_deref() == Some("READY") {
                    println!("Gateway READY (session={:?})", gateway.session_id());
                    gateway.send_heartbeat().await?;
                } else if payload.t.as_deref() == Some("MESSAGE_CREATE") {
                    if let Some(d) = payload.d {
                        let content = d.get("content").and_then(|v| v.as_str()).unwrap_or("");
                        let channel_id = d.get("channel_id").and_then(|v| v.as_str()).unwrap_or("");
                        if content == "!ping" && !channel_id.is_empty() {
                            let _ = rest
                                .create_message(channel_id, &json!({ "content": "Pong!" }))
                                .await;
                        }
                    }
                }
            }
            opcode::HEARTBEAT_ACK => {
                println!("Gateway HEARTBEAT_ACK received");
            }
            _ => {}
        }
    }

    Ok(())
}
