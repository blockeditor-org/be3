use be_block_content::metadata::ICON;
use be_block_content::{BlockMetadata, NAME, VIEW_TYPE};
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::organization::{UNFILED_MASK, UNFILED_TYPE};

pub const FILES_EDITOR: Uuid = Uuid::from_u128(0x9026_bab5_b23e_4b81_a693_d3a2_5090_5f9e);

/// What the files list that no block's content does. Each opens as a page, by a block an account has
/// one of in an organization: its Unfiled, and for the others a view block of `FILES_EDITOR`, listed
/// in its settings (`Settings::pages`). An app finds such a block by its id alone, and changes none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub enum FilesSection {
    Unfiled,
    Shared,
    Deleted,
}

impl FilesSection {
    pub const ALL: [Self; 3] = [Self::Unfiled, Self::Shared, Self::Deleted];

    const fn mask(self) -> u128 {
        match self {
            Self::Unfiled => UNFILED_MASK,
            Self::Shared => 0x7368_6172_6564_2d77_6974_682d_6d65_3031,
            Self::Deleted => 0x7265_6365_6e74_2d64_656c_6574_6564_3031,
        }
    }

    pub const fn block(self, organization: Uuid, account: Uuid) -> Uuid {
        Uuid::from_u128(organization.as_u128() ^ account.as_u128() ^ self.mask())
    }

    /// The account whose block of it `block` would be.
    pub fn account_of(self, organization: Uuid, block: Uuid) -> Uuid {
        self.block(organization, block)
    }

    /// The one `block` is of `account`, if any.
    pub fn of(organization: Uuid, account: Uuid, block: Uuid) -> Option<Self> {
        let mut sections = Self::ALL.into_iter();
        sections.find(|section| section.block(organization, account) == block)
    }

    pub fn block_type(self) -> Uuid {
        match self {
            Self::Unfiled => UNFILED_TYPE,
            Self::Shared | Self::Deleted => VIEW_TYPE,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Unfiled => "Unfiled",
            Self::Shared => "Shared with me",
            Self::Deleted => "Recently Deleted",
        }
    }

    /// The name of its icon.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Unfiled => "inbox",
            Self::Shared => "users",
            Self::Deleted => "rotate-ccw-clock",
        }
    }

    /// What its block is made with.
    pub fn metadata(self) -> BlockMetadata {
        let mut metadata = match self {
            Self::Unfiled => BlockMetadata::default(),
            Self::Shared | Self::Deleted => BlockMetadata::view(FILES_EDITOR, None),
        };
        metadata.insert(&NAME, &self.name().to_owned());
        metadata.insert(&ICON, &self.icon().to_owned());
        metadata
    }
}
