use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Ide {
    Jetbrains,
}

impl Ide {
    pub(super) fn install(self, path: &Path) -> Result<()> {
        let workspace = path.canonicalize()?;
        match self {
            Self::Jetbrains => install_jetbrains(&workspace)?,
        }
        config::use_local_editor_schema(&workspace)?;
        println!("Configured auto-completion: {}", workspace.display());
        Ok(())
    }
}

const INCLUDE: &str = "#/definitions/includePath";

// Traverse data positions only. Constraints such as if/then and not describe
// the expanded object; they are not independent include locations.
fn accepts_object(node: &Value, root: &Value) -> bool {
    if node["type"] == "object" {
        return true;
    }
    if let Some(reference) = node["$ref"].as_str().and_then(|r| r.strip_prefix('#')) {
        return root
            .pointer(reference)
            .is_some_and(|target| accepts_object(target, root));
    }
    ["allOf", "anyOf", "oneOf"].iter().any(|key| {
        node[key]
            .as_array()
            .is_some_and(|branches| branches.iter().any(|b| accepts_object(b, root)))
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
    if position && node["oneOf"][0]["$ref"] != INCLUDE && accepts_object(node, root) {
        // Some fields also accept strings, so both branches can match a YAML path.
        *node = json!({"anyOf": [{"$ref": INCLUDE}, node.take()]});
    }
}

fn editor_schema() -> Result<String> {
    let base: Value = serde_json::from_str(include_str!("../../../assets/workspace.schema.json"))?;
    let mut editor = base.clone();
    add_includes(&mut editor, &base, false);
    Ok(serde_json::to_string_pretty(&editor)? + "\n")
}

fn install_jetbrains(workspace: &Path) -> Result<()> {
    let root = workspace.parent().context("Missing workspace directory")?;
    // Quote a custom -c filename as a Ruby single-quoted literal, without interpolation.
    let name = workspace
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid workspace filename")?;
    let script = include_str!("../../../assets/jetbrains/sync_includes.rb").replace(
        "'workspace.yaml'",
        &format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'")),
    );
    let schema = editor_schema()?;
    let assets = [
        ("workspace.schema.json", schema.as_str()),
        ("schemas/sync_includes.rb", script.as_str()),
        (
            ".idea/watcherTasks.xml",
            include_str!("../../../assets/jetbrains/watcherTasks.xml"),
        ),
    ];

    // Check all destinations before writing any files. Never replace existing IDE tasks.
    let mut missing = Vec::new();
    for (relative, contents) in assets {
        let path = root.join(relative);
        let parent = path.parent().unwrap();
        ensure!(
            !parent.is_symlink() && !path.is_symlink(),
            "Refusing symlink: {}",
            path.display()
        );
        if path.try_exists()? {
            ensure!(
                path.is_file() && fs::read(&path)? == contents.as_bytes(),
                "Existing file differs: {}. Resolve the conflict before retrying.",
                path.display()
            );
        } else {
            missing.push((path, contents));
        }
    }
    for (path, contents) in missing {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::File::create_new(&path)
            .and_then(|mut f| f.write_all(contents.as_bytes()))
            .with_context(|| path.display().to_string())?;
    }
    Ok(())
}
