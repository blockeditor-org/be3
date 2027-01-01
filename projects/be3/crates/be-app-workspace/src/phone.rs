use std::cell::RefCell;

use be_sdk_beui::be_block;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::TabId;
use be_sdk_beui::beui::icons::{
    ICON_FILE_PLUS_CORNER, ICON_FOLDER_INPUT, ICON_PENCIL_LINE, ICON_SHARE_2, ICON_TRASH,
    ICON_UNLINK,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::block_menu::{CANT_EDIT, MenuBlock, ask_to_move, delete_blocks};
use be_sdk_beui::moving::Done;
use be_sdk_beui::{BlockInfo, BlockParent, EditorExt, PickAnchor};
use uuid::Uuid;

use be_sdk_beui::beui::TextAlign;
use be_sdk_shell::{
    Refs, TabInfo, TabItem, Watched, Workspace, menu_block, read_info, unlink_permission,
};
use beui::{Align, Direction};

const SHEET_PADDING: Space = Space::Lg;
const SECTION_PADDING: Space = Space::Md;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhoneSheet {
    Closed,
    Details(TabId),
}

#[component]
pub(crate) fn DetailsSheet(workspace: Workspace, sheet: Signal<PhoneSheet>) -> NodeId {
    let open = create_memo(move || sheet.get() != PhoneSheet::Closed);
    // Its tab until it has slid out, or another is asked for.
    let shown = create_memo(move |last: Option<&Option<TabId>>| match sheet.get() {
        PhoneSheet::Details(shown) => Some(shown),
        PhoneSheet::Closed => last.copied().flatten(),
    });
    view! {
        <ModalSheet
            open
            detent=Detent::Middle
            on_dismiss={move || sheet.set(PhoneSheet::Closed)}
        >
            <List spacing=Space::None>
                <Dynamic
                    value={shown}
                    fallback=()
                >|tab: TabId|
                    <ListItem grow=1.0>
                        <DetailsBody workspace sheet tab />
                    </ListItem>
                </Dynamic>
            </List>
        </ModalSheet>
    }
}

#[component]
fn DetailsBody(workspace: Workspace, sheet: Signal<PhoneSheet>, tab: TabId) -> NodeId {
    let info = create_signal(None::<TabInfo>);
    let watched = RefCell::new(Watched::default());
    create_effect(move || {
        info.set(read_info(&workspace, tab, &watched));
    });
    let name = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .map(|info| workspace.label(info.item.id, info.item.block_type).name)
                .unwrap_or_default()
        })
    });
    let glyph = create_memo(move || {
        info.with(|info| {
            info.as_ref().and_then(|info| {
                be_sdk_beui::label_glyph(&workspace.label(info.item.id, info.item.block_type))
            })
        })
    });
    let kind = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .map(|info| info.type_name.clone())
                .unwrap_or_default()
        })
    });
    let block = create_memo(move || {
        info.with(|info| {
            let info = info.as_ref()?;
            let block = workspace.info(info.item.id)?;
            Some(menu_block(&workspace, &block, info.container))
        })
    });
    let is = move |may: fn(&MenuBlock) -> bool| {
        create_memo(move || block.with(|block| block.as_ref().is_some_and(may)))
    };
    let why = move |not: WhyNot| move || why_not(block, not).unwrap_or_default().to_owned();
    let fixed: WhyNot = |block| (!block.can_edit).then_some(CANT_EDIT);
    let editable = is(|block| block.access.can_edit());
    let linked = is(|block| block.is_reference);
    let editor = workspace.editor();
    let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
    let deletable = create_memo(move || {
        let mine = block.with(|block| block.as_ref().is_some_and(|block| block.id == my_files));
        linked.get() || editable.get() && !mine
    });
    let manages = is(|block| block.access.can_manage());
    let shareable = create_memo(move || editor.offers_share() && manages.get());
    let unlinkable = create_memo(move || {
        let container = info.with(|info| info.as_ref().and_then(|info| info.container));
        linked.get() && unlink_permission(&workspace, container).is_ok()
    });
    let references = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .map(|info| info.references.clone())
                .unwrap_or_default()
        })
    });
    let backrefs = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .map(|info| info.backrefs.clone())
                .unwrap_or_default()
        })
    });
    let act = move |act: fn(Workspace, MenuBlock)| {
        sheet.set(PhoneSheet::Closed);
        if let Some(block) = block.get_untracked() {
            act(workspace, block);
        }
    };
    let new_here = move || {
        let Some(id) = info.with_untracked(|info| info.as_ref().map(|info| info.item.id)) else {
            return;
        };
        sheet.set(PhoneSheet::Closed);
        workspace.new_file_near(id);
    };
    view! {
        <Frame padding=SECTION_PADDING>
            <List spacing=Space::None>
                <Frame padding={Padding::symmetric(SHEET_PADDING, SECTION_PADDING)}>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg>
                        <Text color=TextColor::Accent align=TextAlign::Center>
                            <Icon glyph={glyph} />
                        </Text>
                        <ListItem grow=1.0>
                            <List spacing=Space::Xs2>
                                <Text style=TextStyle::HEADING>{name}</Text>
                                <Text style=TextStyle::CAPTION>{kind}</Text>
                            </List>
                        </ListItem>
                    </List>
                </Frame>
                <ActionRow
                    @test_id={"workspace.details.new"}
                    label="New file here"
                    glyph=ICON_FILE_PLUS_CORNER
                    on_click={new_here}
                />
                <Show value={editable}>
                    <ActionRow
                        @test_id={"workspace.details.rename"}
                        label="Rename"
                        glyph=ICON_PENCIL_LINE
                        detail={why(fixed)}
                        disabled={move || why_not(block, fixed).is_some()}
                        on_click={move || act(|workspace, block| {
                            workspace.editor().rename_block(block.id, PickAnchor::Centre);
                        })}
                    />
                    <ActionRow
                        @test_id={"workspace.details.move"}
                        label="Move…"
                        glyph=ICON_FOLDER_INPUT
                        detail={why(MenuBlock::stays)}
                        disabled={move || why_not(block, MenuBlock::stays).is_some()}
                        on_click={move || act(|workspace, block| {
                            let editor = workspace.editor();
                            let told = Callback::new(move |done: Done| done.tell_alone(editor));
                            ask_to_move(editor, &[block], told);
                        })}
                    />
                </Show>
                <Show value={shareable}>
                    <ActionRow
                        @test_id={"workspace.details.share"}
                        label="Share"
                        glyph=ICON_SHARE_2
                        on_click={move || act(|workspace, block| workspace.share(block.id))}
                    />
                </Show>
                <Show value={unlinkable}>
                    <ActionRow
                        @test_id={"workspace.details.unlink"}
                        label="Unlink"
                        glyph=ICON_UNLINK
                        on_click={move || act(|workspace, block| {
                            if let BlockParent::Block(container) = block.source {
                                workspace.editor().unlink_block(block.id, container);
                            }
                        })}
                    />
                </Show>
                <Show value={deletable}>
                    <ActionRow
                        @test_id={"workspace.details.delete"}
                        label={move || match linked.get() {
                            true => "Remove link".to_owned(),
                            false => "Delete".to_owned(),
                        }}
                        glyph=ICON_TRASH
                        detail={why(MenuBlock::kept)}
                        disabled={move || why_not(block, MenuBlock::kept).is_some()}
                        danger=true
                        on_click={move || act(|workspace, block| {
                            let editor = workspace.editor();
                            delete_blocks(editor, &[block]).tell_alone(editor);
                        })}
                    />
                </Show>
                <RelatedBlocks
                    workspace={workspace}
                    sheet
                    title="References"
                    refs={references}
                    named="workspace.details.reference"
                />
                <RelatedBlocks
                    workspace={workspace}
                    sheet
                    title="Referenced by"
                    refs={backrefs}
                    named="workspace.details.backref"
                />
            </List>
        </Frame>
    }
}

/// Why something is not done to a block now, if it isn't.
type WhyNot = fn(&MenuBlock) -> Option<&'static str>;

fn why_not(block: Memo<Option<MenuBlock>>, not: WhyNot) -> Option<&'static str> {
    block.with(|block| block.as_ref().map_or(Some(CANT_EDIT), not))
}

#[component]
fn RelatedBlocks(
    workspace: Workspace,
    sheet: Signal<PhoneSheet>,
    title: String,
    refs: Memo<Refs>,
    named: String,
) -> NodeId {
    let ids = create_memo(move || {
        refs.with(|refs| refs.list.iter().map(|info| info.id).collect::<Vec<Uuid>>())
    });
    view! {
        <List spacing=Space::None>
            <Show value={move || !ids.with(Vec::is_empty)}>|| {
                let title = title.clone(); view! {
                    <Frame padding={Padding::symmetric(SHEET_PADDING, SECTION_PADDING)}>
                        <Text style=TextStyle::CAPTION>{title}</Text>
                    </Frame>
                }
            }</Show>
            <ForEach value={ids}>|id: Uuid| {
                let reference = create_memo(move || {
                    refs.with(|refs| refs.list.iter().find(|info| info.id == id).cloned())
                });
                let named = format!("{named}.{id}");
                view! {
                    <RelatedRow workspace sheet reference named />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn RelatedRow(
    workspace: Workspace,
    sheet: Signal<PhoneSheet>,
    reference: Memo<Option<BlockInfo>>,
    named: String,
) -> NodeId {
    let label = create_memo(move || {
        let types = workspace.types();
        reference.with(|reference| {
            reference
                .as_ref()
                .map(|reference| reference.label(types.as_ref()))
        })
    });
    let opening = move || {
        let Some(reference) = reference.get_untracked() else {
            return;
        };
        sheet.set(PhoneSheet::Closed);
        let via = reference.parent.and_then(BlockParent::block);
        workspace.open(TabItem::new(reference.id, reference.block_type), via);
    };
    view! {
        <ActionRow
            @test_id={named}
            label={move || label.get().map(|label| label.name).unwrap_or_default()}
            glyph={move || label.with(|label| label.as_ref().and_then(be_sdk_beui::label_glyph))}
            detail={move || {
                let deleted = reference.with(|reference| {
                    reference
                        .as_ref()
                        .is_some_and(|reference| reference.deleted)
                });
                match deleted {
                    true => "In Recently Deleted".to_owned(),
                    false => String::new(),
                }
            }}
            on_click={opening}
        />
    }
}
