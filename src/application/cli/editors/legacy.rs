use anyhow::{Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
// Only upgrade an exact bundled extension with the same binary and workspace.
pub(super) fn previous_extension(old: &str, current: &str) -> bool {
    let Some((_, body)) = old.split_once("const { execFile }") else {
        return false;
    };
    let Some((header, _)) = current.split_once("const { execFile }") else {
        return false;
    };
    old.starts_with(header)
        && digest(body) == "710bb00b2e86f3af893301d33f34f93dbaebc2386c78881793958607bdc320f0"
}

pub(super) const OLD_WATCHER: &str =
    "c2db215b611d5ec62b6bd6bec084badc230a3802712195de14ed1ac9cf367fde";
pub(super) const WATCHER: &str = "0e6cef9b67ad74338162c0d7733ebcc4a83279ca8aa52290e0859138465dd779";
pub(super) const EXTENSION: &str =
    "868d31a9373459d7b1b6f904a7ebf6a2f070f02a91f92c88b9e213ab60cce26c";
pub(super) fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw))
}
pub(super) fn old_digest(path: &Path, hash: &str) -> bool {
    !path.is_symlink() && fs::read_to_string(path).is_ok_and(|s| digest(&s) == hash)
}

pub(in crate::cli) fn known_schema(raw: Option<&str>, base: &Value) -> Result<Option<Value>> {
    let Some(raw) = raw else { return Ok(None) };
    let old: Value = serde_json::from_str(raw)?;
    if &old == base {
        return Ok(None);
    }
    ensure!(
        matches!(
            digest(raw).as_str(),
            "f67ebbbfa9010d46d09259240fae1ad2b3641b286dfa777882977f8b04bf4206"
                | "29d11544b049051722a7a7b7da4e85ec286738796b7e8f3643a9e63d0524a17b"
                | "35d50d96dbfe482ff6c89508c5987215ea1d03a33f8946e9ddf55b503859adeb"
                | "87cec95c0a207344e1109654c48236306b433c368c8a9bc7dd3dadbc4ec3bbde"
                | "4b89c310c5622f95f1d202c6cd5155ee59032abbd8a0f2216c2fff58c58cb27b"
        ),
        "Existing file differs: workspace.schema.json"
    );
    Ok(Some(old))
}
pub(super) fn legacy_generator(bytes: &[u8], literal: &str) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let normalized = text.replacen(
        &format!("MAIN = ROOT + {literal}\n"),
        "MAIN = ROOT + 'workspace.yaml'\n",
        1,
    );
    matches!(
        format!("{:x}", Sha256::digest(normalized)).as_str(),
        "6eaad864baa3f229858ff28663b9b3a627a59cdf84a1f807d0e8174958fba256"
            | "459aaac28ed48736c80309016f1bc3b87bc28b61d66e53023b020ad31b3ca786"
            | "af3f11b1c73f562f7ac53488f72664c50e38c8d912798d8e893f4becf06351f5"
            | "62aa662a6d6be183c8d7956817bb6f3185ef03f787b0e674a29c6c39acf97657"
    )
}
