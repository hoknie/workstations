pub(in crate::cli) use super::legacy::known_schema;
use super::legacy::*;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{fs, path::Path};

use super::super::{
    auto_complete::Ide,
    include_files::{read, write},
};
const INCLUDE: &str = "#/definitions/includePath";

// Traverse data positions only. Constraints such as if/then and not describe
// the expanded object; they are not independent include locations.
fn accepts_type(node: &Value, root: &Value, kind: &str) -> bool {
    if node["type"] == kind {
        return true;
    }
    if let Some(reference) = node["$ref"].as_str().and_then(|r| r.strip_prefix('#')) {
        return root
            .pointer(reference)
            .is_some_and(|target| accepts_type(target, root, kind));
    }
    ["allOf", "anyOf", "oneOf"].iter().any(|key| {
        node[key]
            .as_array()
            .is_some_and(|branches| branches.iter().any(|b| accepts_type(b, root, kind)))
    })
}

fn add_includes(node: &mut Value, root: &Value, position: bool) {
    let Some(fields) = node.as_object_mut() else {
        return;
    };
    for (key, child) in fields {
        match key.as_str() {
            "properties" | "definitions" => {
                if let Some(map) = child.as_object_mut() {
                    for value in map.values_mut() {
                        add_includes(value, root, key == "properties");
                    }
                }
            }
            "items" | "additionalProperties" => add_includes(child, root, true),
            "allOf" | "oneOf" | "anyOf" => {
                if let Some(branches) = child.as_array_mut() {
                    for branch in branches {
                        add_includes(branch, root, false);
                    }
                }
            }
            _ => {}
        }
    }
    if node["type"] == "object" && node["additionalProperties"].is_object() {
        add_merge(node);
    }
    if position
        && node["oneOf"][0]["$ref"] != INCLUDE
        && (accepts_type(node, root, "object") || accepts_type(node, root, "array"))
    {
        // JetBrains applies HTML injection from anyOf even to ordinary strings
        // like "i:kafka". Select the link branch only for relative YAML paths.
        *node = if accepts_type(node, root, "string") {
            json!({
                "if": {"type": "string", "pattern": "^[^/:][^:]*[.]ya?ml$"},
                "then": {"$ref": INCLUDE},
                "else": node.take()
            })
        } else {
            json!({"anyOf": [{"$ref": INCLUDE}, node.take()]})
        };
    }
}

// A merge file supplies a partial mapping, not a single additional property.
// Required fields can come from either side. ws config check validates the result.
fn add_merge(node: &mut Value) {
    let mut partial = json!({"type":"object"});
    for key in ["properties", "additionalProperties", "propertyNames"] {
        if let Some(value) = node.get(key) {
            partial[key] = value.clone();
        }
    }
    if let Some(names) = node.get_mut("propertyNames") {
        *names = json!({"anyOf":[{"const":"<<"}, names.take()]});
    }
    node["properties"]["<<"] = json!({"anyOf":[{"$ref": INCLUDE}, partial]});
}

pub(in crate::cli) fn editor_schema() -> Result<String> {
    let base: Value =
        serde_json::from_str(include_str!("../../../../assets/workspace.schema.json"))?;
    let mut editor = base.clone();
    add_includes(&mut editor, &base, false);
    for name in ["resource", "env"] {
        add_merge(&mut editor["definitions"][name]);
    }
    for name in ["local", "compose"] {
        let control = &mut editor["definitions"][name];
        add_merge(control);
        let fields = control.as_object_mut().unwrap();
        let required = fields.remove("required").unwrap();
        let rules = fields.remove("allOf").unwrap();
        control["if"] = json!({"not":{"required":["<<"]}});
        control["then"] = json!({"required":required,"allOf":rules});
    }
    Ok(serde_json::to_string_pretty(&editor)? + "\n")
}

pub(in crate::cli) fn watch_command(binary: &str, name: &str) -> String {
    format!(
        "{} config sync --watch -c {}",
        infrastructure::ssh::quote(binary),
        infrastructure::ssh::quote(name)
    )
}

pub(in crate::cli) fn install_assets(ide: Ide, workspace: &Path) -> Result<()> {
    let root = workspace.parent().context("Missing workspace directory")?;
    let name = workspace
        .file_name()
        .and_then(|v| v.to_str())
        .context("Invalid workspace filename")?;
    let exe = std::env::current_exe()?;
    let binary = exe.to_str().context("Invalid executable path")?;
    let xml = |v: &str| {
        v.replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let watcher = include_str!("../../../../assets/jetbrains/watcherTasks.xml")
        .replace("@WS@", &xml(binary))
        .replace("@CONFIG@", &xml(name));
    let command = watch_command(binary, name);
    let startup = include_str!("../../../../assets/jetbrains/schemaWatch.xml")
        .replace("@COMMAND@", &xml(&command));
    let extension = include_str!("../../../../assets/vscode/extension.js")
        .replace(
            "const cli = 'ws';",
            &format!("const cli = {};", json!(binary)),
        )
        .replace(
            "const config = 'workspace.yaml';",
            &format!("const config = {};", json!(name)),
        );
    let dir = root.join(".schemas");
    ensure!(!dir.is_symlink(), "Refusing symlink: {}", dir.display());
    let legacy = dir.join("sync_includes.rb");
    let old_script = read(&legacy)?;
    let literal = format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'"));
    let remove = old_script
        .as_ref()
        .is_some_and(|s| legacy_generator(s.as_bytes(), &literal));
    let mut assets = Vec::new();
    let jb = ".idea/watcherTasks.xml";
    let js = ".vscode/extensions/workstations-includes/extension.js";
    let jetbrains = matches!(ide, Ide::Jetbrains)
        || old_digest(&root.join(jb), WATCHER)
        || old_digest(&root.join(jb), OLD_WATCHER);
    if jetbrains {
        assets.push((
            ".idea/runConfigurations/WorkstationsSchemaWatch.xml",
            startup.as_str(),
            "",
        ));
        assets.push((jb, watcher.as_str(), WATCHER));
    }
    if matches!(ide, Ide::Vscode) || old_digest(&root.join(js), EXTENSION) {
        assets.push((js, extension.as_str(), EXTENSION));
        assets.push((
            ".vscode/extensions/workstations-includes/package.json",
            include_str!("../../../../assets/vscode/package.json"),
            "e2afca616477b2c785f871e590165b63e39b0d1d20fd858d1dbf04145c086429",
        ));
        for (file, defaults) in [
            (
                ".vscode/settings.json",
                "{\n  \"files.exclude\": {\".schemas\": true},\n  \"search.exclude\": {\".schemas\": true},\n  \"yaml.customTags\": [\"!include scalar\"]\n}\n",
            ),
            (
                ".vscode/extensions.json",
                "{\n  \"recommendations\": [\"redhat.vscode-yaml\"]\n}\n",
            ),
        ] {
            if !root.join(file).try_exists()? {
                assets.push((file, defaults, ""));
            }
        }
    }
    let mut changes = Vec::new();
    for (file, contents, hash) in assets {
        let path = root.join(file);
        for part in path.ancestors().take_while(|p| *p != root) {
            ensure!(
                !part.is_symlink() && (part == path || !part.try_exists()? || part.is_dir()),
                "Invalid path: {}",
                part.display()
            );
        }
        let old = read(&path)?;
        if let Some(s) = &old {
            if s == contents {
                continue;
            }
            ensure!(
                digest(s) == hash
                    || (file == jb && digest(s) == OLD_WATCHER)
                    || (file == js && previous_extension(s, &extension)),
                "Existing file differs: {}",
                path.display()
            );
        }
        changes.push((path, old, contents));
    }
    let base = read(&dir.join("workspace.schema.json"))?;
    known_schema(base.as_deref(), &serde_json::from_str(&editor_schema()?)?)?;
    fs::create_dir_all(&dir)?;
    for (path, old, new) in changes {
        write(&path, old.as_deref(), new)?;
    }
    super::super::ide_project::ignore(root)?;
    if jetbrains {
        super::super::ide_project::jetbrains(root)?;
    }
    let previous = root.join("schemas/sync_includes.rb");
    if !root.join("schemas").is_symlink()
        && !previous.is_symlink()
        && let Ok(s) = fs::read_to_string(&previous)
        && legacy_generator(s.as_bytes(), &literal)
        && read(&previous)?.as_deref() == Some(&s)
    {
        fs::remove_file(previous)?;
    }
    if remove && read(&legacy)? == old_script {
        fs::remove_file(legacy)?;
    }
    Ok(())
}
