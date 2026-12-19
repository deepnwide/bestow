use super::*;
use p256::ecdsa::SigningKey;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn key(n: u8) -> SigningKey {
    SigningKey::from_slice(&[n; 32]).unwrap()
}
fn public(key: &SigningKey) -> String {
    B64.encode(key.verifying_key().to_encoded_point(false).as_bytes())
}

fn fixture() -> (Pending, Message, ReplyKey) {
    command_fixture("synthetic-command", None)
}

fn command_fixture(command: &str, id: Option<&str>) -> (Pending, Message, ReplyKey) {
    let (secret, phone_hpke_b64) = reply_keypair();
    let pair = Pair {
        mutual: true,
        id: random_b64::<16>().unwrap(),
        peer: Peer {
            phone_pubkey_b64: public(&key(2)),
            phone_hpke_b64,
        },
    };
    let req = Request {
        kind: if id.is_some() {
            Kind::Pipe
        } else {
            Kind::Askpass
        },
        id: id.map(str::to_owned),
        question: id.is_none().then(|| "password".into()),
        command: command.into(),
        caller: id.is_none().then(|| "ssh".into()),
        hidden: true,
        lang: Lang::En,
        message: "ask".into(),
        warning: String::new(),
        warnings: vec![],
        host: "local".into(),
    };
    let (pending, message) = Pending::new(&req, pair).unwrap();
    (pending, message, secret)
}

fn decrypt(p: &Pending, msg: &Message, secret: &ReplyKey) -> RequestBody {
    let Message::Request { ciphertext_b64, .. } = msg else {
        panic!()
    };
    let info = hpke_info(Direction::Request, &p.pair.id, &p.request_id, p.expires).unwrap();
    let plain = open(secret, &info, ciphertext_b64).unwrap();
    serde_json::from_slice(&plain).unwrap()
}

fn response(p: &Pending, answer: Answer) -> Signed {
    envelope(
        &p.pair.id,
        Message::Respond {
            request_id: p.request_id.clone(),
            expires_at: p.expires,
            answer,
        },
    )
    .unwrap()
}

#[test]
fn reply_bound_to_one_request_and_key() {
    for value in ["synthetic-value", "", "two\nlines", "a\rb", "a\0b"] {
        let (p, msg, secret) = fixture();
        let req = decrypt(&p, &msg, &secret);
        assert_eq!(req.command, "synthetic-command");
        let info = hpke_info(Direction::Value, &p.pair.id, &p.request_id, p.expires).unwrap();
        let plain = serde_json::to_vec(&ResponseBody {
            value: value.into(),
        })
        .unwrap();
        let ciphertext_b64 = seal(&req.reply_pubkey_b64, &info, &plain).unwrap();
        let mut e = response(&p, Answer::Value { ciphertext_b64 });
        e.sign(&key(2)).unwrap();
        let result = p.finish(&serde_json::to_vec(&e).unwrap(), Lang::En);
        if value == "synthetic-value" {
            assert_eq!(result, Some(Ok(value.into())));
        } else {
            assert!(result.is_none());
        }
    }
}

#[test]
fn reject_unpinned_expired_mismatched_or_modified_answers() {
    for case in 0..7 {
        let (mut p, _, _) = fixture();
        let mut e = response(&p, Answer::Denied {});
        match case {
            1 => e.pairing_id = random_b64::<16>().unwrap(),
            2 => p.request_id = random_b64::<16>().unwrap(),
            3 => p.expires += 1,
            4 => {
                p.expires = now().unwrap();
                e = response(&p, Answer::Denied {});
                e.timestamp -= 1;
            }
            _ => {}
        }
        e.sign(&key(if case == 5 { 1 } else { 2 })).unwrap();
        if case == 6 {
            e.nonce_b64 = random_b64::<16>().unwrap();
        }
        let result = p.finish(&serde_json::to_vec(&e).unwrap(), Lang::En);
        if case == 0 {
            assert!(matches!(result, Some(Err(_))));
        } else {
            assert!(result.is_none());
        }
    }
}

#[test]
fn paired_deadline_bounds_both_sides() {
    let before = now().unwrap();
    let (p, msg, _) = fixture();
    let Message::Request { expires_at, .. } = msg else {
        panic!()
    };
    assert_eq!(expires_at, p.expires);
    assert!((before + 180..=now().unwrap() + 180).contains(&expires_at));
    assert_eq!(crate::DIALOG_TIMEOUT_SECS, 120);
    let mut cmd = Command::new("/bin/sleep");
    cmd.arg("5");
    let result = popup::race(
        &mut cmd,
        Instant::now() + Duration::from_millis(60),
        Lang::En,
        || None,
        |_| panic!(),
    );
    assert_eq!(result.unwrap_err(), "Approval request expired");
}

#[test]
fn race_accepts_one_result_and_preserves_popup_on_relay_failure() {
    for answer in [Ok("phone".to_string()), Err("denied".to_string())] {
        let mut cmd = Command::new("/bin/sleep");
        cmd.arg("5");
        let result = popup::race(
            &mut cmd,
            Instant::now() + Duration::from_secs(5),
            Lang::En,
            || Some(vec![1]),
            |_| Some(answer.clone()),
        );
        assert_eq!(result, answer);
    }
    let mut cmd = Command::new("/usr/bin/printf");
    cmd.arg("popup");
    assert_eq!(
        popup::race(
            &mut cmd,
            Instant::now() + Duration::from_secs(5),
            Lang::En,
            || None,
            |_| panic!()
        ),
        Ok("popup".into())
    );
}

// An isolated local Worker can be supplied over stdio. No real keychain,
// relay URL, notification token or user data is involved.
#[test]
#[ignore = "requires local Miniflare adapter"]
fn local_relay() {
    let mut node = Command::new("node")
        .arg(std::env::var("BESTOW_TEST_ADAPTER").unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = node.stdin.take().unwrap();
    let mut from = BufReader::new(node.stdout.take().unwrap());
    let mut http = |path: &str, method: &str, payload: &[u8], _: u32| {
        writeln!(
            to,
            "{}",
            serde_json::json!([path, method, B64.encode(payload)])
        )
        .unwrap();
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let (status, body): (i32, String) = serde_json::from_str(&line).unwrap();
        Some((status, B64.decode(body).unwrap()))
    };
    let (p, request, hpke) = fixture();
    let id = &p.pair.id;
    type Http<'a> = dyn FnMut(&str, &str, &[u8], u32) -> Reply + 'a;
    let desktop = |m, http: &mut Http<'_>| {
        let mut e = envelope(id, m).unwrap();
        e.sign(&key(1)).unwrap();
        dispatch(&e, http).unwrap()
    };
    let desktop_pubkey_b64 = public(&key(1));
    assert_eq!(
        desktop(
            Message::Offer {
                desktop_pubkey_b64: desktop_pubkey_b64.clone()
            },
            &mut http
        )
        .0,
        201
    );
    assert_eq!(desktop(Message::Status {}, &mut http).0, 204);
    let peer = &p.pair.peer;
    let mut accept = envelope(
        id,
        Message::Accept {
            desktop_pubkey_b64: desktop_pubkey_b64.clone(),
            phone_pubkey_b64: peer.phone_pubkey_b64.clone(),
            phone_hpke_b64: peer.phone_hpke_b64.clone(),
            push_b64: String::new(),
        },
    )
    .unwrap();
    accept.sign(&key(2)).unwrap();
    assert_eq!(
        http(
            &format!("/pairings/{id}/accept"),
            "POST",
            &serde_json::to_vec(&accept).unwrap(),
            0
        )
        .unwrap()
        .0,
        200
    );
    let (200, body) = desktop(Message::Status {}, &mut http) else {
        panic!()
    };
    let peer = serde_json::from_slice::<Peer>(&body).unwrap();
    let qr = PairingOffer {
        v: 2,
        pairing_id: id.clone(),
        desktop_pubkey_b64: desktop_pubkey_b64.clone(),
        relay_url: "https://worker.example/relay".into(),
        host: None,
        confirmation_secret_b64: random_b64::<32>().unwrap(),
    };
    assert_eq!(pair_code(&qr, &peer), pair_code(&qr, &p.pair.peer));
    assert_eq!(desktop(request.clone(), &mut http).0, 403);
    let mut proof = envelope(
        id,
        confirmation(
            &qr,
            &peer.phone_pubkey_b64,
            &peer.phone_hpke_b64,
            Role::Phone,
        )
        .unwrap(),
    )
    .unwrap();
    proof.sign(&key(2)).unwrap();
    assert_eq!(
        http(
            &format!("/pairings/{id}/confirm"),
            "POST",
            &serde_json::to_vec(&proof).unwrap(),
            0
        )
        .unwrap()
        .0,
        202
    );
    assert_eq!(desktop(request.clone(), &mut http).0, 403);
    confirm_peer(
        &qr,
        &peer,
        Instant::now() + Duration::from_secs(10),
        |_, m| Some(desktop(m, &mut http)),
    )
    .unwrap();
    let raw = paired_relay(
        &p.pair,
        request,
        || Ok(Some(p.pair.clone())),
        |_, m| {
            if matches!(m, Message::Poll { .. }) {
                let rid = &p.request_id;
                let mut fetch = envelope(
                    id,
                    Message::Fetch {
                        request_id: rid.clone(),
                    },
                )
                .unwrap();
                fetch.sign(&key(2)).unwrap();
                let (200, body) = http(
                    &format!("/requests/{rid}"),
                    "GET",
                    B64.encode(serde_json::to_vec(&fetch).unwrap()).as_bytes(),
                    0,
                )?
                else {
                    panic!()
                };
                let fetched: Signed = serde_json::from_slice(&body).unwrap();
                fetched.verify(&desktop_pubkey_b64).unwrap();
                decrypt(&p, &fetched.message, &hpke);
                let mut denied = response(&p, Answer::Denied {});
                denied.sign(&key(2)).unwrap();
                assert_eq!(
                    http(
                        &format!("/requests/{rid}/response"),
                        "POST",
                        &serde_json::to_vec(&denied).unwrap(),
                        0
                    )?
                    .0,
                    200
                );
            }
            Some(desktop(m, &mut http))
        },
    )
    .unwrap();
    assert_eq!(
        desktop(
            Message::Revoke {
                role: Role::Desktop
            },
            &mut http
        )
        .0,
        200
    );
    assert!(p.finish(&raw, Lang::En).unwrap().is_err());
    drop(to);
    assert!(node.wait().unwrap().success());
}

#[test]
fn mutual_confirmation_requires_this_qr_role_and_signature() {
    let (mut pending, _, _) = fixture();
    let peer = &pending.pair.peer;
    let qr = PairingOffer {
        v: 2,
        pairing_id: pending.pair.id.clone(),
        desktop_pubkey_b64: public(&key(1)),
        relay_url: RELAY.into(),
        host: None,
        confirmation_secret_b64: random_b64::<32>().unwrap(),
    };
    let verify = |proof: &Signed| {
        confirm_peer(
            &qr,
            peer,
            Instant::now() + Duration::from_secs(10),
            |_, _| Some((200, serde_json::to_vec(proof).unwrap())),
        )
        .is_some()
    };
    let mut proof = envelope(
        &qr.pairing_id,
        confirmation(
            &qr,
            &peer.phone_pubkey_b64,
            &peer.phone_hpke_b64,
            Role::Phone,
        )
        .unwrap(),
    )
    .unwrap();
    proof.sign(&key(2)).unwrap();
    assert!(verify(&proof));
    for change in 0..6 {
        let mut wrong = proof.clone();
        match change {
            0 => wrong.pairing_id = random_b64::<16>().unwrap(),
            1 => wrong.timestamp -= 661,
            2 => wrong.timestamp += 120,
            3 => {
                wrong.message = confirmation(
                    &qr,
                    &peer.phone_pubkey_b64,
                    &peer.phone_hpke_b64,
                    Role::Desktop,
                )
                .unwrap()
            }
            4 => {
                if let Message::Confirm {
                    ref mut proof_b64, ..
                } = wrong.message
                {
                    *proof_b64 = random_b64::<32>().unwrap();
                }
            }
            _ => {}
        }
        wrong.sign(&key(if change == 5 { 3 } else { 2 })).unwrap();
        assert!(!verify(&wrong));
    }
    pending.pair.mutual = false;
    let legacy: Pair =
        serde_json::from_value(serde_json::json!({"id":pending.pair.id,"peer":pending.pair.peer}))
            .unwrap();
    assert!(!legacy.mutual);
}

#[test]
fn only_one_confirmed_phone_can_be_stored() {
    let a = fixture().0.pair;
    let b = fixture().0.pair;
    assert!(mac::decode_pair(&serde_json::to_vec(&a).unwrap()).unwrap() == a);
    assert!(mac::decode_pair(&serde_json::to_vec(&[a, b]).unwrap()).is_err());
}

#[test]
fn replacement_preserves_previous_on_error_and_revokes_once() {
    let a = fixture().0.pair;
    let b = fixture().0.pair;
    let mut saved = vec![];
    assert!(replace(Some(&a), &b, |_| None, |_| panic!()).is_none());
    assert!(
        replace(
            Some(&a),
            &b,
            |p| {
                saved.push(p.id.clone());
                Some(())
            },
            |_| None
        )
        .is_none()
    );
    assert_eq!(saved, [b.id.clone(), a.id.clone()]);
    saved.clear();
    let mut revoked = vec![];
    replace(
        Some(&a),
        &b,
        |p| {
            saved.push(p.id.clone());
            Some(())
        },
        |id| {
            revoked.push(id.to_string());
            Some(())
        },
    )
    .unwrap();
    assert_eq!(saved, [b.id]);
    assert_eq!(revoked, [a.id]);
}

#[test]
fn phone_reply_updates_only_the_approved_target() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = std::env::temp_dir().join(format!("bestow-target-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("gh");
    let state = dir.join("DEMO_KEY");
    fs::write(
        &file,
        r#"#!/bin/sh
test "$*" = "secret set DEMO_KEY --repo test-owner/test-project" || exit 4
test "$GH_HOST" = github.com && test "$GH_CONFIG_DIR" = "$HOME/.config/gh" || exit 5
test -z "$GH_TOKEN$GITHUB_TOKEN$HTTPS_PROXY" || exit 6
value=$(cat)
echo "$value"
echo "$value" >&2
test "$value" != fail-fixture || exit 9
printf %s "$value" > "$HOME/DEMO_KEY"
"#,
    )
    .unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    let args = vec![
        file.to_str().unwrap().to_owned(),
        "secret".into(),
        "set".into(),
        "DEMO_KEY".into(),
        "--repo".into(),
        "test-owner/test-project".into(),
    ];
    assert!(crate::github::target(&args));
    // The test double is never accepted by the production signature check.
    assert!(crate::recipient::Recipient::verify(&args).is_none());
    let display = crate::recipient::render(&args).unwrap();
    for (value, expected) in [
        (Some("new-fixture"), true),
        (None, false),
        (Some("fail-fixture"), false),
    ] {
        fs::write(&state, "previous").unwrap();
        let (pending, msg, secret) = command_fixture(&display, Some("deploy-key"));
        let req = decrypt(&pending, &msg, &secret);
        assert_eq!(req.command, display);
        let answer = match value {
            None => Answer::Denied {},
            Some(value) => {
                let info = hpke_info(
                    Direction::Value,
                    &pending.pair.id,
                    &pending.request_id,
                    pending.expires,
                )
                .unwrap();
                let plain = serde_json::to_vec(&ResponseBody {
                    value: value.into(),
                })
                .unwrap();
                Answer::Value {
                    ciphertext_b64: seal(&req.reply_pubkey_b64, &info, &plain).unwrap(),
                }
            }
        };
        let mut signed = response(&pending, answer);
        signed.sign(&key(2)).unwrap();
        let result = pending
            .finish(&serde_json::to_vec(&signed).unwrap(), Lang::En)
            .unwrap();
        let ok = result.is_ok_and(|value| {
            let mut cmd = crate::github::configure(&file, &args[1..], &dir);
            cmd.env_remove("GH_TOKEN")
                .env_remove("GITHUB_TOKEN")
                .env_remove("HTTPS_PROXY")
                .env("GH_CONFIG_DIR", dir.join(".config/gh"));
            crate::recipient::deliver(&mut cmd, value, false, |_| true)
        });
        assert_eq!(ok, expected);
        assert_eq!(
            fs::read_to_string(&state).unwrap(),
            if expected { "new-fixture" } else { "previous" }
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn encrypted_env_update_is_scoped_to_reviewed_path_and_key() {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    let dir = std::env::temp_dir().join(format!("bestow-env-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join(".env.test");
    let args = vec![
        "env-file".into(),
        file.to_str().unwrap().into(),
        "DEMO_KEY".into(),
    ];
    for mode in ["deny", "changed", "approve", "create"] {
        if mode == "create" {
            fs::remove_file(&file).unwrap()
        } else {
            fs::write(&file, "KEEP=unchanged\nDEMO_KEY=old\n").unwrap()
        }
        let receiver = crate::recipient::Recipient::verify(&args).unwrap();
        let (pending, msg, secret) = command_fixture(&receiver.display, Some("deploy-key"));
        let request = decrypt(&pending, &msg, &secret);
        assert!(request.command.contains(".env.test") && request.command.contains("DEMO_KEY"));
        let answer = if mode == "deny" {
            Answer::Denied {}
        } else {
            let info = hpke_info(
                Direction::Value,
                &pending.pair.id,
                &pending.request_id,
                pending.expires,
            )
            .unwrap();
            let plain = serde_json::to_vec(&ResponseBody {
                value: "env-fixture".into(),
            })
            .unwrap();
            Answer::Value {
                ciphertext_b64: seal(&request.reply_pubkey_b64, &info, &plain).unwrap(),
            }
        };
        if mode == "changed" {
            fs::write(&file, "DEMO_KEY=external-change\n").unwrap()
        }
        let mut signed = response(&pending, answer);
        signed.sign(&key(2)).unwrap();
        let ok = pending
            .finish(&serde_json::to_vec(&signed).unwrap(), Lang::En)
            .unwrap()
            .is_ok_and(|v| receiver.deliver(v, false));
        assert_eq!(ok, matches!(mode, "approve" | "create"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            match mode {
                "approve" => "KEEP=unchanged\nDEMO_KEY=env-fixture\n",
                "create" => "DEMO_KEY=env-fixture\n",
                "changed" => "DEMO_KEY=external-change\n",
                _ => "KEEP=unchanged\nDEMO_KEY=old\n",
            }
        );
        if ok {
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            )
        }
    }
    fs::remove_file(&file).unwrap();
    symlink(dir.join("other"), &file).unwrap();
    assert!(crate::recipient::Recipient::verify(&args).is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn one_request_or_resume_by_id_without_another_push() {
    for first in [Some(200), Some(201), None, Some(429)] {
        let (pending, msg, _) = fixture();
        let mut sent = 0;
        let mut polls = 0;
        let raw = paired_relay(
            &pending.pair,
            msg,
            || Ok(Some(pending.pair.clone())),
            |_, m| match m {
                Message::Request { .. } => {
                    sent += 1;
                    first.map(|s| (s, vec![1]))
                }
                Message::Poll { request_id, wait } => {
                    assert_eq!(request_id, pending.request_id);
                    assert!(wait > 0 && wait <= MAX_WAIT);
                    polls += 1;
                    Some((200, vec![2]))
                }
                _ => panic!(),
            },
        );
        assert_eq!(sent, 1);
        assert_eq!(polls, usize::from(first == Some(201) || first.is_none()));
        assert_eq!(
            raw,
            match first {
                Some(200) => Some(vec![1]),
                Some(429) => None,
                _ => Some(vec![2]),
            }
        );
    }
}

#[test]
fn encrypted_login_is_atomic() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("bestow-credentials-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join(".env.test");
    let args = vec![
        "env-login".into(),
        file.to_str().unwrap().into(),
        "DEMO_USER".into(),
        "DEMO_PASSWORD".into(),
    ];
    let original = "KEEP=1\nDEMO_USER=old\nDEMO_PASSWORD=old\n";
    for value in [
        None,
        Some("demo"),
        Some("demo\nbad\nextra"),
        Some("demo\n"),
        Some("demo\nfixture"),
    ] {
        fs::write(&file, original).unwrap();
        let receiver = crate::recipient::Recipient::verify(&args).unwrap();
        let (pending, msg, secret) = command_fixture(&receiver.display, Some("login"));
        let request = decrypt(&pending, &msg, &secret);
        assert_eq!(request.input_type.as_deref(), Some("credentials"));
        assert_eq!(request.cli_version.as_deref(), Some(crate::CLI_VERSION));
        assert_eq!(request.command, receiver.display);
        let answer = match value {
            Some(v) => {
                let info = hpke_info(
                    Direction::Value,
                    &pending.pair.id,
                    &pending.request_id,
                    pending.expires,
                )
                .unwrap();
                let plain = serde_json::to_vec(&ResponseBody { value: v.into() }).unwrap();
                Answer::Value {
                    ciphertext_b64: seal(&request.reply_pubkey_b64, &info, &plain).unwrap(),
                }
            }
            None => Answer::Denied {},
        };
        let mut signed = response(&pending, answer);
        signed.sign(&key(2)).unwrap();
        let raw = serde_json::to_vec(&signed).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("fixture"));
        let ok = pending
            .finish(&raw, Lang::En)
            .is_some_and(|r| r.is_ok_and(|v| receiver.deliver(v, false)));
        assert_eq!(ok, value == Some("demo\nfixture"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            if ok {
                "KEEP=1\nDEMO_USER=demo\nDEMO_PASSWORD=fixture\n"
            } else {
                original
            }
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_outbound_calls_without_a_confirmed_local_pair() {
    let (pending, message, _) = fixture();
    let pair = pending.pair;
    let mut legacy = pair.clone();
    legacy.mutual = false;
    let mut broken = pair.clone();
    broken.peer.phone_pubkey_b64.clear();
    let mut duplicate = pair.clone();
    duplicate.peer.phone_hpke_b64 = duplicate.peer.phone_pubkey_b64.clone();
    for invalid in [legacy, broken, duplicate] {
        assert!(
            paired_relay(
                &invalid,
                message.clone(),
                || Ok(Some(invalid.clone())),
                |_, _| panic!("unconfirmed request")
            )
            .is_none()
        );
        disconnect(&invalid, |_| panic!("unconfirmed revoke")).unwrap();
    }
    for local in [Ok(None), Err(()), Ok(Some(fixture().0.pair))] {
        assert!(
            paired_relay(
                &pair,
                message.clone(),
                || local.clone(),
                |_, _| panic!("absent or changed pairing")
            )
            .is_none()
        );
    }
}

#[test]
fn disconnect_while_waiting_stops_polls() {
    let (pending, message, _) = fixture();
    let pair = pending.pair;
    let mut selected = Some(pair.clone());
    let mut calls = 0;
    let result = paired_relay(
        &pair,
        message,
        || Ok(selected.take()),
        |_, m| {
            calls += 1;
            assert!(matches!(m, Message::Request { .. }));
            Some((201, vec![]))
        },
    );
    assert!(result.is_none());
    assert_eq!(calls, 1);
}

#[test]
fn camera_link_keeps_the_offer_in_the_fragment() {
    let qr = PairingOffer {
        v: 2,
        relay_url: RELAY.into(),
        pairing_id: "test".into(),
        desktop_pubkey_b64: "key".into(),
        host: Some("Test 컴퓨터".into()),
        confirmation_secret_b64: "test-secret".into(),
    };
    let url = pair_url(&qr).unwrap();
    let (route, fragment) = url.split_once('#').unwrap();
    assert_eq!(route, "https://bestow.hmm.tips/pair");
    assert_eq!(
        B64.decode(fragment).unwrap(),
        serde_json::to_vec(&qr).unwrap()
    );
    assert!(!fragment.contains(['/', '?', '#', '=']));
}
