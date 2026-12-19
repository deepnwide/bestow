//! Relay v1. Wire examples and exact byte sequences in tests/vectors/relay-v1.json.
//! All binary strings (including IDs) use canonical unpadded base64url.
//! See docs/relay-v1.md for HTTP mapping and acceptance rules.

#[cfg(feature = "phone")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "phone")]
mod crypto;
#[cfg(feature = "phone")]
pub use crypto::*;

pub const RELAY_PROTOCOL_VERSION: u32 = 1;
pub const MAX_TTL: u64 = 180;
pub const MAX_SKEW: u64 = 60;
pub const MAX_WAIT: u8 = 55;
pub const MAX_BODY: usize = 65536;

/// QR only. Never send the confirmation secret to the relay.
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
pub struct PairingOffer {
    pub v: u32,
    pub relay_url: String,
    pub pairing_id: String,
    pub desktop_pubkey_b64: String,
    pub confirmation_secret_b64: String,
    /// Optional QR display hint. Never used as proof of identity.
    #[cfg_attr(
        feature = "phone",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub host: Option<String>,
}

/// POST body, or base64url of its JSON in X-Bestow for GET/DELETE.
#[derive(Clone, PartialEq)]
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Signed {
    pub v: u32,
    pub pairing_id: String,
    pub timestamp: u64,
    pub nonce_b64: String,
    pub message: Message,
    pub signature_b64: String,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Message {
    Offer {
        desktop_pubkey_b64: String,
    },
    Accept {
        desktop_pubkey_b64: String,
        phone_pubkey_b64: String,
        phone_hpke_b64: String,
        /// Base64url of UTF-8 FCM token, empty if notifications are off.
        push_b64: String,
    },
    Status {},
    Confirm {
        role: Role,
        desktop_pubkey_b64: String,
        phone_pubkey_b64: String,
        phone_hpke_b64: String,
        proof_b64: String,
    },
    Revoke {
        role: Role,
    },
    Request {
        request_id: String,
        expires_at: u64,
        ciphertext_b64: String,
    },
    List {},
    NoFill {
        request_id: String,
        reward_token: String,
    },
    Push {
        push_b64: String,
    },
    Subscription {
        store: Store,
        purchase_b64: String,
    },
    Fetch {
        request_id: String,
    },
    Respond {
        request_id: String,
        expires_at: u64,
        answer: Answer,
    },
    Poll {
        request_id: String,
        wait: u8,
    },
}

#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Role {
    Desktop,
    Phone,
}

#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Store {
    Apple,
    Google,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Answer {
    Value { ciphertext_b64: String },
    // Empty struct variant so Serde rejects extra fields (including null).
    Denied {},
}

/// UTF-8 JSON encrypted to the phone. The reply key is fresh per request.
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
pub struct RequestBody {
    #[cfg_attr(
        feature = "phone",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub cli_version: Option<String>,
    #[cfg_attr(
        feature = "phone",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub input_type: Option<String>,
    pub kind: String,
    pub id: Option<String>,
    pub question: Option<String>,
    pub command: String,
    pub caller: Option<String>,
    pub hidden: bool,
    pub lang: String,
    pub message: String,
    pub warning: String,
    pub host: String,
    pub reply_pubkey_b64: String,
}

/// UTF-8 JSON encrypted to the reply key only for Answer::Value.
#[cfg_attr(
    feature = "phone",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
pub struct ResponseBody {
    pub value: String,
}
