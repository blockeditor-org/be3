use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::dock::{DockPane, DockSplit, DockTab, Docking};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign};
use be_sdk_beui::{
    BlockList, BlockParent, BlockQuery, ContentFileReplace, Editor, EditorExt, LiveExt, NewBlock,
    OpenRequest, Press,
};
use be_type_deterministic_game::{DeterministicGame, DeterministicGameContent, GameModuleContent};
use beui::Align;
use tabletop_host::Game;

use super::{filter, imported};
const PADDING: Space = Space::Lg;
const SPACING: Space = Space::Md;

#[derive(Clone, Default, PartialEq)]
enum Loaded {
    #[default]
    Loading,
    Named(String),
    Failed(String),
}

/// Makes a game of the module, in the first of `holders`, the blocks that hold the module, that
/// is a folder this account may change, and opens it.
fn new_game(editor: Editor, holders: &BlockList) {
    let kinds = editor.block_types().get();
    let mut holders = holders.get().unwrap_or_default().into_iter();
    let folder = holders
        .find(|holder| kinds.press(holder.block_type) == Press::Zoom && holder.access.can_edit());
    let game = editor.create_placed(NewBlock::of(
        &DeterministicGameContent::new(&DeterministicGame::of(editor.block_id())),
        folder.map_or(BlockParent::Unfiled, |folder| BlockParent::Block(folder.id)),
    ));
    editor.open(OpenRequest::of(
        game,
        DeterministicGameContent::CONTENT_TYPE,
    ));
}

#[component]
pub fn ModuleView(editor: Editor) -> NodeId {
    let module = editor.content_signal::<GameModuleContent>(editor.block_id());
    let payload = module.payload();
    let loaded = create_memo(move || match payload.get() {
        Err(Pending::Loading) => Loaded::Loading,
        Err(Pending::Failed(error)) => Loaded::Failed(error),
        Ok(data) => match Game::load(&data) {
            Ok(game) => Loaded::Named(game.name().to_owned()),
            Err(error) => Loaded::Failed(error),
        },
    });
    let source = module.project(|module| module.header().source_name.clone());
    let size = create_memo(move || payload.get().map_or(0, |data| data.len()));
    let bytes = create_memo(move || format!("{} bytes", size.get()));

    let holders = store(editor.blocks(BlockQuery::Parents(editor.block_id())));
    let begin = move || untrack(|| holders.with(|holders| new_game(editor, holders)));
    let playable = create_memo(move || loaded.with(|it| matches!(it, Loaded::Named(_))));
    let content = NodeRef::new();
    editor.frame(&content);
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab>
                        <Frame @node_ref={&content} padding=PADDING>
                            <List spacing=SPACING>
                                <Dynamic value={loaded}>|loaded: Loaded| {
                                    match loaded {
                                    Loaded::Named(name) => view! {
                                        <Text
                                            style=TextStyle::HEADING
                                            align=TextAlign::Center
                                            @test_id={"game-module.name"}
                                        >
                                            {name}
                                        </Text>
                                    },
                                    Loaded::Failed(reason) => view! {
                                        <Text
                                            align=TextAlign::Center
                                            color=TextColor::Danger
                                            @test_id={"game-module.error"}
                                        >
                                            {reason}
                                        </Text>
                                    },
                                    Loaded::Loading => view! {
                                        <LoadingState label="Loading the game" />
                                    },
                                    }
                                }</Dynamic>
                                <Text align=TextAlign::Center>{source}</Text>
                                <Text style=TextStyle::CAPTION align=TextAlign::Center>
                                    {bytes}
                                </Text>
                                <Show value={playable}>
                                    <List spacing=SPACING align=Align::Center>
                                        <Button
                                            label="New game"
                                            role=ButtonRole::Primary
                                            @test_id={"game-module.new-game"}
                                            on_click={begin}
                                        />
                                    </List>
                                </Show>
                            </List>
                        </Frame>
                    </DockTab>
                </DockPane>
                <DockPane chrome=true>
                    <DockTab title="Game module">
                        <ContentFileReplace
                            editor
                            label="Replace module…"
                            id_prefix="game-module"
                            filter={filter()}
                            import={imported}
                        />
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}
