#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::EnumString,
    strum::AsRefStr,
    strum::Display,
    strum::VariantArray,
)]
#[strum(serialize_all = "snake_case")]
pub(super) enum AdminKind {
    Users,
    Roles,
    Groups,
    Invitations,
    Tokens,
    Sessions,
}

impl AdminKind {
    pub fn permission(self) -> authorization::Action {
        use authorization::Action;
        match self {
            AdminKind::Users | AdminKind::Invitations | AdminKind::Sessions => Action::Users,
            AdminKind::Roles | AdminKind::Groups => Action::Roles,
            AdminKind::Tokens => Action::Tokens,
        }
    }
}
