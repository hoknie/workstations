use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

use super::{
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

pub(super) fn editor_schema() -> Result<String> {
    let base: Value = serde_json::from_str(include_str!("../../../assets/workspace.schema.json"))?;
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

pub(super) fn watch_command(binary: &str, name: &str) -> String {
    format!(
        "{} config sync --watch -c {}",
        infrastructure::ssh::quote(binary),
        infrastructure::ssh::quote(name)
    )
}

pub(super) fn install_assets(ide: Ide, workspace: &Path) -> Result<()> {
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
    let watcher = include_str!("../../../assets/jetbrains/watcherTasks.xml")
        .replace("@WS@", &xml(binary))
        .replace("@CONFIG@", &xml(name));
    let command = watch_command(binary, name);
    let startup = include_str!("../../../assets/jetbrains/schemaWatch.xml")
        .replace("@COMMAND@", &xml(&command));
    let extension = include_str!("../../../assets/vscode/extension.js")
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
            include_str!("../../../assets/vscode/package.json"),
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
    super::ide_project::ignore(root)?;
    if jetbrains {
        super::ide_project::jetbrains(root)?;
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

// Only upgrade an exact bundled extension with the same binary and workspace.
fn previous_extension(old: &str, current: &str) -> bool {
    let Some((_, body)) = old.split_once("const { execFile }") else {
        return false;
    };
    let Some((header, _)) = current.split_once("const { execFile }") else {
        return false;
    };
    old.starts_with(header)
        && digest(body) == "710bb00b2e86f3af893301d33f34f93dbaebc2386c78881793958607bdc320f0"
}

const OLD_WATCHER: &str = "c2db215b611d5ec62b6bd6bec084badc230a3802712195de14ed1ac9cf367fde";
const WATCHER: &str = "0e6cef9b67ad74338162c0d7733ebcc4a83279ca8aa52290e0859138465dd779";
const EXTENSION: &str = "868d31a9373459d7b1b6f904a7ebf6a2f070f02a91f92c88b9e213ab60cce26c";
fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw))
}
fn old_digest(path: &Path, hash: &str) -> bool {
    !path.is_symlink() && fs::read_to_string(path).is_ok_and(|s| digest(&s) == hash)
}

pub(super) fn known_schema(raw: Option<&str>, base: &Value) -> Result<Option<Value>> {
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
fn legacy_generator(bytes: &[u8], literal: &str) -> bool {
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
