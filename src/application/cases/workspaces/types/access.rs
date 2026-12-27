use workspaces::transfers::selection::Binding;

pub(crate) enum Access<'a> {
    Local(Option<Binding>),
    Peer(&'a str),
    Portal(
        Option<Binding>,
        &'a std::collections::BTreeSet<String>,
        Option<std::num::NonZeroUsize>,
    ),
}
