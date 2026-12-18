use be_sdk_beui::Loaded;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::beui::{NodeId, Vec2};
use be_sdk_beui::{ContentFileCreation, Creation, Editor, FileFilter, StoredFile};
use be_type_deterministic_game::{GameModuleContent, GameModuleFile};

mod ui;

use ui::ModuleView;

const INTRINSIC_SIZE: Vec2 = Vec2::new(320.0, 120.0);

pub struct GameModuleRoot;

#[component]
impl be_sdk_beui::BeuiRoot for GameModuleRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Loaded>
                    <ModuleView editor={editor} />
                </Loaded>
            </Root>
        }
    }

    #[component]
    fn Creation(creation: Creation) -> NodeId {
        view! {
            <ContentFileCreation
                creation
                title="New Game Module"
                id_prefix="game-module"
                filter={filter()}
                import={imported}
            />
        }
    }

    fn intrinsic_size() -> Option<Vec2> {
        Some(INTRINSIC_SIZE)
    }
}

pub(crate) fn filter() -> FileFilter {
    FileFilter::new(
        "Game modules",
        GameModuleFile::FILE_EXTENSIONS,
        GameModuleFile::MIME_TYPES,
    )
}

/// A game module of the file picked, its bytes left where the host stored them: one that does
/// not load says why in its editor (`game-module.error`).
pub(crate) fn imported(file: StoredFile) -> Result<GameModuleContent, String> {
    Ok(GameModuleFile::from_stored(file.name, file.stored))
}
