use super::source::Source;
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use yaml_serde::Value;

#[derive(Default)]
pub(super) struct Loader {
    stack: Vec<PathBuf>,
    files: usize,
}

impl Loader {
    pub(super) fn file(&mut self, path: &Path) -> Result<(Value, Source)> {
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

    pub(super) fn document(&mut self, path: &Path, bytes: &[u8]) -> Result<(Value, Source)> {
        let mut yaml: Value = yaml_serde::from_slice(bytes).map_err(|e| {
            let location = e
                .location()
                .map(|mark| format!(":{}:{}", mark.line(), mark.column()))
                .unwrap_or_default();
            anyhow::anyhow!(
                "{}{location}: invalid YAML or duplicate key",
                path.display()
            )
        })?;
        let mut source = Source::document(path, bytes, &yaml);
        self.expand(path, &mut yaml, &mut source)?;
        yaml.apply_merge()
            .with_context(|| format!("{source}: invalid YAML merge"))?;
        Ok((yaml, source))
    }

    fn expand(&mut self, path: &Path, value: &mut Value, source: &mut Source) -> Result<()> {
        match value {
            Value::Tagged(tagged) if tagged.tag == "!include" => {
                let Value::String(name) = &tagged.value else {
                    anyhow::bail!("{source}: !include expects a file path");
                };
                ensure!(!name.trim().is_empty(), "{source}: empty !include path");
                let target = path.with_file_name(name);
                let context = format!("{source}: !include {}", target.display());
                if let Some(files) = super::include_files(&target).context(context.clone())? {
                    ensure!(
                        !files.is_empty(),
                        "{source}: No files match {}",
                        target.display()
                    );
                    let mut map = yaml_serde::Mapping::new();
                    source.start_mapping();
                    for (key, file) in files {
                        let (item, origin) = self.file(&file).with_context(|| context.clone())?;
                        *source.child(key.clone()) = origin;
                        map.insert(Value::String(key), item);
                    }
                    *value = Value::Mapping(map);
                } else {
                    (*value, *source) = self.file(&target).context(context)?;
                }
            }
            Value::Mapping(map) => {
                for (key, child) in map {
                    let origin = source.child(Source::key(key));
                    ensure!(
                        !matches!(key,Value::Tagged(tag) if tag.tag=="!include"),
                        "{origin}: !include is only valid in values"
                    );
                    self.expand(path, child, origin)?;
                }
                source.apply_merge();
            }
            Value::Sequence(items) => {
                for (i, child) in items.iter_mut().enumerate() {
                    self.expand(path, child, source.child(i.to_string()))?;
                }
            }
            Value::Tagged(tagged) => self.expand(path, &mut tagged.value, source)?,
            _ => {}
        }
        Ok(())
    }
}
