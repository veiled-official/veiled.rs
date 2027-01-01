use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub discriminator: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    #[serde(default)]
    pub bot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Guild {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub roles: Vec<Value>,
    #[serde(default)]
    pub channels: Vec<Value>,
    #[serde(default)]
    pub emojis: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Channel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Message {
    pub id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub embeds: Vec<Value>,
    #[serde(default)]
    pub components: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<User>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PollAnswerVoters {
    #[serde(default)]
    pub users: Vec<User>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApplicationCommand {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub application_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuildApplicationCommandPermissions {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub application_id: String,
    #[serde(default)]
    pub guild_id: String,
    #[serde(default)]
    pub permissions: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuildMember {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nick: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub flags: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub communication_disabled_until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BulkBanResult {
    #[serde(default)]
    pub banned_users: Vec<String>,
    #[serde(default)]
    pub failed_users: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PruneResult {
    #[serde(default)]
    pub pruned: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundboardSound {
    pub sound_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub volume: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
    #[serde(default)]
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SoundboardList {
    #[serde(default)]
    pub items: Vec<SoundboardSound>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateSoundboardSound {
    pub name: String,
    pub sound: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AutoModRule {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub guild_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub event_type: u8,
    #[serde(default)]
    pub trigger_type: u8,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub actions: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_metadata: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuditLog {
    #[serde(default)]
    pub audit_log_entries: Vec<Value>,
    #[serde(default)]
    pub users: Vec<User>,
    #[serde(default)]
    pub webhooks: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StageInstance {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub guild_id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub privacy_level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Webhook {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoleConnectionMetadata {
    #[serde(rename = "type")]
    pub kind: u8,
    pub key: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Entitlement {
    pub id: String,
    #[serde(default)]
    pub application_id: String,
    #[serde(default)]
    pub sku_id: String,
    #[serde(rename = "type", default)]
    pub kind: u8,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub consumed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayPayload {
    pub op: u8,
    #[serde(default)]
    pub d: Option<Value>,
    #[serde(default)]
    pub s: Option<u64>,
    #[serde(default)]
    pub t: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn bitfield_u64_permissions_and_flags_preserve_high_bits() {
        const ADMINISTRATOR: u64 = 1u64 << 3;
        const MODERATE_MEMBERS: u64 = 1u64 << 40;
        const SEND_POLLS: u64 = 1u64 << 46;
        const BEYOND_JS_SAFE_INT: u64 = (1u64 << 53) + 1;
        const HIGH_BIT_62: u64 = 1u64 << 62;

        let perms: u64 =
            ADMINISTRATOR | MODERATE_MEMBERS | SEND_POLLS | BEYOND_JS_SAFE_INT | HIGH_BIT_62;
        let perms_str = perms.to_string();
        let parsed_perms: u64 = perms_str.parse().expect("parse 64-bit permission string");
        assert_eq!(parsed_perms, perms);
        assert_eq!(parsed_perms & MODERATE_MEMBERS, MODERATE_MEMBERS);
        assert_eq!(parsed_perms & SEND_POLLS, SEND_POLLS);
        assert_eq!(parsed_perms & HIGH_BIT_62, HIGH_BIT_62);
        assert_eq!(parsed_perms & 1, 1);

        let member_flags: u64 = (1u64 << 33) | (1u64 << 54) | 1;
        let member_json = json!({
            "nick": "bitfield-tester",
            "roles": ["300001"],
            "flags": member_flags
        });
        let member: GuildMember =
            serde_json::from_value(member_json).expect("deserialize GuildMember");
        assert_eq!(member.flags, member_flags);

        let intents: u64 = (1u64 << 0) | (1u64 << 9) | (1u64 << 15) | (1u64 << 40) | (1u64 << 60);
        let identify = GatewayPayload {
            op: 2,
            d: Some(json!({
                "token": "Bot 100001.secret",
                "intents": intents
            })),
            s: None,
            t: None,
        };
        let encoded = serde_json::to_string(&identify).expect("serialize identify");
        let decoded: GatewayPayload = serde_json::from_str(&encoded).expect("deserialize identify");
        assert_eq!(
            decoded
                .d
                .as_ref()
                .and_then(|d| d.get("intents"))
                .and_then(Value::as_u64),
            Some(intents)
        );
        assert_eq!(
            u64::MAX.to_string().parse::<u64>().expect("parse u64::MAX"),
            u64::MAX
        );
    }
}
