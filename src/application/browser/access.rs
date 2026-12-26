use anyhow::{Result, ensure};
use infrastructure::portal::private_write;
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub(crate) struct BrowserAccess {
    pub(super) origin: String,
    pub(super) token: String,
    file: PathBuf,
    code: Option<(String, Instant, u8)>,
    challenges: HashMap<String, Instant>,
}

impl BrowserAccess {
    pub fn new(file: PathBuf, origin: String, token: String) -> Self {
        Self {
            file,
            origin,
            token,
            code: None,
            challenges: HashMap::new(),
        }
    }

    pub fn issue(&mut self) -> String {
        let code = Uuid::new_v4().simple().to_string()[..12].to_uppercase();
        self.code = Some((code.clone(), Instant::now() + Duration::from_secs(120), 5));
        code
    }

    fn keys(&self) -> Result<Vec<String>> {
        match std::fs::read(&self.file) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) fn pair(&mut self, code: &str, key: &str) -> Result<()> {
        let Some((expected, until, attempts)) = self.code.take() else {
            anyhow::bail!("no pairing request")
        };
        ensure!(Instant::now() < until, "expired");
        if !bool::from(code.as_bytes().ct_eq(expected.as_bytes())) {
            if attempts > 1 {
                self.code = Some((expected, until, attempts - 1));
            }
            anyhow::bail!("invalid code")
        }
        let mut keys = self.keys()?;
        keys.retain(|k| k != key);
        keys.truncate(31);
        keys.insert(0, key.into());
        private_write(&self.file, &serde_json::to_vec(&keys)?)
    }

    pub(super) fn challenge(&mut self) -> Result<String> {
        let now = Instant::now();
        self.challenges.retain(|_, until| *until > now);
        ensure!(self.challenges.len() < 128, "too many challenges");
        let nonce = format!("workstation:{}:{}", self.origin, Uuid::new_v4());
        self.challenges
            .insert(nonce.clone(), now + Duration::from_secs(30));
        Ok(nonce)
    }

    pub(super) fn verify(&mut self, nonce: &str, key: &[u8], signature: &[u8]) -> bool {
        self.challenges
            .remove(nonce)
            .is_some_and(|until| until > Instant::now())
            && UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key)
                .verify(nonce.as_bytes(), signature)
                .is_ok()
    }

    pub(super) fn trusted(&self, key: &str) -> bool {
        self.keys().is_ok_and(|keys| keys.iter().any(|k| k == key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
    };

    #[test]
    fn browser_challenges_and_codes_are_bounded_and_single_use() {
        let file = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let mut access =
            BrowserAccess::new(file.clone(), "http://127.0.0.1:7310".into(), String::new());
        let code = access.issue();
        for _ in 0..5 {
            assert!(access.pair("wrong", "x").is_err());
        }
        assert!(access.pair(&code, "x").is_err());
        let code = access.issue();
        access.code.as_mut().unwrap().1 = Instant::now();
        assert!(access.pair(&code, "x").is_err());
        let code = access.issue();
        access.pair(&code, "x").unwrap();
        assert!(access.trusted("x"));
        assert!(access.pair(&code, "y").is_err());
        assert!(!access.trusted("y"));
        std::fs::remove_file(file).unwrap();

        let rng = SystemRandom::new();
        let alg = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let private = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(alg, private.as_ref(), &rng).unwrap();
        let key = pair.public_key().as_ref();
        let challenge = access.challenge().unwrap();
        let signature = pair.sign(&rng, challenge.as_bytes()).unwrap();
        assert!(access.verify(&challenge, key, signature.as_ref()));
        assert!(!access.verify(&challenge, key, signature.as_ref()));
        let another = access.challenge().unwrap();
        assert!(!access.verify(&another, key, signature.as_ref()));
    }
}
