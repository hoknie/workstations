use infrastructure::storage::server::Grants;
pub struct TokenOptions<'a> {
    pub name: Option<&'a str>,
    pub grants: Option<Grants>,
    pub ttl_seconds: Option<u64>,
}

use super::ServerAction;
use anyhow::{Result, ensure};
use workspaces::Diagnostic;
impl TokenOptions<'_> {
    pub(super) fn expires_at(&self, task: ServerAction, time: u64) -> Result<Option<u64>> {
        let Some(ttl) = self.ttl_seconds else {
            return Ok(None);
        };
        ensure!(
            matches!(task, ServerAction::Generate | ServerAction::Issue)
                && (1..=31_536_000).contains(&ttl),
            Diagnostic::invalid_admin_request()
        );
        Ok(Some(
            time.checked_add(ttl)
                .ok_or_else(Diagnostic::invalid_admin_request)?,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifetime_only_applies_to_token_creation() {
        let mut options = TokenOptions {
            name: None,
            grants: None,
            ttl_seconds: Some(10),
        };
        assert!(options.expires_at(ServerAction::Status, 5).is_err());
        assert!(options.expires_at(ServerAction::Issue, u64::MAX).is_err());
        assert_eq!(
            options.expires_at(ServerAction::Generate, 5).unwrap(),
            Some(15)
        );
        options.ttl_seconds = None;
        assert_eq!(options.expires_at(ServerAction::Status, 5).unwrap(), None);
    }
}
