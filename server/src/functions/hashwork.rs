use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier},
};
use sha2::{Digest, Sha256};

pub fn hash_pass(pass: &str) -> Result<String, String> {
    let params = Params::new(65536, 3, 1, None).map_err(|e| e.to_string())?;

    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    argon
        .hash_password(pass.as_bytes())
        .map_err(|e| e.to_string())
        .map(|h| h.to_string())
}

pub fn verify_pass(pass: &str, dbhash: &str) -> bool {
    match argon2::PasswordHash::new(dbhash) {
        Ok(parsed_hash) => Argon2::default()
            .verify_password(pass.as_bytes(), &parsed_hash)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn sha256_hex(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())
}
