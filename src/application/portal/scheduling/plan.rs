pub(in crate::portal) struct Plan<'a> {
    pub workspace: &'a str,
    pub revision: &'a str,
    pub action: workspaces::Operation,
    pub names: &'a [String],
}
