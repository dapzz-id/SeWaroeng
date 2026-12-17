use crate::error::AppError;
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use axum::{
    body::Body,
    http::{HeaderName, HeaderValue, Request},
    middleware::Next,
    response::Response,
};
use hmac::{Hmac, Mac};
use rand::{distributions::Alphanumeric, rngs::OsRng, Rng, RngCore};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use uuid::Uuid;

fn build_argon2() -> Result<Argon2<'static>, AppError> {
    #[cfg(test)]
    let params = Params::new(1024, 1, 1, None)
        .map_err(|e| AppError::Internal(format!("Invalid Argon2 test params: {e}")))?;

    #[cfg(not(test))]
    let params = Params::new(65536, 4, 1, None)
        .map_err(|e| AppError::Internal(format!("Invalid Argon2 params: {e}")))?;

    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_password_argon2id(plain: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = build_argon2()?;
    argon2
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("Argon2id hash failed: {e}")))
}

/// Verifies either an Argon2id PHC string or a legacy PHP `$2y$`/`$2b$`/`$2a$` bcrypt hash.
/// Returns `(is_valid, needs_rehash_to_argon2id)`.
pub fn verify_password(plain: &str, stored_hash: &str) -> (bool, bool) {
    if stored_hash.starts_with("$argon2id$") {
        let Ok(parsed) = PasswordHash::new(stored_hash) else {
            return (false, false);
        };
        let Ok(argon2) = build_argon2() else {
            return (false, false);
        };
        let valid = argon2.verify_password(plain.as_bytes(), &parsed).is_ok();
        return (valid, false);
    }

    if stored_hash.starts_with("$2y$")
        || stored_hash.starts_with("$2b$")
        || stored_hash.starts_with("$2a$")
    {
        // PHP password_hash(PASSWORD_BCRYPT) emits `$2y$`; normalize prefix to `$2b$` for Rust `bcrypt`.
        let normalized = if let Some(rest) = stored_hash.strip_prefix("$2y$") {
            format!("$2b${rest}")
        } else {
            stored_hash.to_string()
        };
        let valid = bcrypt::verify(plain, &normalized).unwrap_or(false);
        return (valid, valid);
    }

    (false, false)
}

static DUMMY_HASH: OnceLock<String> = OnceLock::new();

/// Neutralizes timing side-channels when an account does not exist during login (OWASP A07).
pub fn verify_dummy_password(plain: &str) {
    let dummy = DUMMY_HASH.get_or_init(|| {
        hash_password_argon2id("sewaroeng-constant-time-guard")
            .unwrap_or_else(|_| "$argon2id$v=19$m=1024,t=1,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_string())
    });
    let _ = verify_password(plain, dummy);
}

/// Validates password complexity matching Laravel AuthController & Flutter SecurityValidator:
/// 8..=128 chars, >= 1 lowercase, >= 1 uppercase, >= 1 digit.
pub fn validate_password_policy(password: &str) -> Option<String> {
    if password.len() < 8 {
        return Some("Password must be at least 8 characters.".to_string());
    }
    if password.len() > 128 {
        return Some("Password must not exceed 128 characters.".to_string());
    }
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !(has_lower && has_upper && has_digit) {
        return Some(
            "Password must contain at least one uppercase letter, one lowercase letter, and one number."
                .to_string(),
        );
    }
    None
}

/// Creates a Laravel Sanctum-compatible personal access token:
/// - `id`: UUIDv7 primary key
/// - `plain_text_token`: `{id}|{secret}`
/// - `token_sha256`: lowercase hex SHA-256 of `secret` stored in `personal_access_tokens.token`
pub fn generate_sanctum_token() -> (Uuid, String, String) {
    let token_id = Uuid::now_v7();
    let secret: String = OsRng
        .sample_iter(&Alphanumeric)
        .take(40)
        .map(char::from)
        .collect();
    let plain_text_token = format!("{token_id}|{secret}");
    let token_sha256 = sha256_hex(&secret);
    (token_id, plain_text_token, token_sha256)
}

pub fn generate_opaque_secret(len: usize) -> String {
    OsRng
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

pub fn sha256_hex(secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(secret.as_bytes());
    hex::encode(hasher.finalize())
}

/// Parses `{uuid}|{secret}` or raw `{secret}` from an `Authorization: Bearer ...` value.
pub fn parse_bearer_token(raw_token: &str) -> Option<(Option<Uuid>, String)> {
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some((id_part, secret_part)) = trimmed.split_once('|') {
        let token_id = Uuid::parse_str(id_part.trim()).ok()?;
        if secret_part.trim().is_empty() {
            return None;
        }
        Some((Some(token_id), sha256_hex(secret_part.trim())))
    } else {
        Some((None, sha256_hex(trimmed)))
    }
}

/// Normalizes Indonesian mobile numbers (matching `App\Support\PhoneNormalizer`).
pub fn normalize_phone(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();

    if let Some(rest) = cleaned.strip_prefix("08") {
        format!("+628{rest}")
    } else if let Some(rest) = cleaned.strip_prefix("628") {
        format!("+628{rest}")
    } else {
        cleaned
    }
}

pub fn is_valid_indonesian_phone(normalized: &str) -> bool {
    if let Some(digits) = normalized.strip_prefix("+628") {
        (8..=13).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

pub fn mask_identity(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 6 {
        return "***".to_string();
    }
    let prefix: String = chars.iter().take(3).collect();
    let suffix: String = chars.iter().skip(chars.len() - 3).collect();
    format!("{prefix}***{suffix}")
}

#[derive(Clone)]
pub struct LoginRateLimiter {
    max_attempts: u32,
    window: Duration,
    buckets: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl LoginRateLimiter {
    pub fn new(max_attempts: u32, window_seconds: u64) -> Self {
        Self {
            max_attempts,
            window: Duration::from_secs(window_seconds),
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn check_blocked(&self, key: &str) -> Option<u64> {
        let mut guard = self.buckets.lock().ok()?;
        let now = Instant::now();
        if let Some((count, started_at)) = guard.get(key).copied() {
            if now.duration_since(started_at) >= self.window {
                guard.remove(key);
                return None;
            }
            if count >= self.max_attempts {
                let remaining = self.window.saturating_sub(now.duration_since(started_at));
                return Some(remaining.as_secs().max(1));
            }
        }
        None
    }

    pub fn hit(&self, key: &str) {
        if let Ok(mut guard) = self.buckets.lock() {
            let now = Instant::now();
            match guard.get_mut(key) {
                Some((count, started_at)) if now.duration_since(*started_at) < self.window => {
                    *count += 1;
                }
                _ => {
                    guard.insert(key.to_string(), (1, now));
                }
            }
        }
    }

    pub fn clear(&self, key: &str) {
        if let Ok(mut guard) = self.buckets.lock() {
            guard.remove(key);
        }
    }
}

/// Injects baseline OWASP security headers and ensures `X-Request-ID` propagation.
pub async fn security_headers_middleware(req: Request<Body>, next: Next) -> Response {
    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::now_v7().to_string());

    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        HeaderName::from_static("x-xss-protection"),
        HeaderValue::from_static("0"),
    );
    if let Ok(val) = HeaderValue::from_str(&request_id) {
        headers.insert(HeaderName::from_static("x-request-id"), val);
    }
    res
}

pub fn validate_nik(raw: &str) -> Result<String, AppError> {
    let digits: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() != 16 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::validation_field(
            "nik",
            "NIK wajib berupa tepat 16 digit angka sesuai KTP.",
        ));
    }
    Ok(digits)
}

pub fn mask_nik(nik: &str) -> String {
    let clean: String = nik.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean.len() < 8 {
        return "****".to_string();
    }
    let prefix: String = clean.chars().take(4).collect();
    let suffix: String = clean.chars().skip(clean.len() - 4).collect();
    format!("{prefix}********{suffix}")
}

pub fn validate_nib(raw: Option<&str>, required: bool) -> Result<Option<String>, AppError> {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        if required {
            return Err(AppError::validation_field(
                "nib",
                "NIB wajib diisi untuk tipe bisnis yang diajukan (13 digit angka).",
            ));
        }
        return Ok(None);
    }
    let digits: String = trimmed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() != 13 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::validation_field(
            "nib",
            "Format NIB tidak valid (harus berupa 13 digit angka OSS/BKPM).",
        ));
    }
    Ok(Some(digits))
}

pub fn validate_image_data_url(raw: &str, field: &str, max_len: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation_field(
            field,
            "Berkas gambar tidak boleh kosong.",
        ));
    }
    if trimmed.len() > max_len {
        return Err(AppError::validation_field(
            field,
            "Ukuran gambar terlalu besar (maksimal ~1.5 MB per gambar).",
        ));
    }
    let valid_prefix = trimmed.starts_with("data:image/jpeg;base64,")
        || trimmed.starts_with("data:image/jpg;base64,")
        || trimmed.starts_with("data:image/png;base64,")
        || trimmed.starts_with("data:image/webp;base64,");
    if !valid_prefix {
        return Err(AppError::validation_field(
            field,
            "Format gambar wajib JPG, PNG, atau WEBP.",
        ));
    }
    let payload = trimmed.split_once(";base64,").map(|(_, b)| b).unwrap_or("");
    if payload.len() < 16 {
        return Err(AppError::validation_field(
            field,
            "Data gambar tidak valid atau rusak.",
        ));
    }
    Ok(trimmed.to_string())
}

fn derive_pii_keys(secret: &str) -> ([u8; 32], [u8; 32]) {
    let mut enc_hasher = Sha256::new();
    enc_hasher.update(b"sewaroeng-uupdp-enc-key:");
    enc_hasher.update(secret.as_bytes());
    let enc_key: [u8; 32] = enc_hasher.finalize().into();

    let mut mac_hasher = Sha256::new();
    mac_hasher.update(b"sewaroeng-uupdp-mac-key:");
    mac_hasher.update(secret.as_bytes());
    let mac_key: [u8; 32] = mac_hasher.finalize().into();
    (enc_key, mac_key)
}

pub fn encrypt_sensitive_pii(plaintext: &str, secret_key: &str) -> Result<String, AppError> {
    let (enc_key, mac_key) = derive_pii_keys(secret_key);
    let mut nonce = [0u8; 16];
    OsRng.fill_bytes(&mut nonce);

    let pt_bytes = plaintext.as_bytes();
    let mut cipher = Vec::with_capacity(pt_bytes.len());
    for (idx, &b) in pt_bytes.iter().enumerate() {
        let block_idx = (idx / 32) as u32;
        let offset = idx % 32;
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&enc_key)
            .map_err(|e| AppError::Internal(format!("Keystream error: {e}")))?;
        mac.update(&nonce);
        mac.update(&block_idx.to_be_bytes());
        let block = mac.finalize().into_bytes();
        cipher.push(b ^ block[offset]);
    }

    let mut auth_mac = <HmacSha256 as Mac>::new_from_slice(&mac_key)
        .map_err(|e| AppError::Internal(format!("Auth MAC error: {e}")))?;
    auth_mac.update(&nonce);
    auth_mac.update(&cipher);
    let tag = auth_mac.finalize().into_bytes();

    Ok(format!(
        "enc:v1:{}:{}:{}",
        hex::encode(nonce),
        hex::encode(cipher),
        hex::encode(tag)
    ))
}

pub fn decrypt_sensitive_pii(encoded: &str, secret_key: &str) -> Result<String, AppError> {
    let rest = encoded
        .strip_prefix("enc:v1:")
        .ok_or_else(|| AppError::Internal("Unsupported PII ciphertext version.".to_string()))?;
    let parts: Vec<&str> = rest.split(':').collect();
    if parts.len() != 3 {
        return Err(AppError::Internal("Malformed PII ciphertext.".to_string()));
    }
    let nonce =
        hex::decode(parts[0]).map_err(|_| AppError::Internal("Invalid PII nonce.".to_string()))?;
    let cipher =
        hex::decode(parts[1]).map_err(|_| AppError::Internal("Invalid PII cipher.".to_string()))?;
    let tag =
        hex::decode(parts[2]).map_err(|_| AppError::Internal("Invalid PII tag.".to_string()))?;

    let (enc_key, mac_key) = derive_pii_keys(secret_key);
    let mut auth_mac = <HmacSha256 as Mac>::new_from_slice(&mac_key)
        .map_err(|e| AppError::Internal(format!("Auth MAC error: {e}")))?;
    auth_mac.update(&nonce);
    auth_mac.update(&cipher);
    auth_mac
        .verify_slice(&tag)
        .map_err(|_| AppError::Internal("PII integrity verification failed.".to_string()))?;

    let mut plain = Vec::with_capacity(cipher.len());
    for (idx, &c) in cipher.iter().enumerate() {
        let block_idx = (idx / 32) as u32;
        let offset = idx % 32;
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&enc_key)
            .map_err(|e| AppError::Internal(format!("Keystream error: {e}")))?;
        mac.update(&nonce);
        mac.update(&block_idx.to_be_bytes());
        let block = mac.finalize().into_bytes();
        plain.push(c ^ block[offset]);
    }

    String::from_utf8(plain)
        .map_err(|_| AppError::Internal("Invalid UTF-8 in PII plaintext.".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_roundtrip_and_no_rehash() {
        let hash = hash_password_argon2id("Password123").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        let (valid, needs_rehash) = verify_password("Password123", &hash);
        assert!(valid);
        assert!(!needs_rehash);
        let (invalid, _) = verify_password("WrongPass123", &hash);
        assert!(!invalid);
    }

    #[test]
    fn legacy_php_2y_bcrypt_verifies_and_flags_rehash() {
        let b_hash = bcrypt::hash("password123", 4).unwrap();
        let php_2y = b_hash.replacen("$2b$", "$2y$", 1);
        let (valid, needs_rehash) = verify_password("password123", &php_2y);
        assert!(valid);
        assert!(needs_rehash);
    }

    #[test]
    fn sanctum_token_format_and_sha256_match() {
        let (id, plain, hash) = generate_sanctum_token();
        let parsed = parse_bearer_token(&plain).unwrap();
        assert_eq!(parsed.0, Some(id));
        assert_eq!(parsed.1, hash);
        assert_eq!(hash.len(), 64);
    }

    #[test]
    fn phone_normalizer_handles_indonesian_formats() {
        assert_eq!(normalize_phone("0812-3456-7890"), "+6281234567890");
        assert_eq!(normalize_phone("6281234567890"), "+6281234567890");
        assert!(is_valid_indonesian_phone("+6281234567890"));
        assert!(!is_valid_indonesian_phone("0215551234"));
    }

    #[test]
    fn rate_limiter_blocks_after_max_attempts() {
        let limiter = LoginRateLimiter::new(5, 60);
        for _ in 0..5 {
            assert!(limiter.check_blocked("k").is_none());
            limiter.hit("k");
        }
        assert!(limiter.check_blocked("k").is_some());
        limiter.clear("k");
        assert!(limiter.check_blocked("k").is_none());
    }

    #[test]
    fn pii_encryption_roundtrip_and_tamper_detection() {
        let nik = validate_nik("3201123456780001").unwrap();
        assert_eq!(mask_nik(&nik), "3201********0001");

        let enc = encrypt_sensitive_pii(&nik, "super-secret-pdp-key-32bytes").unwrap();
        assert!(enc.starts_with("enc:v1:"));
        assert!(!enc.contains(&nik));

        let dec = decrypt_sensitive_pii(&enc, "super-secret-pdp-key-32bytes").unwrap();
        assert_eq!(dec, nik);

        // Wrong key or tampered payload fails HMAC verification
        assert!(decrypt_sensitive_pii(&enc, "wrong-key").is_err());
        let tampered = format!("{}00", &enc[..enc.len() - 2]);
        assert!(decrypt_sensitive_pii(&tampered, "super-secret-pdp-key-32bytes").is_err());
    }

    #[test]
    fn nib_validation_respects_required_flag() {
        assert_eq!(validate_nib(None, false).unwrap(), None);
        assert!(validate_nib(None, true).is_err());
        assert!(validate_nib(Some("12345"), false).is_err());
        assert_eq!(
            validate_nib(Some("1234567890123"), true).unwrap(),
            Some("1234567890123".to_string())
        );
    }
}
