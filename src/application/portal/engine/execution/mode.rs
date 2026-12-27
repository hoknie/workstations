use crate::portal::scheduling::batch::Selection;
pub(in crate::portal) enum Mode {
    Validate,
    Execute(Option<Selection>),
}
