//! Web Push (RFC 8030) with aes128gcm payloads (RFC 8291) and VAPID (RFC 8292), sent through curl.
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use ring::{aead, agreement, hkdf};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SUBJECT: &str = "https://github.com/GangEunzzang/threadline";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    pub endpoint: String,
    /// The browser's P-256 key, base64url.
    pub p256dh: String,
    /// 16-byte secret, base64url.
    pub auth: String,
    /// The phone's language; its service worker writes the notification in it.
    #[serde(default)]
    pub lang: String,
}

/// This Mac's VAPID key, made once and kept with the companion's files.
pub struct Vapid {
    pair: EcdsaKeyPair,
}

impl Vapid {
    pub fn load_or_create(dir: &Path) -> Result<Self, String> {
        let file = dir.join("vapid.pk8");
        let rng = SystemRandom::new();
        let pkcs8 = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(_) => {
                let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).map_err(|_| "could not make a push key".to_string())?;
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                std::fs::write(&file, doc.as_ref()).map_err(|e| e.to_string())?;
                crate::companion::store::private(&file);
                doc.as_ref().to_vec()
            }
        };
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8, &rng).map_err(|_| "the push key is unreadable".to_string())?;
        Ok(Self { pair })
    }

    /// The `applicationServerKey` a browser subscribes with.
    pub fn public_key(&self) -> String {
        B64.encode(self.pair.public_key().as_ref())
    }

    fn token(&self, endpoint: &str, now_s: i64) -> Result<String, String> {
        let audience = origin(endpoint).ok_or("bad push endpoint")?;
        let header = B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = B64.encode(serde_json::json!({ "aud": audience, "exp": now_s + 12 * 3600, "sub": SUBJECT }).to_string());
        let input = format!("{header}.{claims}");
        let sig = self.pair.sign(&SystemRandom::new(), input.as_bytes()).map_err(|_| "could not sign".to_string())?;
        Ok(format!("{input}.{}", B64.encode(sig.as_ref())))
    }

    /// Sends one message. `Ok(false)` means the subscription is gone and should be forgotten.
    pub fn send(&self, sub: &Subscription, payload: &[u8], scratch: &Path) -> Result<bool, String> {
        let body = encrypt(sub, payload)?;
        let now_s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let auth = format!("vapid t={}, k={}", self.token(&sub.endpoint, now_s)?, self.public_key());
        let mut random = [0u8; 8];
        SystemRandom::new().fill(&mut random).map_err(|_| "no randomness")?;
        let file = scratch.join(format!("push-{}.bin", B64.encode(random)));
        std::fs::write(&file, &body).map_err(|e| e.to_string())?;
        let mut config = format!("url = \"{}\"\n", sub.endpoint.replace('"', ""));
        for h in [format!("Authorization: {auth}"), "Content-Encoding: aes128gcm".into(), "Content-Type: application/octet-stream".into(), "TTL: 86400".into(), "Urgency: high".into()] {
            config.push_str(&format!("header = \"{h}\"\n"));
        }
        config.push_str(&format!("data-binary = \"@{}\"\n", file.display()));
        let out = Command::new("curl")
            .args(["-sS", "-m", "15", "-o", "/dev/null", "-w", "%{http_code}", "-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(config.as_bytes())?;
                }
                child.wait_with_output()
            });
        let _ = std::fs::remove_file(&file);
        let out = out.map_err(|e| format!("curl: {e}"))?;
        let status: u16 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0);
        match status {
            200..=299 => Ok(true),
            404 | 410 => Ok(false),
            0 => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
            s => Err(format!("push service answered {s}")),
        }
    }
}

fn origin(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split('/').next()?;
    Some(format!("https://{host}"))
}

struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand(prk: &hkdf::Prk, info: &[u8], len: usize) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; len];
    prk.expand(&[info], Len(len)).and_then(|okm| okm.fill(&mut out)).map_err(|_| "hkdf failed".to_string())?;
    Ok(out)
}

/// One aes128gcm record for the subscription's keys.
pub fn encrypt(sub: &Subscription, payload: &[u8]) -> Result<Vec<u8>, String> {
    let rng = SystemRandom::new();
    let ua_public = B64.decode(sub.p256dh.trim_end_matches('=')).map_err(|_| "bad p256dh")?;
    let auth = B64.decode(sub.auth.trim_end_matches('=')).map_err(|_| "bad auth")?;
    let mut salt = [0u8; 16];
    rng.fill(&mut salt).map_err(|_| "no randomness")?;
    let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).map_err(|_| "no key")?;
    let as_public = private.compute_public_key().map_err(|_| "no key")?.as_ref().to_vec();
    let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &ua_public);
    let shared = agreement::agree_ephemeral(private, &peer, |s| s.to_vec()).map_err(|_| "the browser's key is not a P-256 point")?;

    let prk_key = hkdf::Salt::new(hkdf::HKDF_SHA256, &auth).extract(&shared);
    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(&ua_public);
    key_info.extend_from_slice(&as_public);
    let ikm = expand(&prk_key, &key_info, 32)?;
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, &salt).extract(&ikm);
    let cek = expand(&prk, b"Content-Encoding: aes128gcm\0", 16)?;
    let nonce = expand(&prk, b"Content-Encoding: nonce\0", 12)?;

    let mut record = payload.to_vec();
    record.push(2);
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).map_err(|_| "aes key")?);
    let nonce = aead::Nonce::try_assume_unique_for_key(&nonce).map_err(|_| "nonce")?;
    key.seal_in_place_append_tag(nonce, aead::Aad::empty(), &mut record).map_err(|_| "seal failed")?;

    let mut body = salt.to_vec();
    body.extend_from_slice(&4096u32.to_be_bytes());
    body.push(as_public.len() as u8);
    body.extend_from_slice(&as_public);
    body.extend_from_slice(&record);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decrypts as a browser would, with the subscription's private key.
    fn open(body: &[u8], ua_private: agreement::EphemeralPrivateKey, ua_public: &[u8], auth: &[u8]) -> Vec<u8> {
        let salt = &body[..16];
        let idlen = body[20] as usize;
        let as_public = &body[21..21 + idlen];
        let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, as_public);
        let shared = agreement::agree_ephemeral(ua_private, &peer, |s| s.to_vec()).expect("ecdh");
        let prk_key = hkdf::Salt::new(hkdf::HKDF_SHA256, auth).extract(&shared);
        let mut info = b"WebPush: info\0".to_vec();
        info.extend_from_slice(ua_public);
        info.extend_from_slice(as_public);
        let ikm = expand(&prk_key, &info, 32).expect("ikm");
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(&ikm);
        let cek = expand(&prk, b"Content-Encoding: aes128gcm\0", 16).expect("cek");
        let nonce = expand(&prk, b"Content-Encoding: nonce\0", 12).expect("nonce");
        let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).expect("key"));
        let mut record = body[21 + idlen..].to_vec();
        let plain = key.open_in_place(aead::Nonce::try_assume_unique_for_key(&nonce).expect("n"), aead::Aad::empty(), &mut record).expect("open");
        let end = plain.iter().rposition(|b| *b == 2).expect("delimiter");
        plain[..end].to_vec()
    }

    #[test]
    fn a_browser_can_read_what_is_sent() {
        let rng = SystemRandom::new();
        let ua_private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).expect("key");
        let ua_public = ua_private.compute_public_key().expect("pub").as_ref().to_vec();
        let auth = [7u8; 16];
        let sub = Subscription { endpoint: "https://push.example/x".into(), p256dh: B64.encode(&ua_public), auth: B64.encode(auth), lang: String::new() };
        let body = encrypt(&sub, b"{\"title\":\"FEAT-1\"}").expect("encrypt");
        assert_eq!(u32::from_be_bytes([body[16], body[17], body[18], body[19]]), 4096);
        assert_eq!(open(&body, ua_private, &ua_public, &auth), b"{\"title\":\"FEAT-1\"}");
    }

    #[test]
    fn vapid_tokens_name_the_push_service() {
        let dir = std::env::temp_dir().join(format!("tl-vapid-{}", std::process::id()));
        let vapid = Vapid::load_or_create(&dir).expect("vapid");
        assert_eq!(Vapid::load_or_create(&dir).expect("again").public_key(), vapid.public_key());
        assert_eq!(B64.decode(vapid.public_key()).expect("b64").len(), 65);
        let token = vapid.token("https://fcm.googleapis.com/fcm/send/abc", 1000).expect("token");
        let claims = token.split('.').nth(1).expect("claims");
        let claims: serde_json::Value = serde_json::from_slice(&B64.decode(claims).expect("b64")).expect("json");
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
