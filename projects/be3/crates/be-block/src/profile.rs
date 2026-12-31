use be_block_content::BlockMetadata;
use be_block_content::metadata::ICON;
use uuid::Uuid;

pub const FILES_EDITOR: Uuid = Uuid::from_u128(0x9026_bab5_b23e_4b81_a693_d3a2_5090_5f9e);

/// What the files list by itself that is no block's own: each has a page, a view block of
/// `FILES_EDITOR` whose id says which it is. An account has one of each in an organization, listed in
/// its settings (`Settings::pages`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FilesPage {
    Shared,
    Deleted,
}

impl FilesPage {
    pub const ALL: [Self; 2] = [Self::Shared, Self::Deleted];

    const fn mask(self) -> u128 {
        match self {
            Self::Shared => 0x7368_6172_6564_2d77_6974_682d_6d65_3031,
            Self::Deleted => 0x7265_6365_6e74_2d64_656c_6574_6564_3031,
        }
    }

    pub const fn block(self, organization: Uuid, account: Uuid) -> Uuid {
        Uuid::from_u128(organization.as_u128() ^ account.as_u128() ^ self.mask())
    }

    /// The account whose page `block` would be.
    pub fn account_of(self, organization: Uuid, block: Uuid) -> Uuid {
        Uuid::from_u128(organization.as_u128() ^ block.as_u128() ^ self.mask())
    }

    /// The page `block` is of `account`, if any.
    pub fn of(organization: Uuid, account: Uuid, block: Uuid) -> Option<Self> {
        let mut pages = Self::ALL.into_iter();
        pages.find(|page| page.block(organization, account) == block)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Shared => "Shared with me",
            Self::Deleted => "Recently deleted",
        }
    }

    pub fn metadata(self) -> BlockMetadata {
        let icon = match self {
            Self::Shared => "users",
            Self::Deleted => "rotate-ccw-clock",
        };
        let mut metadata = BlockMetadata::view(FILES_EDITOR, Some(self.name().to_owned()));
        metadata.insert(&ICON, &icon.to_owned());
        metadata
    }
}
