use saphyr_parser::{Event, Parser, Span};
use std::{collections::BTreeMap, fmt, path::Path, sync::Arc};
use yaml_serde::Value;

/// Locations mirror the expanded YAML tree, including sequence indices.
#[derive(Clone)]
pub(super) struct Source {
    file: Arc<Path>,
    line: Option<usize>,
    children: BTreeMap<String, Source>,
    mapping: bool,
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        Ok(())
    }
}

impl Source {
    pub(super) fn document(path: &Path, bytes: &[u8], yaml: &Value) -> Self {
        let root = Self {
            file: path.into(),
            line: None,
            children: BTreeMap::new(),
            mapping: false,
        };
        // yaml_serde remains authoritative for values and accepted syntax. A
        // missing span must never turn a valid workspace into a parse error.
        let Ok(text) = std::str::from_utf8(bytes) else {
            return root;
        };
        let mut events = Parser::new_from_str(text)
            .map_while(Result::ok)
            .skip_while(|(e, _)| matches!(e, Event::StreamStart | Event::DocumentStart(_)));
        root.node(yaml, &mut events, &mut BTreeMap::new())
            .unwrap_or(root)
    }

    fn node<'a>(
        &self,
        yaml: &Value,
        events: &mut impl Iterator<Item = (Event<'a>, Span)>,
        anchors: &mut BTreeMap<usize, Self>,
    ) -> Option<Self> {
        let (event, span) = events.next()?;
        let mut node = self.clone();
        node.line = Some(span.start.line());
        let anchor = match event {
            Event::Alias(id) => return anchors.get(&id).cloned(),
            Event::MappingStart(id, _) => {
                node.mapping = true;
                for (key, value) in yaml.as_mapping()? {
                    let (_, key_span) = events.next()?;
                    let mut child = self.node(value, events, anchors)?;
                    child.line = Some(key_span.start.line());
                    node.children.insert(Self::key(key), child);
                }
                if !matches!(events.next()?.0, Event::MappingEnd) {
                    return None;
                }
                id
            }
            Event::SequenceStart(id, _) => {
                for (i, value) in yaml.as_sequence()?.iter().enumerate() {
                    node.children
                        .insert(i.to_string(), self.node(value, events, anchors)?);
                }
                if !matches!(events.next()?.0, Event::SequenceEnd) {
                    return None;
                }
                id
            }
            Event::Scalar(_, _, id, _) => id,
            _ => return None,
        };
        if anchor != 0 {
            anchors.insert(anchor, node.clone());
        }
        Some(node)
    }

    pub(super) fn key(key: &Value) -> String {
        match key {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => String::new(),
        }
    }

    pub(super) fn start_mapping(&mut self) {
        self.mapping = true;
        self.children.clear();
    }

    pub(super) fn child(&mut self, key: String) -> &mut Self {
        self.children.entry(key).or_insert_with(|| Self {
            file: self.file.clone(),
            line: None,
            children: BTreeMap::new(),
            mapping: false,
        })
    }

    // YAML merge keys fill missing keys only. Earlier maps in a list win.
    pub(super) fn apply_merge(&mut self) {
        if let Some(mut merge) = self.children.remove("<<") {
            if merge.mapping {
                self.inherit(merge);
            } else {
                for i in 0..merge.children.len() {
                    if let Some(item) = merge.children.remove(&i.to_string()) {
                        self.inherit(item);
                    }
                }
            }
        }
    }

    fn inherit(&mut self, other: Self) {
        for (key, value) in other.children {
            self.children.entry(key).or_insert(value);
        }
    }

    // Local overrides merge maps recursively and replace other values.
    pub(super) fn overlay(&mut self, patch: Self) {
        if self.mapping && patch.mapping {
            for (key, child) in patch.children {
                self.child(key).overlay(child);
            }
        } else {
            *self = patch;
        }
    }

    pub(super) fn lookup(&self, pointer: &str) -> &Self {
        let mut source = self;
        for segment in pointer.split('/').skip(1) {
            let key = segment.replace("~1", "/").replace("~0", "~");
            // Missing required fields belong to the nearest existing parent.
            let Some(child) = source.children.get(&key) else {
                break;
            };
            source = child;
        }
        source
    }
}
