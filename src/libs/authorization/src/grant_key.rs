#[derive(Clone, Copy, strum::AsRefStr, strum::VariantArray, strum::EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum GrantKey {
    Workspace,
    Profile,
    Resource,
    Allow,
    Deny,
}
