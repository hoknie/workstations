#[derive(Clone, Copy, strum::EnumString, strum::AsRefStr, strum::VariantArray)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum PortalTask {
    Register,
}
