use anyhow::{Result, ensure};
use workspaces::{Diagnostic, Operation};
pub struct WorkspaceCommand<'a> {
    pub profile: &'a str,
    pub operation: Operation,
    pub names: &'a [String],
    pub task: Option<&'a str>,
    pub log_offset: u16,
}
impl WorkspaceCommand<'_> {
    pub fn operation(base: Operation, force: bool, no_deps: bool) -> Result<Operation> {
        ensure!(
            !force || base == Operation::Stop,
            Diagnostic::invalid_request()
        );
        match (base, no_deps) {
            (Operation::Up, true) => Ok(Operation::UpOnly),
            (Operation::Restart, true) => Ok(Operation::RestartOnly),
            (_, true) => Err(Diagnostic::invalid_request().into()),
            (Operation::Stop, false) if force => Ok(Operation::ForceStop),
            _ => Ok(base),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_flags_are_limited_to_their_own_operations() {
        use Operation::*;
        for (base, force, no_deps, expected) in [
            (Up, false, true, Some(UpOnly)),
            (Restart, false, true, Some(RestartOnly)),
            (Stop, true, false, Some(ForceStop)),
            (Stop, false, true, None),
            (Restart, true, false, None),
            (Stop, true, true, None),
            (Status, false, false, Some(Status)),
        ] {
            assert_eq!(
                WorkspaceCommand::operation(base, force, no_deps).ok(),
                expected
            );
        }
    }
}
