#[derive(Clone, Copy)]
pub struct LogOptions {
    pub tail: usize,
    pub follow: bool,
}
