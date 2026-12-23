use workspaces::dto::selection::Binding;

pub(super) enum Access<'a> {
    Local(Option<Binding>),
    Peer(&'a str),
}
