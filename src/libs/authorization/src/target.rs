#[derive(Clone, Copy)]
pub struct AuthorizationTarget<'a> {
    pub workspace: &'a str,
    pub profile: &'a str,
    pub resource: &'a str,
}
