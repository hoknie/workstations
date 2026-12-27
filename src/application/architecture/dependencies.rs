use std::collections::{BTreeMap, BTreeSet};
use syn::UseTree;

#[derive(Default)]
pub(super) struct Dependencies {
    edges: BTreeMap<String, BTreeSet<String>>,
    denied: BTreeSet<String>,
}
impl Dependencies {
    pub fn import(&mut self, file: &str, tree: &UseTree) {
        self.expand(file, &mut Vec::new(), tree)
    }
    fn expand(&mut self, file: &str, prefix: &mut Vec<String>, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.expand(file, prefix, &path.tree);
                prefix.pop();
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.expand(file, prefix, item)
                }
            }
            leaf => {
                let mut path = prefix.clone();
                match leaf {
                    UseTree::Name(name) => path.push(name.ident.to_string()),
                    UseTree::Rename(rename) => path.push(rename.ident.to_string()),
                    _ => {}
                }
                self.record(file, &path);
            }
        }
    }
    fn edge(&mut self, source: &str, target: &str) {
        if source != target {
            self.edges
                .entry(source.into())
                .or_default()
                .insert(target.into());
        }
    }
    pub fn record(&mut self, file: &str, path: &[String]) {
        let Some(first) = path.first() else { return };
        let second = path.get(1).map(String::as_str).unwrap_or_default();
        if file.starts_with("src/libs/")
            && (matches!(
                first.as_str(),
                "infrastructure" | "axum" | "tokio" | "sqlx" | "reqwest" | "clap" | "config"
            ) || first == "std" && matches!(second, "fs" | "net" | "process" | "env"))
        {
            self.denied
                .insert(format!("{file}: domain imports {}", path.join("::")));
        }
        let Some(relative) = file.strip_prefix("src/application/") else {
            return;
        };
        if relative.ends_with("tests.rs") || relative.ends_with("scale.rs") {
            return;
        }
        let Some((owner, _)) = relative.split_once('/') else {
            return;
        };
        let mut resolved = Vec::new();
        match first.as_str() {
            "crate" => resolved.extend_from_slice(&path[1..]),
            "super" | "self" => {
                resolved.extend(
                    relative
                        .trim_end_matches("/mod.rs")
                        .split('/')
                        .map(|s| s.trim_end_matches(".rs").to_owned()),
                );
                for part in path {
                    match part.as_str() {
                        "super" => {
                            resolved.pop();
                        }
                        "self" => {}
                        _ => resolved.push(part.clone()),
                    }
                }
            }
            _ => return,
        }
        let Some(target) = resolved.first() else {
            return;
        };
        if owner == "cases"
            && matches!(
                target.as_str(),
                "handlers" | "kernel" | "cli" | "portal" | "browser" | "lifecycle"
            )
        {
            self.denied.insert(format!("{file}: case imports {target}"));
        }
        self.edge(owner, target);
        if owner == "portal" && target == "portal" {
            let mut parts = relative.split('/').skip(1);
            let mut source = parts.next().unwrap_or_default();
            if matches!(source, "records" | "transport" | "scheduling" | "types") {
                source = parts.next().unwrap_or_default();
            }
            if let Some(destination) = resolved.get(1) {
                self.edge(
                    &format!("portal/{}", source.trim_end_matches(".rs")),
                    &format!("portal/{destination}"),
                );
            }
        }
    }
    pub fn failures(&self) -> Vec<String> {
        let mut failures = self.denied.iter().cloned().collect::<Vec<_>>();
        for (owner, targets) in &self.edges {
            let mut pending = targets.iter().collect::<Vec<_>>();
            let mut visited = BTreeSet::new();
            while let Some(next) = pending.pop() {
                if next == owner {
                    failures.push(format!("dependency cycle through {owner}"));
                    break;
                }
                if visited.insert(next)
                    && let Some(edges) = self.edges.get(next)
                {
                    pending.extend(edges);
                }
            }
        }
        failures
    }
}
