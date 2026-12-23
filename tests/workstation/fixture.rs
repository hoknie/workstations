use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
use uuid::Uuid;

pub(super) const HEAD: &str = "version: 1\nscopes:\n  default: local\n  registry:\n    local: {type: local, read_only: false}\n";
pub(super) struct Fixture(pub(super) PathBuf);
impl Fixture {
    pub(super) fn new(body: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ws-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("workspace.yaml"), format!("{HEAD}{body}")).unwrap();
        Self(dir)
    }
    pub(super) fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .args(args)
            .output()
            .unwrap()
    }
    pub(super) fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
