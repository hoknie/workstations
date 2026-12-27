#[derive(Clone, Copy)]
pub(crate) struct Caller<'a> {
    pub portal: &'a super::super::Portal,
    pub actor: &'a super::super::Actor,
    pub token: &'a str,
}
