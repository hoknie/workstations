use serde_json::{Value, json};
use workspaces::Diagnostic;
// Keep terminal text and browser messages separate, including one-shot output.
#[derive(Default)]
pub(super) struct Report {
    lines: Vec<String>,
    summary: Vec<Value>,
}

impl Report {
    pub(super) fn record(&mut self, name: &str, message: Diagnostic) {
        self.lines.push(format!("{name} - {message}"));
        self.summary
            .push(json!({"resource":name,"message":message}));
    }

    pub(super) fn raw(&mut self, name: &str, output: String) {
        self.lines.push(format!("{name} - {output}"));
        self.summary.push(json!({"resource":name,"output":output}));
    }

    pub(super) fn finish(self) -> Value {
        json!({"output":self.lines.join("\n"), "summary":self.summary})
    }
}
