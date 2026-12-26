use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};

pub(super) struct Cipher(LessSafeKey);
impl Cipher {
    pub fn generate() -> Result<String> {
        let mut bytes = [0; 32];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("key generation failed"))?;
        Ok(STANDARD.encode(bytes))
    }
    pub fn new(key: &str) -> Result<Self> {
        let raw = STANDARD.decode(key.trim())?;
        Ok(Self(LessSafeKey::new(
            UnboundKey::new(&AES_256_GCM, &raw)
                .map_err(|_| anyhow::anyhow!("expected a 32-byte portal key"))?,
        )))
    }
    pub fn seal(&self, name: &str, plain: &[u8]) -> Result<String> {
        let mut nonce = [0; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| anyhow::anyhow!("nonce generation failed"))?;
        let mut buf = plain.to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(name.as_bytes()),
                &mut buf,
            )
            .map_err(|_| anyhow::anyhow!("encryption failed"))?;
        let mut bytes = nonce.to_vec();
        bytes.extend(buf);
        Ok(STANDARD.encode(bytes))
    }
    pub fn open(&self, name: &str, data: &str) -> Result<Vec<u8>> {
        let mut bytes = STANDARD.decode(data)?;
        ensure!(bytes.len() >= 28, "truncated encrypted record");
        let (nonce, body) = bytes.split_at_mut(12);
        let nonce = Nonce::try_assume_unique_for_key(nonce)
            .map_err(|_| anyhow::anyhow!("invalid nonce"))?;
        Ok(self
            .0
            .open_in_place(nonce, Aad::from(name.as_bytes()), body)
            .map_err(|_| {
                anyhow::anyhow!(
                    "portal authentication failed: check master key and record integrity"
                )
            })?
            .to_vec())
    }
}
