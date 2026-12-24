use jsonschema::{
    JsonType, ValidationError,
    error::{TypeKind, ValidationErrorKind as Kind},
};
use serde_json::Value;

pub(super) fn describe<'a>(
    errors: impl Iterator<Item = ValidationError<'a>>,
    source: &crate::source::Source,
) -> Vec<String> {
    let mut messages = Vec::new();
    for error in errors {
        collect(&error, &mut |path, reason| {
            let location = source.lookup(path);
            messages.push(format!("{location}: {path}: {reason}"));
        });
    }
    messages
}

fn expected(kind: &TypeKind) -> String {
    match kind {
        TypeKind::Single(value) => value.to_string(),
        TypeKind::Multiple(values) => values
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(" or "),
    }
}

fn wrong_type(error: &ValidationError, types: &str) -> String {
    let actual = JsonType::from(error.instance().as_ref());
    let mut message = format!("expected {types}, got {actual}");
    if error.instance_path().as_str().ends_with("/links") {
        message.push_str(". Use links for resource IDs and urls for web addresses.");
    }
    message
}

// Ignore alternatives rejected by the type of this node, not by a nested field.
// For example, a services map cannot be the string form of an !include.
fn alternatives(
    error: &ValidationError,
    branches: &[Vec<ValidationError>],
    report: &mut dyn FnMut(&str, String),
) {
    let path = error.instance_path();
    let mut types = Vec::new();
    let mut matching = Vec::new();
    for branch in branches {
        let mismatch = branch.iter().find_map(|e| match e.kind() {
            Kind::Type { kind } if e.instance_path() == path => Some(expected(kind)),
            _ => None,
        });
        if let Some(kind) = mismatch {
            types.push(kind);
        } else {
            matching.push(branch);
        }
    }
    if matching.is_empty() {
        report(path.as_str(), wrong_type(error, &types.join(" or ")));
        return;
    }
    // Alternatives that require different keys are choices, not separate failures.
    if matching.len() > 1 {
        let keys: Option<Vec<_>> = matching
            .iter()
            .map(|branch| match branch.as_slice() {
                [e] if e.instance_path() == path => match e.kind() {
                    Kind::Required { property } => property.as_str(),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        if let Some(keys) = keys {
            let count = if matches!(error.kind(), Kind::AnyOf { .. }) {
                "at least one"
            } else {
                "exactly one"
            };
            report(
                path.as_str(),
                format!("expected {count} of {}", keys.join(", ")),
            );
            return;
        }
    }
    for branch in matching {
        for cause in branch {
            collect(cause, report);
        }
    }
}

// Successful alternatives have no child errors. Recover the mutually exclusive
// keys from the schema, following local references in the validator's path.
fn conflicting_keys(error: &ValidationError) -> Option<String> {
    let root = &*crate::settings::SCHEMA;
    let mut node = root;
    for (i, part) in error.schema_path().as_str().split("/$ref").enumerate() {
        if i > 0 {
            node = root.pointer(node["$ref"].as_str()?.strip_prefix('#')?)?;
        }
        node = node.pointer(part)?;
    }
    let keys = node
        .as_array()?
        .iter()
        .filter_map(|branch| branch["required"][0].as_str())
        .filter(|key| error.instance().get(key).is_some())
        .collect::<Vec<_>>();
    (keys.len() > 1).then(|| format!("choose only one of {}", keys.join(", ")))
}

fn field(path: &str, name: &str) -> String {
    let key = name.replace('~', "~0").replace('/', "~1");
    format!("{path}/{}", key.escape_debug())
}

fn collect(error: &ValidationError, report: &mut dyn FnMut(&str, String)) {
    let path = error.instance_path().as_str();
    let reason = match error.kind() {
        Kind::OneOfNotValid { context } | Kind::AnyOf { context } => {
            return alternatives(error, context, report);
        }
        Kind::AdditionalProperties { unexpected } => {
            for key in unexpected {
                report(&field(path, key), "unknown field".into());
            }
            return;
        }
        Kind::Required {
            property: Value::String(key),
        } => {
            report(&field(path, key), "missing required field".into());
            return;
        }
        Kind::Type { kind } => wrong_type(error, &expected(kind)),
        Kind::Enum { options } => format!("expected one of {options}"),
        Kind::Constant { expected_value } => format!("expected {expected_value}"),
        Kind::Minimum { limit } => format!("must be at least {limit}"),
        Kind::Maximum { limit } => format!("must be at most {limit}"),
        Kind::UniqueItems => "duplicate list items are not allowed".into(),
        Kind::Pattern { pattern } if pattern == r"\S" => "must not be blank".into(),
        Kind::PropertyNames { error } => {
            let name = error.instance().as_str().unwrap_or_default();
            report(
                &field(path, name),
                format!("invalid field name ({})", error.masked()),
            );
            return;
        }
        Kind::Not { schema } if schema["required"].is_array() => {
            format!("fields {} cannot be used together", schema["required"])
        }
        Kind::OneOfMultipleValid { .. } => conflicting_keys(error)
            .unwrap_or_else(|| "multiple mutually exclusive options are set".into()),
        // Never print the instance. A rejected subtree can contain credentials.
        _ => error.masked().to_string(),
    };
    let path = if path.is_empty() { "/" } else { path };
    report(path, reason);
}
