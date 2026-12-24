use super::{include_files::*, include_schema::*, include_watch::Inputs};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use yaml_serde::Value as Yaml;

pub(super) const SETUP_HINT: &str =
    "Run `ws init --auto-complete=jetbrains` or `ws init --auto-complete=vscode` first";

pub(super) struct Graph<'a> {
    inputs: &'a mut Inputs,
    base: &'a Value,
    main: &'a Path,
    root: &'a Path,
    matched: BTreeSet<PathBuf>,
    targets: BTreeMap<PathBuf, (&'a Value, String)>,
}

impl<'a> Graph<'a> {
    fn visit(
        &mut self,
        yaml: &Yaml,
        s: &'a Value,
        file: &Path,
        parts: &mut Vec<String>,
        depth: usize,
    ) -> Result<()> {
        let schema = resolve(self.base, s);
        if !schema.is_object() {
            return Ok(());
        }
        ensure!(
            depth <= 32 && self.targets.len() <= 1024,
            "YAML include limit exceeded"
        );
        match yaml {
            Yaml::Mapping(map) => {
                for (k, v) in map {
                    if let Some(k) = k.as_str() {
                        parts.push(segment(k));
                        self.visit(v, child(schema, k), file, parts, depth)?;
                        parts.pop();
                    }
                }
            }
            Yaml::Sequence(items) => {
                parts.push("items".into());
                for item in items {
                    self.visit(item, &schema["items"], file, parts, depth)?;
                }
                parts.pop();
            }
            Yaml::Tagged(tag) if tag.tag == "!include" && !parts.is_empty() => {
                let Some(name) = tag.value.as_str() else {
                    return Ok(());
                };
                let Some(path) = relative(self.root, file.parent().unwrap(), name) else {
                    return Ok(());
                };
                if !super::include_files::yaml(&path)
                    || path == self.main
                    || path.starts_with(self.root.join(".schemas"))
                    || path.starts_with(self.root.join(".git"))
                {
                    return Ok(());
                }
                if path.file_stem().is_some_and(|name| name == "*") {
                    self.inputs.record(path.parent().unwrap());
                }
                if let Some(files) = config::include_files(&path)? {
                    for (key, entry) in files {
                        let item = resolve(self.base, child(schema, &key));
                        if item.is_object() && entry != self.main {
                            parts.push(segment(&key));
                            self.matched.insert(entry.clone());
                            self.target(entry, item, parts, depth)?;
                            parts.pop();
                        }
                    }
                } else {
                    self.target(path, schema, parts, depth)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn target(
        &mut self,
        path: PathBuf,
        schema: &'a Value,
        parts: &mut Vec<String>,
        depth: usize,
    ) -> Result<()> {
        if let Some((previous, _)) = self.targets.get(&path) {
            ensure!(
                *previous == schema,
                "Conflicting schemas for {}",
                path.display()
            );
            return Ok(());
        }
        ensure!(self.targets.len() < 1024, "YAML include limit exceeded");
        self.targets.insert(path.clone(), (schema, parts.join(".")));
        self.inputs.record(&path);
        if let Some(text) = read(&path)?
            && text.contains("!include")
        {
            let doc = yaml_serde::from_str(&text).with_context(|| path.display().to_string())?;
            self.visit(&doc, schema, &path, parts, depth + 1)?;
        }
        Ok(())
    }
}

impl Graph<'_> {
    pub(super) fn sync(workspace: &Path) -> Result<()> {
        Self::sync_inputs(workspace, &mut Inputs::default())
    }

    pub(super) fn sync_inputs(workspace: &Path, inputs: &mut Inputs) -> Result<()> {
        inputs.record(workspace);
        let main = workspace.canonicalize()?;
        let root = main.parent().unwrap();
        let folder = root.join(".schemas");
        ensure!(!folder.is_symlink() && folder.is_dir(), SETUP_HINT);
        let lock = fs::File::open(&folder)?;
        lock.lock()?;
        let path = folder.join("workspace.schema.json");
        let previous = read(&path)?;
        let schema = super::ide_assets::editor_schema()?;
        let base: Value = serde_json::from_str(&schema)?;
        let old = super::ide_assets::known_schema(previous.as_deref(), &base)?;
        let mut graph = Graph {
            inputs,
            base: &base,
            main: &main,
            root,
            matched: BTreeSet::new(),
            targets: BTreeMap::new(),
        };
        let doc = yaml_serde::from_str(&fs::read_to_string(&main)?)?;
        graph.visit(&doc, &base, &main, &mut vec![], 0)?;
        let jetbrains = fs::read_to_string(root.join(".idea/watcherTasks.xml"))
            .is_ok_and(|s| s.contains("Workstations include schemas"));
        let mut active = BTreeSet::new();
        for (file, (s, name)) in graph.targets {
            let current = read(&file)?;
            // A rename can race the scan. Never recreate a vanished wildcard match.
            if current.is_none() && graph.matched.contains(&file) {
                continue;
            }
            let text = current.as_deref().unwrap_or_default();
            let Some(body) = body(&base, text) else {
                continue;
            };
            let dest = folder.join(format!("{name}.schema.json"));
            let existing = read(&dest)?;
            let content = serde_json::to_string_pretty(&standalone(&base, s))? + "\n";
            if let Some(prev) = &existing
                && prev != &content
            {
                ensure!(
                    generated(&base, &name, prev)
                        || old.as_ref().is_some_and(|o| generated(o, &name, prev)),
                    "Existing schema differs: {}",
                    dest.display()
                );
            }
            write(&dest, existing.as_deref(), &content)?;
            active.insert(dest);
            let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let body = if current.is_none() {
                yaml_serde::to_string(&template(&base, s))?
            } else if body.trim().is_empty() && template(&base, s) == serde_json::json!({}) {
                format!("{{}}{nl}")
            } else if jetbrains {
                guard(&file, body, nl)
            } else {
                body.into()
            };
            let depth = file
                .parent()
                .unwrap()
                .strip_prefix(root)?
                .components()
                .count();
            let prefix = if depth == 0 {
                "./".to_owned()
            } else {
                "../".repeat(depth)
            };
            let bom = if text.starts_with('\u{feff}') {
                "\u{feff}"
            } else {
                ""
            };
            let output = format!(
                "{bom}# yaml-language-server: $schema={prefix}.schemas/{name}.schema.json{nl}{body}"
            );
            write(&file, current.as_deref(), &output)?;
        }
        prune(root, &base, &active)?;
        if let Some(old) = old {
            prune(root, &old, &active)?;
        }
        write(&path, previous.as_deref(), &schema)
    }
}
