use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use hmac::{Hmac, Mac};
use hpke::{
    Deserializable, Kem, OpModeR, OpModeS, Serializable, aead::AesGcm256, kdf::HkdfSha256,
    kem::DhP256HkdfSha256 as P256,
};
use p256::ecdsa::{
    Signature, SigningKey, VerifyingKey,
    signature::{Signer, Verifier},
};
use rand_core::{OsRng, TryRngCore};
use sha2::Sha256;

#[derive(Debug)]
pub struct Invalid;
type Result<T> = std::result::Result<T, Invalid>;
pub type ReplyKey = <P256 as Kem>::PrivateKey;

pub fn random_b64<const N: usize>() -> Result<String> {
    let mut raw = [0; N];
    OsRng.try_fill_bytes(&mut raw).map_err(|_| Invalid)?;
    Ok(B64.encode(raw))
}

fn decode(s: &str) -> Result<Vec<u8>> {
    B64.decode(s).map_err(|_| Invalid)
}

fn id(s: &str) -> Result<()> {
    if s.len() != 22 || decode(s)?.len() != 16 {
        return Err(Invalid);
    }
    Ok(())
}

pub(crate) fn public(s: &str) -> Result<VerifyingKey> {
    let bytes = decode(s)?;
    if bytes.len() != 65 || bytes[0] != 4 {
        return Err(Invalid);
    }
    VerifyingKey::from_sec1_bytes(&bytes).map_err(|_| Invalid)
}

fn ciphertext(s: &str) -> Result<Vec<u8>> {
    let bytes = decode(s)?;
    if bytes.len() < 82 || bytes[0] != 4 {
        return Err(Invalid);
    }
    <P256 as Kem>::EncappedKey::from_bytes(&bytes[..65]).map_err(|_| Invalid)?;
    Ok(bytes)
}

impl Signed {
    /// Ordered ASCII fields, LF separator, no implicit trailing LF.
    pub fn signing_bytes(&self) -> Result<Vec<u8>> {
        id(&self.pairing_id)?;
        id(&self.nonce_b64)?;
        if self.v != RELAY_PROTOCOL_VERSION || self.timestamp > 9_007_199_254_740_991 {
            return Err(Invalid);
        }
        let (op, tail) = match &self.message {
            Message::Offer {
                desktop_pubkey_b64: d,
            } => {
                public(d)?;
                ("offer", format!("\nmutual\n{d}"))
            }
            Message::Accept {
                desktop_pubkey_b64: d,
                phone_pubkey_b64: p,
                phone_hpke_b64: k,
                push_b64: t,
            } => {
                public(d)?;
                public(p)?;
                public(k)?;
                let token = decode(t)?;
                if d == p
                    || p == k
                    || d == k
                    || token.len() > 4096
                    || !token.iter().all(u8::is_ascii_graphic)
                {
                    return Err(Invalid);
                }
                ("accept", format!("\nmutual\n{d}\n{p}\n{k}\n{t}"))
            }
            Message::Confirm {
                role,
                desktop_pubkey_b64: d,
                phone_pubkey_b64: p,
                phone_hpke_b64: k,
                proof_b64: tag,
            } => {
                public(d)?;
                public(p)?;
                public(k)?;
                if d == p || p == k || d == k || decode(tag)?.len() != 32 {
                    return Err(Invalid);
                }
                let side = role.name();
                ("confirm", format!("\n{side}\n{d}\n{p}\n{k}\n{tag}"))
            }
            Message::Subscription {
                store,
                purchase_b64,
            } => {
                let raw = decode(purchase_b64)?;
                if raw.is_empty() || raw.len() > 4096 || !raw.iter().all(u8::is_ascii_graphic) {
                    return Err(Invalid);
                }
                let store = match store {
                    Store::Apple => "apple",
                    Store::Google => "google",
                };
                ("subscription", format!("\n{store}\n{purchase_b64}"))
            }
            Message::Status {} => ("status", String::new()),
            Message::NoFill {
                request_id,
                reward_token,
            } => {
                if decode(request_id)?.len() != 16 || decode(reward_token)?.len() != 32 {
                    return Err(Invalid);
                }
                ("no_fill", format!("\n{request_id}\n{reward_token}"))
            }
            Message::Push { push_b64 } => {
                let token = decode(push_b64)?;
                if token.len() > 4096 || !token.iter().all(u8::is_ascii_graphic) {
                    return Err(Invalid);
                }
                ("push", format!("\n{push_b64}"))
            }
            Message::List {} => ("list", String::new()),
            Message::Revoke { role } => (
                "revoke",
                match role {
                    Role::Desktop => "\ndesktop",
                    Role::Phone => "\nphone",
                }
                .into(),
            ),
            Message::Fetch { request_id: r } => {
                id(r)?;
                ("fetch", format!("\n{r}"))
            }
            Message::Poll {
                request_id: r,
                wait,
            } => {
                id(r)?;
                if *wait > MAX_WAIT {
                    return Err(Invalid);
                }
                ("poll", format!("\n{r}\n{wait}"))
            }
            Message::Request {
                request_id: r,
                expires_at: e,
                ciphertext_b64: c,
            } => {
                id(r)?;
                ciphertext(c)?;
                if *e <= self.timestamp || e - self.timestamp > MAX_TTL {
                    return Err(Invalid);
                }
                ("request", format!("\n{r}\n{e}\n{c}"))
            }
            Message::Respond {
                request_id: r,
                expires_at: e,
                answer,
            } => {
                id(r)?;
                if *e > 9_007_199_254_740_991 {
                    return Err(Invalid);
                }
                let a = match answer {
                    Answer::Denied {} => "denied".into(),
                    Answer::Value { ciphertext_b64: c } => {
                        ciphertext(c)?;
                        format!("value\n{c}")
                    }
                };
                ("respond", format!("\n{r}\n{e}\n{a}"))
            }
        };
        Ok(format!(
            "bestow/v1\n{op}\n{}\n{}\n{}{tail}",
            self.pairing_id, self.timestamp, self.nonce_b64
        )
        .into_bytes())
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<()> {
        let sig: Signature = key.sign(&self.signing_bytes()?);
        self.signature_b64 = B64.encode(sig.to_bytes());
        Ok(())
    }

    /// Only signature and shape. Callers check pinned identity, pending IDs and
    /// expiry. Only the relay checks arrival skew and reserves nonces.
    pub fn verify(&self, pinned_key: &str) -> Result<()> {
        let sig = Signature::from_slice(&decode(&self.signature_b64)?).map_err(|_| Invalid)?;
        public(pinned_key)?
            .verify(&self.signing_bytes()?, &sig)
            .map_err(|_| Invalid)
    }
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Desktop => "desktop",
            Role::Phone => "phone",
        }
    }
}

fn pairing_tag(offer: &PairingOffer, phone: &str, hpke: &str, domain: &str) -> Result<[u8; 32]> {
    let secret = decode(&offer.confirmation_secret_b64)?;
    if offer.v != 2 || secret.len() != 32 {
        return Err(Invalid);
    }
    id(&offer.pairing_id)?;
    let desktop = &offer.desktop_pubkey_b64;
    public(desktop)?;
    public(phone)?;
    public(hpke)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&secret).map_err(|_| Invalid)?;
    mac.update(
        format!(
            "bestow/v1/{domain}\n{}\n{desktop}\n{phone}\n{hpke}",
            offer.pairing_id
        )
        .as_bytes(),
    );
    Ok(mac.finalize().into_bytes().into())
}

pub fn confirmation(offer: &PairingOffer, phone: &str, hpke: &str, role: Role) -> Result<Message> {
    let domain = format!("confirm/{}", role.name());
    Ok(Message::Confirm {
        role,
        desktop_pubkey_b64: offer.desktop_pubkey_b64.clone(),
        phone_pubkey_b64: phone.into(),
        phone_hpke_b64: hpke.into(),
        proof_b64: B64.encode(pairing_tag(offer, phone, hpke, &domain)?),
    })
}

pub fn confirmation_code(offer: &PairingOffer, phone: &str, hpke: &str) -> Result<String> {
    let hash = pairing_tag(offer, phone, hpke, "code")?;
    let prefix = u32::from_be_bytes(hash[..4].try_into().unwrap());
    Ok(format!("{:06}", prefix % 1_000_000))
}

pub enum Direction {
    Request,
    Value,
}

pub fn hpke_info(
    direction: Direction,
    pairing: &str,
    request: &str,
    expires: u64,
) -> Result<Vec<u8>> {
    id(pairing)?;
    id(request)?;
    let kind = match direction {
        Direction::Request => "request",
        Direction::Value => "value",
    };
    Ok(format!("bestow/v1/{kind}\n{pairing}\n{request}\n{expires}").into_bytes())
}

pub fn reply_keypair() -> (ReplyKey, String) {
    let (sk, pk) = P256::gen_keypair(&mut OsRng.unwrap_err());
    (sk, B64.encode(pk.to_bytes()))
}

/// RFC 9180 base mode, single shot, empty AAD. Wire = enc || ct (includes tag).
pub fn seal(recipient: &str, info: &[u8], plaintext: &[u8]) -> Result<String> {
    public(recipient)?;
    let pk = <P256 as Kem>::PublicKey::from_bytes(&decode(recipient)?).map_err(|_| Invalid)?;
    let (enc, ct) = hpke::single_shot_seal::<AesGcm256, HkdfSha256, P256, _>(
        &OpModeS::Base,
        &pk,
        info,
        plaintext,
        &[],
        &mut OsRng.unwrap_err(),
    )
    .map_err(|_| Invalid)?;
    let mut out = enc.to_bytes().to_vec();
    out.extend(ct);
    Ok(B64.encode(out))
}

pub fn open(key: &ReplyKey, info: &[u8], sealed: &str) -> Result<Vec<u8>> {
    let raw = ciphertext(sealed)?;
    let enc = <P256 as Kem>::EncappedKey::from_bytes(&raw[..65]).map_err(|_| Invalid)?;
    hpke::single_shot_open::<AesGcm256, HkdfSha256, P256>(
        &OpModeR::Base,
        key,
        &enc,
        info,
        &raw[65..],
        &[],
    )
    .map_err(|_| Invalid)
}
