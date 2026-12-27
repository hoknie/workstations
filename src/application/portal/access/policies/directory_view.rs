#[derive(Clone, Copy)]
pub(in crate::portal::access) struct DirectoryView<'a> {
    pub portal: &'a crate::portal::Portal,
    pub settings: &'a serde_json::Value,
}

use super::directory::{configured, key};
use crate::portal::access::AdminKind;
use anyhow::Result;
use authorization::BuiltinRole;
use serde_json::{Value, json};
use strum::VariantArray;
impl DirectoryView<'_> {
    pub(super) async fn list(self, kind: AdminKind) -> Result<Vec<Value>> {
        let mut entries = self.portal.db.list(kind).await?;
        if matches!(
            kind,
            AdminKind::Users | AdminKind::Groups | AdminKind::Roles
        ) {
            entries.retain(|r| {
                configured(self.settings, kind, r["id"].as_str().unwrap_or_default()).is_none()
            });
            for mut row in self.settings[kind.as_ref()]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
            {
                key(&row)?;
                row["source"] = json!("yaml");
                entries.push(row);
            }
        }
        if kind == AdminKind::Roles {
            for id in BuiltinRole::VARIANTS {
                entries.push(
                    json!({"id":id,"name":id,"grants":[{"allow":id.grants()}],"source":"builtin"}),
                );
            }
        }
        Ok(entries)
    }
}
