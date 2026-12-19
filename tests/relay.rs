#![cfg(feature = "phone")]
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use bestow::protocol::*;
use hpke::Deserializable;
use p256::ecdsa::SigningKey;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("vectors/relay-v1.json");

fn signing(n: u8) -> SigningKey {
    SigningKey::from_slice(&[n; 32]).unwrap()
}

fn public(n: u8) -> String {
    B64.encode(
        signing(n)
            .verifying_key()
            .to_encoded_point(false)
            .as_bytes(),
    )
}

// All keys in this corpus are public test material. HPKE encapsulation uses
// fresh randomness, so explicitly regenerating it rotates the ciphertexts.
#[test]
#[ignore = "regenerate public interop corpus"]
fn generate_vectors() {
    let pairing = B64.encode([10; 16]);
    let request = B64.encode([11; 16]);
    let now = 1800000000;
    let expiry = now + 180;
    let qr = PairingOffer {
        v: 2,
        relay_url: "https://relay.example/relay".into(),
        pairing_id: pairing.clone(),
        desktop_pubkey_b64: public(1),
        host: None,
        confirmation_secret_b64: B64.encode([5; 32]),
    };
    let body = RequestBody {
        cli_version: None,
        input_type: None,
        kind: "pipe".into(),
        id: Some("demo".into()),
        question: None,
        command: "bestow demo | consumer".into(),
        caller: None,
        hidden: true,
        lang: "ko".into(),
        message: "입력".into(),
        warning: String::new(),
        host: "example".into(),
        reply_pubkey_b64: public(4),
    };
    let plain_request = serde_json::to_string(&body).unwrap();
    let plain_value = serde_json::to_string(&ResponseBody {
        value: "test-例-예".into(),
    })
    .unwrap();
    let req_info = hpke_info(Direction::Request, &pairing, &request, expiry).unwrap();
    let val_info = hpke_info(Direction::Value, &pairing, &request, expiry).unwrap();
    let req = seal(&public(3), &req_info, plain_request.as_bytes()).unwrap();
    let val = seal(&public(4), &val_info, plain_value.as_bytes()).unwrap();
    let messages = [
        (
            1,
            Message::Offer {
                desktop_pubkey_b64: public(1),
            },
        ),
        (
            2,
            Message::Accept {
                desktop_pubkey_b64: public(1),
                phone_pubkey_b64: public(2),
                phone_hpke_b64: public(3),
                push_b64: B64.encode("example"),
            },
        ),
        (1, Message::Status {}),
        (
            1,
            Message::Request {
                request_id: request.clone(),
                expires_at: expiry,
                ciphertext_b64: req,
            },
        ),
        (2, Message::List {}),
        (
            2,
            Message::Fetch {
                request_id: request.clone(),
            },
        ),
        (
            2,
            Message::Respond {
                request_id: request.clone(),
                expires_at: expiry,
                answer: Answer::Value {
                    ciphertext_b64: val,
                },
            },
        ),
        (
            2,
            Message::Respond {
                request_id: request.clone(),
                expires_at: expiry,
                answer: Answer::Denied {},
            },
        ),
        (
            1,
            Message::Poll {
                request_id: request,
                wait: 55,
            },
        ),
        (2, Message::Revoke { role: Role::Phone }),
        (
            1,
            Message::Revoke {
                role: Role::Desktop,
            },
        ),
        (
            1,
            confirmation(&qr, &public(2), &public(3), Role::Desktop).unwrap(),
        ),
        (
            2,
            confirmation(&qr, &public(2), &public(3), Role::Phone).unwrap(),
        ),
    ];
    let mut cases = vec![];
    for (i, (n, message)) in messages.into_iter().enumerate() {
        let mut signed = Signed {
            v: 1,
            pairing_id: pairing.clone(),
            timestamp: now,
            nonce_b64: B64.encode([20 + i as u8; 16]),
            message,
            signature_b64: String::new(),
        };
        signed.sign(&signing(n)).unwrap();
        cases.push(json!({"public_key_b64":public(n),"signed":signed,
            "signing_ascii":String::from_utf8(signed.signing_bytes().unwrap()).unwrap()}));
    }
    let corpus = json!({
        "test_only":"P-256 private scalars are 32 repeated bytes: 01 desktop, 02 phone, 03 phone HPKE, 04 reply. Never use in production.",
        "qr":qr, "code":confirmation_code(&qr,&public(2),&public(3)).unwrap(),
        "request_info":String::from_utf8(req_info).unwrap(), "value_info":String::from_utf8(val_info).unwrap(),
        "request_json":plain_request, "value_json":plain_value, "cases":cases
    });
    std::fs::write(
        "tests/vectors/relay-v1.json",
        format!("{}\n", serde_json::to_string_pretty(&corpus).unwrap()),
    )
    .unwrap();
}

#[test]
fn signatures_and_pairing() {
    let data: Value = serde_json::from_str(FIXTURE).unwrap();
    let qr: PairingOffer = serde_json::from_value(data["qr"].clone()).unwrap();
    assert_eq!(
        confirmation_code(&qr, &public(2), &public(3)).unwrap(),
        data["code"]
    );
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    for c in cases {
        let mut s: Signed = serde_json::from_value(c["signed"].clone()).unwrap();
        let pk = c["public_key_b64"].as_str().unwrap();
        assert_eq!(
            s.signing_bytes().unwrap(),
            c["signing_ascii"].as_str().unwrap().as_bytes()
        );
        s.verify(pk).unwrap();
        assert!(s.verify(&public(4)).is_err());
        s.timestamp += 1;
        assert!(s.verify(pk).is_err());
        s.timestamp -= 1;
        s.nonce_b64 = B64.encode([0; 16]);
        assert!(s.verify(pk).is_err());
        s.nonce_b64.push('=');
        assert!(s.signing_bytes().is_err());
    }
}

#[test]
fn hpke_interop() {
    let data: Value = serde_json::from_str(FIXTURE).unwrap();
    for (n, idx, name, dir) in [
        (3, 3, "request", Direction::Request),
        (4, 6, "value", Direction::Value),
    ] {
        let wire = &data["cases"][idx]["signed"];
        let msg = &wire["message"];
        let ct = if n == 3 {
            &msg["ciphertext_b64"]
        } else {
            &msg["answer"]["ciphertext_b64"]
        };
        let info = hpke_info(
            dir,
            wire["pairing_id"].as_str().unwrap(),
            msg["request_id"].as_str().unwrap(),
            msg["expires_at"].as_u64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            info,
            data[format!("{name}_info")].as_str().unwrap().as_bytes()
        );
        let key = ReplyKey::from_bytes(&[n; 32]).unwrap();
        let ct = ct.as_str().unwrap();
        let plain = open(&key, &info, ct).unwrap();
        assert_eq!(
            plain,
            data[format!("{name}_json")].as_str().unwrap().as_bytes()
        );
        assert!(open(&key, b"wrong direction", ct).is_err());
        let mut bad = B64.decode(ct).unwrap();
        *bad.last_mut().unwrap() ^= 1;
        assert!(open(&key, &info, &B64.encode(bad)).is_err());
        let (fresh, pk) = reply_keypair();
        assert!(open(&fresh, &info, ct).is_err());
        assert_eq!(
            open(&fresh, &info, &seal(&pk, &info, &plain).unwrap()).unwrap(),
            plain
        );
    }
}

#[test]
fn denial_has_no_payload() {
    for invalid in [
        r#"{"kind":"denied","ciphertext_b64":null}"#,
        r#"{"kind":"denied","ciphertext_b64":"AA"}"#,
        r#"{"kind":"denied","value":"x"}"#,
        r#"{"kind":"value"}"#,
        r#"{"kind":"other"}"#,
        r#"{"kind":"value","kind":"denied"}"#,
    ] {
        assert!(serde_json::from_str::<Answer>(invalid).is_err());
    }
    let data: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut s = data["cases"][6]["signed"].clone();
    s["message"]["answer"] = json!({"kind":"denied"});
    assert!(
        serde_json::from_value::<Signed>(s.clone())
            .unwrap()
            .verify(&public(2))
            .is_err()
    );
    s["message"]["value"] = json!("x");
    assert!(serde_json::from_value::<Signed>(s).is_err());
}

#[test]
fn purchase_proof_binds_store_and_rejects_empty_or_non_ascii() {
    let mut e = Signed {
        v: 1,
        pairing_id: B64.encode([10; 16]),
        timestamp: 1800000000,
        nonce_b64: B64.encode([12; 16]),
        message: Message::Subscription {
            store: Store::Apple,
            purchase_b64: B64.encode("123"),
        },
        signature_b64: String::new(),
    };
    e.sign(&signing(2)).unwrap();
    assert_eq!(
        String::from_utf8(e.signing_bytes().unwrap()).unwrap(),
        format!(
            "bestow/v1\nsubscription\n{}\n1800000000\n{}\napple\nMTIz",
            e.pairing_id, e.nonce_b64
        )
    );
    e.verify(&public(2)).unwrap();
    e.message = Message::Subscription {
        store: Store::Google,
        purchase_b64: B64.encode("123"),
    };
    assert!(e.verify(&public(2)).is_err());
    for bad in ["", "a b", "abc\n", "\0", "비밀"] {
        e.message = Message::Subscription {
            store: Store::Google,
            purchase_b64: B64.encode(bad),
        };
        assert!(e.signing_bytes().is_err());
    }
}
