# Relay v1

[Wire types](../src/protocol.rs) · [Byte encoding](../src/protocol/crypto.rs) · [13 interoperability cases](../tests/vectors/relay-v1.json)

| | Phone approval |
|---|---|
| en | Confirm the same six digits on both devices. Denial is free. Close the ad and verify credit before entering a value. |
| ko | 두 기기의 여섯 자리가 같은지 확인하세요. 거부는 무료입니다. 광고를 닫고 크레딧을 확인한 뒤 값을 입력하세요. |
| ja | 両方の端末で6桁の番号が一致することを確認してください。拒否は無料です。広告を閉じ、クレジットを確認してから値を入力してください。 |
| zh | 请确认两台设备上的六位数字相同。拒绝无需付费。关闭广告并确认获得奖励后再输入内容。 |

## Signed transport

Use HTTPS with a trusted relay origin. POST a UTF-8 JSON Signed object (maximum 65,536 bytes).
For GET and DELETE put base64url of those bytes in X-Bestow (maximum 4,096 encoded bytes), no body.
Reject unknown and duplicate fields. Integers are nonnegative safe integers.
Binary strings use RFC 4648 base64url without padding, whitespace or nonzero pad bits.
Pairing IDs, request IDs and nonces are independent 16-byte CSPRNG outputs.
The URL must match the signed operation, IDs and wait exactly. No other query parameters.
Paths below are relative to /relay. P and R denote the pairing and request IDs.

| op | method and path | signer | extra fields in signature order |
|---|---|---|---|
| offer | POST /pairings | desktop | literal `mutual`, desktop_pubkey_b64 |
| accept | POST /pairings/P/accept | phone | literal `mutual`, desktop_pubkey_b64, phone_pubkey_b64, phone_hpke_b64, push_b64 |
| confirm | POST /pairings/P/confirm | specified device | role, desktop_pubkey_b64, phone_pubkey_b64, phone_hpke_b64, proof_b64 |
| status | GET /pairings/P | desktop | none |
| revoke | DELETE /pairings/P | specified device | role (desktop or phone) |
| request | POST /requests | desktop | request_id, expires_at, ciphertext_b64 |
| no_fill | POST /requests/R/no-fill | phone | request_id, reward_token |
| push | POST /pairings/P/push | phone | push_b64 |
| list | GET /requests | phone | none |
| subscription | POST /subscription | phone | store (apple or google), purchase_b64 |
| fetch | GET /requests/R | phone | request_id |
| respond | POST /requests/R/response | phone | request_id, expires_at, answer.kind, then answer.ciphertext_b64 only for value |
| poll | GET /requests/R/response?wait=N | desktop | request_id, wait (0–55) |

Join ASCII fields with a single LF between adjacent fields. Start with literal
`bestow/v1`, op, pairing_id, timestamp, nonce_b64, then the row's extra fields.
Use shortest decimal integers. No BOM, escaping, quotes or terminator. An empty final
push_b64 leaves the separator at the end. Otherwise encode a printable ASCII FCM token
(1–4,096 bytes, no spaces). ECDSA P-256 with SHA-256 hashes those bytes once.
signature_b64 encodes fixed-width big-endian r || s (32 bytes each, both valid s forms).
Only the confirmed phone can replace its token via `push`. The empty string
removes it. A notification contains an opaque request ID and generic localized
text. Fetch and authenticate the pending request before displaying any detail.
All public points are validated uncompressed SEC1 (04 || X || Y, 65 bytes).

Time is Unix seconds. At ingress check timestamp within ±60 seconds and atomically
reserve (signer public key, nonce) through timestamp + 60 inclusive, across all operations.
Retries use fresh nonces. Verify offer and accept with their supplied signing keys, match
accept to the offered desktop key, and pin both phone keys after local confirmation.
Use registered keys for all subsequent calls. Accept once within 600 seconds.
Status returns only phone_pubkey_b64 and phone_hpke_b64 (204 while pending).
List returns pending request IDs and may include a bounded array of signed
`deliveries`. Verify each envelope against its pending ID and pinned key just
as for fetch. Fetch only missing entries. An optional `cli_release` string is
a display hint and cannot change download URLs or trigger an installation.

The desktop may send `Prefer: wait=55` with POST /requests. This transport hint
does not change the signed bytes. A 200 carries the original signed answer,
consumed once and subject to the same verification as poll. A 201 indicates
creation without a delivered answer, including older relays. After 201 or a
lost connection use signed poll on that same ID until expiry. Never repost.
Fetch and poll return the original Signed JSON.
Poll consumes an answer once, or returns 204 on timeout. Revoke cascades to mailboxes.

## Pairing and encryption

The QR payload is `https://bestow.hmm.tips/pair#` followed by unpadded base64url of the UTF-8 offer JSON. The apps decode it locally and accept earlier bare JSON. A phone camera can open the store route. The HTTP request excludes the fragment, and each redirect supplies its own fixed fragment to avoid inheriting the offer. Camera apps and browser history may retain scanned links. Treat the whole link as sensitive, never paste or log it, and rescan with bestow after installation.

QR version 2 requires both devices to confirm. Envelope version stays 1.
The literal `mutual` is part of the signature input only, preventing older
implementations from silently establishing a one-sided pairing.
The optional QR-only `host` is an untrusted display hint until a verified request supplies the current hostname. It does not enter the proof or relay offer. Phone aliases are local to a pairing and never enter the protocol.

The QR includes a random 32-byte confirmation_secret_b64, kept off the network and terminal.
HMAC-SHA256 keyed by those bytes covers LF-joined ASCII fields `bestow/v1/code`,
pairing_id, desktop_pubkey_b64, phone_pubkey_b64, phone_hpke_b64.
Interpret the first four digest bytes as unsigned big-endian, reduce modulo 1000000,
and display six decimal digits with leading zeros. Confirm the match independently on the desktop and phone. Cancel on mismatch.
Use separate signing and HPKE keys.

For each role compute a full 32-byte HMAC with the same key and fields,
replacing the code prefix with `bestow/v1/confirm/desktop` or
`bestow/v1/confirm/phone`. Encode it as proof_b64. Never send the QR secret or
digits. After local user confirmation, sign and post the role-specific proof.
The relay checks the pinned signer and all three keys. It returns 202 while
waiting and 200 with the other device’s original signed confirmation when both
arrive. Repeat with fresh nonces. Each endpoint must verify the opposite role,
signature, pairing ID, three keys and expected proof before persisting the peer.
An HTTP success alone cannot establish a pairing.

Until both confirmations arrive the relay only permits setup and revocation.
Expire incomplete sessions 600 seconds after the offer. Remove confirmation
envelopes after this window. A legacy pairing without an activation record
allows only revocation. Disconnect on both devices and scan a new QR.

Use [RFC 9180](https://www.rfc-editor.org/rfc/rfc9180.html) base mode, DHKEM(P-256,
HKDF-SHA256) 0x0010, HKDF-SHA256 0x0001, AES-256-GCM 0x0002. One fresh encapsulation
per message, sequence zero, empty AAD. Info is LF-joined ASCII fields
`bestow/v1/request` or `bestow/v1/value`, pairing_id, request_id, expires_at.
ciphertext_b64 encodes enc (65 bytes) || encrypted plaintext || tag (16 bytes).
No prefix or separate IV. Encrypt UTF-8 JSON RequestBody to phone_hpke_b64 and
ResponseBody to the fresh reply_pubkey_b64 from that request. Discard the reply
private key on completion, cancellation or expiry.

Optional encrypted RequestBody fields `cli_version` and `input_type` are
display and input hints. Legacy pipe requests default to token, and askpass
uses hidden to distinguish passwords from usernames. Reject unknown types,
credentials on askpass, and a visible username for a hidden request.
The phone accepts single-line username (256 UTF-8 bytes), password (1,024),
token (16,384) or OTP (4–12 ASCII digits). A pipe request for `env-login`
uses `credentials`. Its encrypted response value joins username and password
with a single LF. Both keys must be valid and distinct. Neither changes on
denial or invalid input. The relay receives no plaintext field or version.

The paired CLI allows 180 seconds in total. Mobile clients allow 120 seconds
from the signed request timestamp to start entry, capped by expires_at. A started
request can finish ad playback, input and authentication until expires_at. Opening,
refreshing or retrying never resets either deadline or grants an ad waiver.
Unpaired local input keeps its 120-second dialog timeout.

Require 0 < expires_at − request timestamp ≤ 180 and the same bound relative to relay receipt.
A response echoes that exact expiry. Recipients verify the pinned signature, operation,
pairing, request and expiry before decrypting or displaying. Check expiry again on use.
Queue time may exceed ingress skew. Refuse duplicate completed requests and accept only
one answer to a locally pending request. When rewards are enabled, a value requires a verified subscription, a credit
or a no-fill exception bound to that pending request. With no ad integration
a value can be sent without a credit. A denial is always free and never produces output.

## Purchase checks

The phone sends the Apple original transaction ID or Google Play purchase token as
base64url of 1–4096 printable ASCII bytes without spaces. This identifier goes to
the relay for store verification over HTTPS. Never log it or include it in a push.
The relay binds the store account identifier to the phone signing key and checks
the configured app, product and current status before granting access. A list
response may include can_send_value, billing_account, apple_product, play_product
and an opaque reward_token. A missing can_send_value means input is unavailable.
