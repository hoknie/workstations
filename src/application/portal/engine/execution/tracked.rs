use crate::portal::scheduling::{batch::Selection, progress::OperationProgress};
pub(super) struct Tracked<'a> {
    pub id: &'a str,
    pub tracker: &'a OperationProgress,
    pub batch: Option<Selection>,
}
