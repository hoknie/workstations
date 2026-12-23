use std::{fs, path::PathBuf, process::Command};

pub(super) struct Project(pub(super) PathBuf);

impl Project {
    pub(super) fn ws(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ws"));
        cmd.current_dir(&self.0)
            .env("HOME", &self.0)
            .env("PATH", "/nonexistent")
            .arg("ui");
        cmd
    }
    pub(super) fn run(&self, args: &[&str]) -> String {
        let out = self.ws().args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = self.ws().arg("stop").output();
        let _ = fs::remove_dir_all(&self.0);
    }
}
