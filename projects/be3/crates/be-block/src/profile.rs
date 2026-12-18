use be_block_content::ViewStateKind;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const WORKSPACE_EDITOR: Uuid = Uuid::from_u128(0xde8b_500a_12d8_4bc0_8381_8bbf_dc9f_e34f);
pub const FILES_EDITOR: Uuid = Uuid::from_u128(0x9026_bab5_b23e_4b81_a693_d3a2_5090_5f9e);
pub const DESKTOP_EDITOR: Uuid = Uuid::from_u128(0x378d_6c68_d52a_4781_addb_fde9_a8af_f2e2);
/// The editors a session's block opens in, one of which is the session's shell: what the
/// session types are (be-host-core's `SESSION_TYPES`), and what an app must declare for the
/// host to take its editor's word that it is the shell (be-host-blocks' `published::admits`).
pub const SESSION_EDITORS: [Uuid; 2] = [WORKSPACE_EDITOR, DESKTOP_EDITOR];
pub const MAX_RECENT: usize = 20;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RecentBlock {
    pub block: Uuid,
    pub block_type: Uuid,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Recents(pub Vec<RecentBlock>);

/// Kept in a workspace's profile view.
impl ViewStateKind for Recents {
    const ID: Uuid = Uuid::from_u128(0x7072_6f66_696c_652d_7265_6365_6e74_0001);
}

impl Recents {
    pub fn visit(&self, block: Uuid, block_type: Uuid) -> Option<Self> {
        let entry = RecentBlock { block, block_type };
        if self.0.first() == Some(&entry) {
            return None;
        }
        let recent = std::iter::once(entry)
            .chain(self.0.iter().copied().filter(|held| held.block != block))
            .take(MAX_RECENT)
            .collect();
        Some(Self(recent))
    }

    pub fn forget(&self, block: Uuid) -> Option<Self> {
        self.0.iter().any(|held| held.block == block).then(|| {
            Self(
                self.0
                    .iter()
                    .copied()
                    .filter(|held| held.block != block)
                    .collect(),
            )
        })
    }
}
