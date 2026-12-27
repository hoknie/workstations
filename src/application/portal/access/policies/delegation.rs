use super::super::admin_kind::AdminKind;
use super::super::{Actor, directory::strings};
use crate::portal::access::policies::directory_view::DirectoryView;

use anyhow::{Result, ensure};
use authorization::{Action, BuiltinRole, GrantKey};
use serde_json::Value;

fn can_delegate(actor: &Actor, action: &str) -> bool {
    !action
        .parse::<Action>()
        .is_ok_and(|a| a == Action::All || Action::RESTRICTED.contains(&a))
        && actor.allowed("", "", "", action)
        && actor.rules.iter().all(|r| {
            r.deny.iter().all(|permission| {
                let d = permission.as_ref();
                d != Action::All.as_ref()
                    && d != action
                    && !(d.starts_with("action:") && action.starts_with("action:"))
            })
        })
}

fn may_assign(actor: &Actor, v: &Value) -> bool {
    v.get("grants").is_none_or(|grants| {
        grants.as_array().is_some_and(|rules| {
            rules.iter().all(|r| {
                strings(&r[GrantKey::Deny.as_ref()]).next().is_none()
                    && strings(&r[GrantKey::Allow.as_ref()]).all(|a| can_delegate(actor, a))
            })
        })
    })
}

// A scoped denial cannot be escaped by assigning the affected permission to
// another account. Changes to restrictions and administrative grants require an owner.
pub(in crate::portal::access) async fn authorize(
    directory: DirectoryView<'_>,
    actor: &Actor,
    entry: &Value,
) -> Result<()> {
    ensure!(
        entry["account"].is_null() || entry["id"] == entry["account"],
        "owner required for named accounts"
    );
    let roles = directory.list(AdminKind::Roles).await?;
    let role_ok = |id: &str| {
        let Ok(role) = id.parse::<BuiltinRole>() else {
            return roles.iter().any(|v| v["id"] == id && may_assign(actor, v));
        };
        role.grants()
            .iter()
            .all(|a| can_delegate(actor, a.as_ref()))
    };
    let eligible = |v: &Value| may_assign(actor, v) && strings(&v["roles"]).all(role_ok);
    ensure!(eligible(entry), "owner required");
    let groups = directory.list(AdminKind::Groups).await?;
    for id in strings(&entry["groups"]) {
        ensure!(
            groups.iter().any(|g| g["id"] == id && eligible(g)),
            "owner required"
        );
    }
    Ok(())
}
