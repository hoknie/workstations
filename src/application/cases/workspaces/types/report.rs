use serde_json::{Value, json};
use workspaces::Diagnostic;
// Keep terminal text and browser messages separate, including one-shot output.
#[derive(Default)]
pub(in crate::cases::workspaces) struct Report {
    lines: Vec<String>,
    summary: Vec<Value>,
}

impl Report {
    pub(in crate::cases::workspaces) fn record(&mut self, name: &str, message: Diagnostic) {
        self.lines.push(format!("{name} - {message}"));
        self.summary
            .push(json!({"resource":name,"message":message}));
    }

    pub(in crate::cases::workspaces) fn raw(&mut self, name: &str, output: String) {
        self.lines.push(format!("{name} - {output}"));
        self.summary.push(json!({"resource":name,"output":output}));
    }

    pub(in crate::cases::workspaces) fn append(&mut self, other: Self) {
        self.lines.extend(other.lines);
        self.summary.extend(other.summary);
    }

    pub(in crate::cases::workspaces) fn finish(self) -> Value {
        json!({"output":self.lines.join("\n"), "summary":self.summary})
    }
}
