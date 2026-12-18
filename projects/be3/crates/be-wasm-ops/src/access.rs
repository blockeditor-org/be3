//! What a person may do with a block, shared by every be3 protocol (`be3:shared`'s `access`,
//! wit/shared.wit, for the protocols still in WIT).

/// What a person may do with a block, each level allowing what the ones below it do.
#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    be_wasm_schema::Schema,
    serde::Serialize,
    serde::Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum AccessLevel {
    None,
    KnowExists,
    /// May connect to whoever hosts the block (projects/be3/guides/blocks/hosted.md), and is served nothing
    /// of it.
    Join,
    View,
    Edit,
    Manage,
}

impl Default for AccessLevel {
    fn default() -> Self {
        Self::Manage
    }
}

impl AccessLevel {
    pub fn can_know_exists(self) -> bool {
        self >= Self::KnowExists
    }

    pub fn can_join(self) -> bool {
        self >= Self::Join
    }

    pub fn can_view(self) -> bool {
        self >= Self::View
    }

    pub fn can_edit(self) -> bool {
        self >= Self::Edit
    }

    pub fn can_manage(self) -> bool {
        self >= Self::Manage
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No access",
            Self::KnowExists => "Knows it exists",
            Self::Join => "Can join",
            Self::View => "Can view",
            Self::Edit => "Can edit",
            Self::Manage => "Can manage",
        }
    }
}
