use std::path::Path;

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use sha2::Sha256;

use crate::paths;

type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

const MAGIC: &[u8; 8] = b"Salted__";
// Defaults of `openssl enc -pbkdf2`: 10000 rounds of HMAC-SHA256, key and iv from one derivation.
const ROUNDS: u32 = 10_000;

pub fn encrypt(plaintext: &[u8], password: &[u8]) -> Result<String> {
    let mut salt = [0u8; 8];
    getrandom::getrandom(&mut salt).map_err(|err| anyhow!("random salt: {err}"))?;
    let (key, iv) = derive(password, &salt);
    let body =
        Aes256CbcEnc::new(&key.into(), &iv.into()).encrypt_padded_vec_mut::<Pkcs7>(plaintext);
    let mut raw = Vec::with_capacity(16 + body.len());
    raw.extend_from_slice(MAGIC);
    raw.extend_from_slice(&salt);
    raw.extend_from_slice(&body);
    Ok(BASE64.encode(raw))
}

pub fn decrypt(ciphertext_base64: &str, password: &[u8]) -> Result<Vec<u8>> {
    let raw = BASE64
        .decode(ciphertext_base64.trim())
        .context("ciphertext is not valid base64")?;
    if raw.len() < 16 || &raw[..8] != MAGIC {
        bail!("ciphertext lacks the openssl Salted__ header");
    }
    let mut salt = [0u8; 8];
    salt.copy_from_slice(&raw[8..16]);
    decrypt_body(&raw[16..], &salt, password)
}

fn decrypt_body(body: &[u8], salt: &[u8; 8], password: &[u8]) -> Result<Vec<u8>> {
    let (key, iv) = derive(password, salt);
    Aes256CbcDec::new(&key.into(), &iv.into())
        .decrypt_padded_vec_mut::<Pkcs7>(body)
        .map_err(|_| anyhow!("decryption failed: wrong vault key or corrupt ciphertext"))
}

fn derive(password: &[u8], salt: &[u8; 8]) -> ([u8; 32], [u8; 16]) {
    let mut derived = [0u8; 48];
    pbkdf2::pbkdf2_hmac::<Sha256>(password, salt, ROUNDS, &mut derived);
    let mut key = [0u8; 32];
    let mut iv = [0u8; 16];
    key.copy_from_slice(&derived[..32]);
    iv.copy_from_slice(&derived[32..]);
    (key, iv)
}

/// `openssl -pass file:` uses only the first line of the file, without its line break.
pub fn read_password(path: &Path) -> Result<Vec<u8>> {
    let bytes =
        std::fs::read(path).with_context(|| format!("cannot read vault key {}", path.display()))?;
    let first_line = bytes.split(|byte| *byte == b'\n').next().unwrap_or(&[]);
    let first_line = first_line.strip_suffix(b"\r").unwrap_or(first_line);
    if first_line.is_empty() {
        bail!("vault key {} is empty", path.display());
    }
    Ok(first_line.to_vec())
}

fn vault_password() -> Result<Vec<u8>> {
    read_password(&paths::vault_key_file()?)
}

pub fn encrypt_with_vault(plaintext: &str) -> Result<String> {
    encrypt(plaintext.as_bytes(), &vault_password()?)
}

pub fn decrypt_with_vault(ciphertext_base64: &str) -> Result<String> {
    String::from_utf8(decrypt(ciphertext_base64, &vault_password()?)?)
        .context("decrypted value is not UTF-8")
}

/// apiKeyHelper entry point: Claude Code exports the active profile's env, including SWITCH_TOKEN_ENC.
pub fn print_key() -> Result<()> {
    let ciphertext = std::env::var(crate::profile::TOKEN_ENC).map_err(|_| {
        anyhow!(
            "{} is not set; is a profile active?",
            crate::profile::TOKEN_ENC
        )
    })?;
    print!("{}", decrypt_with_vault(&ciphertext)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // printf %s 'hello switch' | openssl enc -aes-256-cbc -pbkdf2 -base64 -A -pass pass:test-password
    const OPENSSL_OUTPUT: &str = "U2FsdGVkX1+H6XHwm4SR9liyKT4Pi9dKE6w5sr0sg7Q=";
    // Same command with -S 0102030405060708; openssl then writes the body without the header.
    const OPENSSL_BODY_FIXED_SALT: &str = "q3eHdmMQ6twxEM96uk9JCg==";

    #[test]
    fn decrypts_openssl_output() {
        assert_eq!(
            decrypt(OPENSSL_OUTPUT, b"test-password").unwrap(),
            b"hello switch"
        );
    }

    #[test]
    fn derives_the_same_key_and_iv_as_openssl() {
        let body = BASE64.decode(OPENSSL_BODY_FIXED_SALT).unwrap();
        let salt = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(
            decrypt_body(&body, &salt, b"test-password").unwrap(),
            b"hello switch"
        );
    }

    #[test]
    fn round_trip_keeps_the_openssl_layout() {
        let ciphertext = encrypt(b"sk-example", b"pw").unwrap();
        assert!(BASE64.decode(&ciphertext).unwrap().starts_with(MAGIC));
        assert_eq!(decrypt(&ciphertext, b"pw").unwrap(), b"sk-example");
    }

    #[test]
    fn wrong_password_is_an_error() {
        assert!(decrypt(OPENSSL_OUTPUT, b"other").is_err());
    }

    #[test]
    fn password_is_the_first_line_without_its_line_break() {
        let dir = tempfile::tempdir().unwrap();
        let key_file = dir.path().join("master.key");
        std::fs::write(&key_file, "first-line\r\nsecond\n").unwrap();
        assert_eq!(read_password(&key_file).unwrap(), b"first-line");
    }
}
