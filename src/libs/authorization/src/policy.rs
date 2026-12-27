use crate::AuthorizationTarget;
use crate::{Action, Decision, GrantKey};
use serde_json::Value;

use crate::AuthorizationRule;
pub fn valid_grants(grants: &Value) -> bool {
    grants.as_array().is_some_and(|rules| {
        rules.iter().all(|rule| {
            let Some(fields) = rule.as_object() else {
                return false;
            };
            let mut has_effect = false;
            for (key, value) in fields {
                match key.parse::<GrantKey>() {
                    Ok(GrantKey::Workspace | GrantKey::Profile | GrantKey::Resource) => {
                        if value.as_str().is_none_or(str::is_empty) {
                            return false;
                        }
                    }
                    Ok(GrantKey::Allow | GrantKey::Deny) => {
                        has_effect = true;
                        if !value.as_array().is_some_and(|actions| {
                            actions
                                .iter()
                                .all(|a| a.as_str().is_some_and(Action::valid))
                        }) {
                            return false;
                        }
                    }
                    Err(_) => return false,
                }
            }
            has_effect
        })
    })
}

pub fn decide(
    rules: &[AuthorizationRule],
    target: AuthorizationTarget<'_>,
    action: &str,
) -> Decision {
    let mut result = Decision::default();
    for rule in rules.iter().filter(|rule| rule.applies(target)) {
        if rule.allow.iter().any(|grant| grant.covers(action)) {
            result.allowed_by.push(rule.source.clone());
        }
        if rule.deny.iter().any(|grant| grant.covers(action)) {
            result.denied_by.push(rule.source.clone());
        }
    }
    result
}

// Discoverability requires a separate check for every resource in the projection.
pub fn visible(rules: &[AuthorizationRule], workspace: &str) -> bool {
    rules.iter().any(|rule| {
        rule.matches_workspace(workspace)
            && rule
                .allow
                .iter()
                .any(|permission| permission.covers(Action::View.as_ref()))
            && decide(
                rules,
                AuthorizationTarget {
                    workspace,
                    profile: rule.profile.as_deref().unwrap_or(""),
                    resource: rule.resource.as_deref().unwrap_or(""),
                },
                Action::View.as_ref(),
            )
            .allowed()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn inherited_denials_win_and_scopes_cannot_expand() {
        let rules = [
            json!({"allow":["view","restart","action:*"],"workspace":"a","profile":"dev","resource":"api"}),
            json!({"deny":["action:reset","restart"],"source":"yaml"}),
        ].map(|value|AuthorizationRule::decode(&value).unwrap());
        assert!(visible(&rules, "a"));
        assert!(!visible(&rules, "b"));
        assert!(
            !decide(
                &rules,
                AuthorizationTarget {
                    workspace: "a",
                    profile: "dev",
                    resource: ""
                },
                "view"
            )
            .allowed()
        );
        assert!(
            !decide(
                &rules,
                AuthorizationTarget {
                    workspace: "a",
                    profile: "prod",
                    resource: "api"
                },
                "view"
            )
            .allowed()
        );
        assert!(
            !decide(
                &rules,
                AuthorizationTarget {
                    workspace: "a",
                    profile: "dev",
                    resource: "i:api"
                },
                "view"
            )
            .allowed()
        );
        assert!(
            decide(
                &rules,
                AuthorizationTarget {
                    workspace: "a",
                    profile: "dev",
                    resource: "api"
                },
                "action:build"
            )
            .allowed()
        );
        assert!(
            !decide(
                &rules,
                AuthorizationTarget {
                    workspace: "a",
                    profile: "dev",
                    resource: "api"
                },
                "action:reset"
            )
            .allowed()
        );
        let d = decide(
            &rules,
            AuthorizationTarget {
                workspace: "a",
                profile: "dev",
                resource: "api",
            },
            "restart",
        );
        assert!(!d.allowed());
        assert_eq!(d.denied_by, ["yaml"]);
    }
    #[test]
    fn role_and_action_ids_match_the_wire_format() {
        use crate::BuiltinRole;
        use strum::VariantArray;
        assert_eq!(
            json!(BuiltinRole::VARIANTS),
            json!([
                "owner",
                "admin",
                "operator",
                "developer",
                "viewer",
                "auditor"
            ])
        );
        assert_eq!(BuiltinRole::Owner.grants(), &[Action::All]);
        assert!(!BuiltinRole::Admin.grants().contains(&Action::Reveal));
        assert!(!BuiltinRole::Admin.grants().contains(&Action::ConfigEdit));
        for action in Action::VARIANTS {
            assert_eq!(action.as_ref().parse::<Action>(), Ok(*action));
            assert_eq!(json!(action), action.as_ref());
        }
        assert_eq!(
            json!([Action::ForceStop, Action::NamedActions, Action::All]),
            json!(["force_stop", "action:*", "*"])
        );
        assert!(!Action::assignable().contains(&Action::All));
        assert!(valid_grants(
            &json!([{"allow":["action:build","action:*"]}])
        ));
        for invalid in ["action:", "forceStop", "unknown"] {
            assert!(!valid_grants(&json!([{"allow":[invalid]}])));
        }
    }

    #[test]
    fn unknown_fields_do_not_silently_widen_grants() {
        assert!(!valid_grants(&json!([{"resouce":"api","allow":["view"]}])));
        assert!(valid_grants(
            &json!([{"resource":"api","allow":["view"],"deny":["logs"]}])
        ));
    }
}
