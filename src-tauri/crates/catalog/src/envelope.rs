use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};

pub const ROOT: usize = 16 << 20;
pub const DESCRIPTOR: usize = 1 << 20;
pub const PAGE: usize = 8 << 20;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope {
    pub kind: String,
    pub key_id: String,
    pub payload: String,
    pub signature: String,
}
pub fn public_key(encoded: &str) -> Result<VerifyingKey> {
    let bytes: [u8; 32] = STANDARD
        .decode(encoded)
        .map_err(|_| Invalid)?
        .try_into()
        .map_err(|_| Invalid)?;
    let key = VerifyingKey::from_bytes(&bytes).map_err(|_| Invalid)?;
    check(!key.is_weak())?;
    Ok(key)
}
impl Envelope {
    pub fn authenticate(&self, kind: &str, key: &VerifyingKey, limit: usize) -> Result<Vec<u8>> {
        check(
            self.kind == kind
                && self.payload.len() <= limit.div_ceil(3) * 4
                && self.signature.len() == 88,
        )?;
        let bytes = STANDARD.decode(&self.payload).map_err(|_| Invalid)?;
        check(bytes.len() <= limit)?;
        let sig = Signature::from_slice(&STANDARD.decode(&self.signature).map_err(|_| Invalid)?)
            .map_err(|_| Invalid)?;
        let msg = [kind.as_bytes(), &[0], &bytes].concat();
        key.verify_strict(&msg, &sig).map_err(|_| Invalid)?;
        Ok(bytes)
    }
}
