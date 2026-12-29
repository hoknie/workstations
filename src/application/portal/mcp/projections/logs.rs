use serde_json::{Value, json};

// Application output is untrusted. Only fixed diagnostic phrases can cross
// this boundary, including when credentials occur outside known secret fields.
pub(in crate::portal::mcp) fn page(output: &str, limit: usize) -> Value {
    let mut lines = output
        .lines()
        .rev()
        .take(limit)
        .map(|raw| {
            let lower = raw.to_ascii_lowercase();
            let message = [
                "connection refused",
                "connection reset",
                "address already in use",
                "permission denied",
                "no such file or directory",
                "out of memory",
                "authentication failed",
                "timed out",
                "timeout",
                "unreachable",
                "not found",
                "failed to start",
                "listening",
                "ready",
                "panic",
                "fatal",
                "error",
                "warn",
                "info",
                "debug",
            ]
            .into_iter()
            .find(|s| lower.contains(s))
            .unwrap_or("[redacted]");
            json!(message)
        })
        .collect::<Vec<_>>();
    lines.reverse();
    json!({"lines":lines,"untrusted":true})
}
