//! Wire messages between bestow (desktop), the relay server and the phone apps.
//!
//! This module is the source of truth for the relay protocol. The server and the
//! apps implement the same shapes. Security requirements: `docs/security-model.md`.
//!
//! Status: message shapes only. Encryption (HPKE P-256 + ECDSA P-256) is next.
//! Every `*_b64` field is base64url without padding.

#[cfg(feature = "phone")]
use serde::{Deserialize, Serialize};

pub const RELAY_PROTOCOL_VERSION: u32 = 1;

/// Shown as a QR code by `bestow-remote pair` and scanned by the phone.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
pub struct PairingOffer {
    pub v: u32,
    pub relay_url: String,
    pub pairing_id: String,
    /// Desktop long-term public key (P-256, SEC1 uncompressed).
    pub desktop_pubkey_b64: String,
}

/// Sent by the phone after scanning the offer.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
pub struct PairingAccept {
    pub v: u32,
    pub pairing_id: String,
    pub phone_pubkey_b64: String,
    pub push: PushToken,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
#[cfg_attr(
    feature = "phone",
    serde(tag = "platform", content = "token", rename_all = "lowercase")
)]
pub enum PushToken {
    Apns(String),
    Fcm(String),
}

/// Desktop → relay → phone. The relay sees only `pairing_id`, `request_id` and ciphertext.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
pub struct SealedRequest {
    pub v: u32,
    pub pairing_id: String,
    pub request_id: String,
    /// Unix seconds; the relay drops it after this.
    pub expires_at: u64,
    /// HPKE ciphertext of [`RequestBody`] to the phone key.
    pub ciphertext_b64: String,
    /// Desktop signature over (pairing_id, request_id, expires_at, ciphertext).
    pub signature_b64: String,
}

/// Plaintext inside [`SealedRequest`]. Mirrors `bestow::provider::Request`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
pub struct RequestBody {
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
    /// One-time public key for the answer (forward secrecy).
    pub reply_pubkey_b64: String,
}

/// Phone → relay → desktop.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
pub struct SealedResponse {
    pub v: u32,
    pub request_id: String,
    /// HPKE ciphertext of [`ResponseBody`] to `reply_pubkey`.
    pub ciphertext_b64: String,
    /// Phone signature over (request_id, ciphertext).
    pub signature_b64: String,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "phone", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "phone", serde(tag = "result", rename_all = "lowercase"))]
pub enum ResponseBody {
    Value { value: String },
    Denied,
}

#[cfg(all(test, feature = "phone"))]
mod tests {
    use super::*;

    #[test]
    fn push_token_json() {
        let t = PushToken::Fcm("abc".into());
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            r#"{"platform":"fcm","token":"abc"}"#
        );
    }

    #[test]
    fn response_body_json() {
        assert_eq!(
            serde_json::to_string(&ResponseBody::Denied).unwrap(),
            r#"{"result":"denied"}"#
        );
        let v: ResponseBody = serde_json::from_str(r#"{"result":"value","value":"x"}"#).unwrap();
        assert_eq!(v, ResponseBody::Value { value: "x".into() });
    }
}
