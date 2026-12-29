use super::request::PeerRequest;
pub(super) enum Snapshot<'a> {
    Full,
    Background,
    Command(PeerRequest<'a>),
}
