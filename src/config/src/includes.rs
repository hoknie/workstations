//! Expand trusted YAML fragments before applying workspace overrides.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use yaml_serde::Value;

pub(super) fn read(path: &Path) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(Loader::default().file(path)?)?)
}

pub(super) fn parse(path: &Path, bytes: &[u8]) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(
        Loader::default().document(path, bytes)?,
    )?)
}

#[derive(Default)]
struct Loader {
    stack: Vec<PathBuf>,
    files: usize,
}

impl Loader {
    fn file(&mut self, path: &Path) -> Result<Value> {
        let canonical = path
            .canonicalize()
            .with_context(|| path.display().to_string())?;
        ensure!(
            !self.stack.contains(&canonical),
            "cyclic !include: {}",
            path.display()
        );
        // Bound recursion and repeated expansion of a branching include graph.
        ensure!(
            self.stack.len() < 32 && self.files < 1024,
            "YAML include limit exceeded at {}",
            path.display()
        );
        self.files += 1;
        ensure!(
            canonical.is_file(),
            "expected a YAML file: {}",
            path.display()
        );
        let bytes = fs::read(path).with_context(|| path.display().to_string())?;
        self.stack.push(canonical);
        let result = self.document(path, &bytes);
        self.stack.pop();
        result
    }

    fn document(&mut self, path: &Path, bytes: &[u8]) -> Result<Value> {
        let mut yaml: Value = yaml_serde::from_slice(bytes).map_err(|e| {
            anyhow::anyhow!(
                "invalid YAML or duplicate key in {} at {:?}",
                path.display(),
                e.location()
            )
        })?;
        self.expand(path, &mut yaml)?;
        yaml.apply_merge()
            .with_context(|| format!("invalid YAML merge in {}", path.display()))?;
        Ok(yaml)
    }

    fn expand(&mut self, path: &Path, value: &mut Value) -> Result<()> {
        match value {
            Value::Tagged(tagged) if tagged.tag == "!include" => {
                let Value::String(name) = &tagged.value else {
                    anyhow::bail!("!include expects a file path in {}", path.display());
                };
                ensure!(
                    !name.trim().is_empty(),
                    "empty !include path in {}",
                    path.display()
                );
                let target = path.with_file_name(name);
                *value = self
                    .file(&target)
                    .with_context(|| format!("{} includes {}", path.display(), target.display()))?;
            }
            Value::Mapping(map) => {
                for (key, child) in map {
                    ensure!(
                        !matches!(key,Value::Tagged(tag) if tag.tag=="!include"),
                        "!include is only valid in values in {}",
                        path.display()
                    );
                    self.expand(path, child)?;
                }
            }
            Value::Sequence(items) => {
                for child in items {
                    self.expand(path, child)?;
                }
            }
            Value::Tagged(tagged) => self.expand(path, &mut tagged.value)?,
            _ => {}
        }
        Ok(())
    }
}
