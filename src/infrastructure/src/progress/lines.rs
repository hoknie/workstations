#[derive(Default)]
pub(crate) struct Lines {
    pending: Vec<u8>,
    oversized: bool,
}

impl Lines {
    pub fn push(&mut self, chunk: &[u8], mut observe: impl FnMut(Option<&str>)) {
        for bytes in chunk.split_inclusive(|b| matches!(b, b'\r' | b'\n')) {
            if self.pending.len() + bytes.len() > 64 * 1024 {
                self.oversized = true;
            }
            if !self.oversized {
                self.pending.extend_from_slice(bytes);
            }
            if matches!(bytes.last(), Some(b'\n' | b'\r')) {
                self.finish(&mut observe);
            }
        }
    }

    pub fn finish(&mut self, mut observe: impl FnMut(Option<&str>)) {
        if self.oversized {
            observe(None);
        } else {
            let text = String::from_utf8_lossy(&self.pending);
            let line = text.trim_end();
            if !line.is_empty() {
                observe(Some(line));
            }
        }
        self.pending.clear();
        self.oversized = false;
    }
}
