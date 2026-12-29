/// What a member may do with a block, from least to most: levels compare in the order they are
/// declared, whatever their ids in `schema.lock`, so a new one goes in its place among them.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema,
)]
#[schema(frozen, grows)]
pub enum Access {
    #[default]
    None,
    KnowExists,
    /// May connect to whoever hosts the block over a private channel, and is served nothing of
    /// it: no keys, objects or name (projects/be3/guides/blocks/hosted.md). Like `KnowExists`, it reaches only
    /// the block it is granted on, never the blocks below.
    Join,
    View,
    Edit,
    Manage,
}

impl Access {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "No access",
            Self::KnowExists => "Knows it exists",
            Self::Join => "Can join",
            Self::View => "Can view",
            Self::Edit => "Can edit",
            Self::Manage => "Can manage",
        }
    }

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
}
