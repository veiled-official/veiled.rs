use flate2::{Decompress, FlushDecompress, Status};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::error::{Result, VeiledError};
use crate::models::GatewayPayload;

pub mod opcode {
    pub const DISPATCH: u8 = 0;
    pub const HEARTBEAT: u8 = 1;
    pub const IDENTIFY: u8 = 2;
    pub const PRESENCE_UPDATE: u8 = 3;
    pub const VOICE_STATE_UPDATE: u8 = 4;
    pub const RESUME: u8 = 6;
    pub const RECONNECT: u8 = 7;
    pub const REQUEST_GUILD_MEMBERS: u8 = 8;
    pub const INVALID_SESSION: u8 = 9;
    pub const HELLO: u8 = 10;
    pub const HEARTBEAT_ACK: u8 = 11;
}

const ZLIB_SUFFIX: [u8; 4] = [0x00, 0x00, 0xFF, 0xFF];

pub struct VeiledGatewayClient {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    token: String,
    intents: u64,
    decompressor: Decompress,
    zlib_buffer: Vec<u8>,
    last_sequence: Option<u64>,
    session_id: Option<String>,
    resume_gateway_url: Option<String>,
    heartbeat_interval_ms: Option<u64>,
}

impl VeiledGatewayClient {
    pub async fn connect(
        gateway_url: &str,
        token: impl Into<String>,
        intents: u64,
    ) -> Result<Self> {
        let (ws, _) = connect_async(gateway_url).await?;
        Ok(Self {
            ws,
            token: token.into(),
            intents,
            decompressor: Decompress::new(true),
            zlib_buffer: Vec::new(),
            last_sequence: None,
            session_id: None,
            resume_gateway_url: None,
            heartbeat_interval_ms: None,
        })
    }

    pub fn last_sequence(&self) -> Option<u64> {
        self.last_sequence
    }

    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    pub fn resume_gateway_url(&self) -> Option<&str> {
        self.resume_gateway_url.as_deref()
    }

    pub fn heartbeat_interval_ms(&self) -> Option<u64> {
        self.heartbeat_interval_ms
    }

    pub async fn next_payload(&mut self) -> Result<Option<GatewayPayload>> {
        while let Some(frame) = self.ws.next().await {
            let msg = frame?;
            match msg {
                WsMessage::Text(text) => {
                    let payload: GatewayPayload = serde_json::from_str(&text)?;
                    self.track_state(&payload);
                    return Ok(Some(payload));
                }
                WsMessage::Binary(bytes) => {
                    self.zlib_buffer.extend_from_slice(&bytes);
                    if self.zlib_buffer.len() >= 4
                        && self.zlib_buffer[self.zlib_buffer.len() - 4..] == ZLIB_SUFFIX
                    {
                        let inflated = self.inflate_buffer()?;
                        let payload: GatewayPayload = serde_json::from_slice(&inflated)?;
                        self.track_state(&payload);
                        return Ok(Some(payload));
                    }
                }
                WsMessage::Ping(data) => {
                    self.ws.send(WsMessage::Pong(data)).await?;
                }
                WsMessage::Pong(_) => {}
                WsMessage::Close(frame) => {
                    let _ = frame;
                    return Ok(None);
                }
                WsMessage::Frame(_) => {}
            }
        }
        Ok(None)
    }

    fn inflate_buffer(&mut self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut consumed = 0usize;
        let mut chunk = [0u8; 4096];

        loop {
            let before_in = self.decompressor.total_in();
            let before_out = self.decompressor.total_out();
            let status = self
                .decompressor
                .decompress(
                    &self.zlib_buffer[consumed..],
                    &mut chunk,
                    FlushDecompress::Sync,
                )
                .map_err(|e| VeiledError::Zlib(e.to_string()))?;

            let delta_in = (self.decompressor.total_in() - before_in) as usize;
            let delta_out = (self.decompressor.total_out() - before_out) as usize;
            consumed += delta_in;
            out.extend_from_slice(&chunk[..delta_out]);

            if matches!(status, Status::StreamEnd) {
                break;
            }
            if consumed >= self.zlib_buffer.len() && delta_out < chunk.len() {
                break;
            }
            if delta_in == 0 && delta_out == 0 {
                break;
            }
        }

        self.zlib_buffer.clear();
        Ok(out)
    }

    fn track_state(&mut self, payload: &GatewayPayload) {
        if let Some(s) = payload.s {
            self.last_sequence = Some(s);
        }
        if payload.op == opcode::HELLO {
            if let Some(interval) = payload
                .d
                .as_ref()
                .and_then(|d| d.get("heartbeat_interval"))
                .and_then(serde_json::Value::as_u64)
            {
                self.heartbeat_interval_ms = Some(interval);
            }
        }
        if payload.op == opcode::DISPATCH && payload.t.as_deref() == Some("READY") {
            if let Some(d) = payload.d.as_ref() {
                if let Some(sid) = d.get("session_id").and_then(serde_json::Value::as_str) {
                    self.session_id = Some(sid.to_string());
                }
                if let Some(url) = d
                    .get("resume_gateway_url")
                    .and_then(serde_json::Value::as_str)
                {
                    self.resume_gateway_url = Some(url.to_string());
                }
            }
        }
    }

    pub async fn send_payload(&mut self, payload: &GatewayPayload) -> Result<()> {
        let json = serde_json::to_string(payload)?;
        self.ws.send(WsMessage::Text(json)).await?;
        Ok(())
    }

    pub async fn identify(&mut self) -> Result<()> {
        let payload = GatewayPayload {
            op: opcode::IDENTIFY,
            d: Some(json!({
                "token": self.token,
                "intents": self.intents,
                "properties": {
                    "os": std::env::consts::OS,
                    "browser": "veiled-rs",
                    "device": "veiled-rs",
                }
            })),
            s: None,
            t: None,
        };
        self.send_payload(&payload).await
    }

    pub async fn send_heartbeat(&mut self) -> Result<()> {
        let payload = GatewayPayload {
            op: opcode::HEARTBEAT,
            d: Some(match self.last_sequence {
                Some(seq) => json!(seq),
                None => serde_json::Value::Null,
            }),
            s: None,
            t: None,
        };
        self.send_payload(&payload).await
    }

    pub async fn resume(&mut self, session_id: &str, seq: u64) -> Result<()> {
        let payload = GatewayPayload {
            op: opcode::RESUME,
            d: Some(json!({
                "token": self.token,
                "session_id": session_id,
                "seq": seq,
            })),
            s: None,
            t: None,
        };
        self.send_payload(&payload).await
    }

    pub async fn request_guild_members(
        &mut self,
        guild_id: &str,
        query: &str,
        limit: u32,
    ) -> Result<()> {
        let payload = GatewayPayload {
            op: opcode::REQUEST_GUILD_MEMBERS,
            d: Some(json!({
                "guild_id": guild_id,
                "query": query,
                "limit": limit,
            })),
            s: None,
            t: None,
        };
        self.send_payload(&payload).await
    }

    pub async fn update_voice_state(
        &mut self,
        guild_id: &str,
        channel_id: Option<&str>,
        self_mute: bool,
        self_deaf: bool,
    ) -> Result<()> {
        let payload = GatewayPayload {
            op: opcode::VOICE_STATE_UPDATE,
            d: Some(json!({
                "guild_id": guild_id,
                "channel_id": channel_id,
                "self_mute": self_mute,
                "self_deaf": self_deaf,
            })),
            s: None,
            t: None,
        };
        self.send_payload(&payload).await
    }

    pub async fn close(&mut self) -> Result<()> {
        self.ws.close(None).await?;
        Ok(())
    }
}
