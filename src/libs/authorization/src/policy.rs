use crate::{Action, Decision, GrantKey};
use serde_json::Value;

fn matches_selector(rule: &Value, key: GrantKey, value: &str) -> bool {
    rule.get(key.as_ref())
        .is_none_or(|pattern| pattern == "*" || pattern == value)
}

fn applies(rule: &Value, workspace: &str, profile: &str, resource: &str) -> bool {
    matches_selector(rule, GrantKey::Workspace, workspace)
        && matches_selector(rule, GrantKey::Profile, profile)
        && matches_selector(rule, GrantKey::Resource, resource)
}

fn includes(actions: &Value, action: &str) -> bool {
    actions.as_array().is_some_and(|values| {
        values.iter().filter_map(Value::as_str).any(|id| {
            id == action
                || id
                    .parse::<Action>()
                    .is_ok_and(|permission| permission.covers(action))
        })
    })
}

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
    rules: &[Value],
    workspace: &str,
    profile: &str,
    resource: &str,
    action: &str,
) -> Decision {
    let mut result = Decision::default();
    for rule in rules
        .iter()
        .filter(|r| applies(r, workspace, profile, resource))
    {
        let source = rule["source"].as_str().unwrap_or("policy");
        if includes(&rule[GrantKey::Allow.as_ref()], action) {
            result.allowed_by.push(source.into());
        }
        if includes(&rule[GrantKey::Deny.as_ref()], action) {
            result.denied_by.push(source.into());
        }
    }
    result
}

// A workspace can be discoverable while only one of its services is readable.
// Caller still needs to check every concrete resource before projecting status.
pub fn visible(rules: &[Value], workspace: &str) -> bool {
    rules.iter().any(|r| {
        matches_selector(r, GrantKey::Workspace, workspace)
            && includes(&r[GrantKey::Allow.as_ref()], Action::View.as_ref())
            && decide(
                rules,
                workspace,
                r[GrantKey::Profile.as_ref()].as_str().unwrap_or(""),
                r[GrantKey::Resource.as_ref()].as_str().unwrap_or(""),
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
        ];
        assert!(visible(&rules, "a"));
        assert!(!visible(&rules, "b"));
        assert!(!decide(&rules, "a", "dev", "", "view").allowed());
        assert!(!decide(&rules, "a", "prod", "api", "view").allowed());
        assert!(!decide(&rules, "a", "dev", "i:api", "view").allowed());
        assert!(decide(&rules, "a", "dev", "api", "action:build").allowed());
        assert!(!decide(&rules, "a", "dev", "api", "action:reset").allowed());
        let d = decide(&rules, "a", "dev", "api", "restart");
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
