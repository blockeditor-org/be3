use std::collections::HashSet;

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, NodeId};
use be_sdk_beui::{BlockQuery, ChildBlock, ChildLayer, ChildMode, ChildTarget, Editor, LiveExt};

use super::entries::{self, Row};

const PADDING: Space = Space::Md;

#[component]
pub fn BlockDebug(editor: Editor) -> NodeId {
    let head = editor.stored_head(editor.block_id()).signal();
    let listed = editor.blocks(BlockQuery::Block(editor.block_id())).signal();
    let roots = create_memo(move || {
        let types = editor.block_types().get();
        let info =
            listed.with(|listed| listed.as_ref().ok().and_then(|list| list.first().cloned()));
        vec![
            entries::block(info.as_ref(), types.as_ref()),
            head.with(|head| entries::content(head.as_ref().unwrap_or(&Ok(None)), types.as_ref())),
        ]
    });
    let toggled = create_signal(HashSet::<String>::new());
    let rows = create_memo(move || {
        roots.with(|roots| toggled.with(|toggled| entries::rows(roots, toggled)))
    });
    let keys = create_memo(move || {
        rows.with(|rows| rows.iter().map(|row| row.path.clone()).collect::<Vec<_>>())
    });
    let item = Func::new(move |path: String| {
        rows.with(|rows| {
            rows.iter().find(|row| row.path == path).map_or_else(
                CollectionItem::default,
                |row: &Row| CollectionItem {
                    label: row.label.clone(),
                    expandable: row.expandable,
                    expanded: row.expanded,
                    ..CollectionItem::default()
                },
            )
        })
    });
    let depth = Func::new(move |path: String| {
        rows.with(|rows| {
            let row = rows.iter().find(|row| row.path == path);
            row.map_or(0, |row| row.depth)
        })
    });
    // The block's first child, in an editor of its own: a block is never placed inside itself.
    let children = editor
        .blocks(BlockQuery::Children(editor.block_id()))
        .signal();
    let target = create_memo(move || {
        children.with(|listed| {
            listed
                .as_ref()
                .ok()
                .and_then(|list| list.first())
                .map(|info| {
                    // Never this editor: a child placed with the editor holding it shares its view.
                    let types = editor.block_types().get();
                    ChildTarget {
                        editor: types
                            .editors_for(info.block_type, None)
                            .into_iter()
                            .map(|entry| entry.editor)
                            .find(|chosen| *chosen != DEBUG_EDITOR),
                        ..ChildTarget::new(info.id, info.block_type)
                    }
                })
        })
    });
    view! {
        <List spacing=Space::None>
            <Frame padding={Padding::symmetric(PADDING, Space::Xs)}>
                <List direction=Direction::Horizontal spacing=Space::Sm>
                    <Preview editor target />
                    <Notice editor />
                </List>
            </Frame>
            <ListItem grow=1.0>
                <Collection item={item}>||
                    <CollectionTree
                        keys={keys}
                        depth
                        padding=PADDING
                        entry_test_id={Func::new(|path: String| format!("block-debug.{path}"))}
                        on_expand={move |(path, _): (String, bool)| {
                            toggled.update(|toggled| {
                                if !toggled.insert(path.clone()) {
                                    toggled.remove(&path);
                                }
                            });
                        }}
                    >|item: CollectionEntryHandle<String>| {
                        let label = create_memo(move || {
                            let path = item.key.get();
                            rows.with(|rows| {
                                rows.iter()
                                    .find(|row| row.path == path)
                                    .map_or_else(String::new, |row| row.label.clone())
                            })
                        });
                        view! {
                            <Text style=TextStyle::CODE>{label}</Text>
                        }
                    }</CollectionTree>
                </Collection>
            </ListItem>
        </List>
    }
}

/// The block's first child in its own editor, in a popover: a child placed above an anchored
/// view, which every host shows over it (projects/be3/guides/running/web.md, Apps on the page).
#[component]
fn Preview(editor: Editor, target: Memo<Option<ChildTarget>>) -> NodeId {
    view! {
        <Button label="Preview" @test_id={"block-debug.preview"}>|_|
            <Frame width={Length::Size(PREVIEW.0)} height={Length::Size(PREVIEW.1)}>
                <ChildBlock
                    editor
                    block={target}
                    mode=ChildMode::Live
                    layer=ChildLayer::Above
                    @test_id={"block-debug.preview.child"}
                />
            </Frame>
        </Button>
    }
}

/// Has the host say something with a button, whose presses it counts.
#[component]
fn Notice(editor: Editor) -> NodeId {
    let answered = create_signal(0);
    let ask = move |()| {
        editor.offer("Knock knock", "Answer", move || {
            answered.update(|answered| *answered += 1)
        });
    };
    let label = create_memo(move || format!("Notice, {} answered", answered.get()));
    view! {
        <Button label @test_id={"block-debug.notice"} on_click={ask} />
    }
}

/// This app's editor (manifest.json).
const DEBUG_EDITOR: uuid::Uuid = uuid::uuid!("777b1dfa-5369-402e-b22d-7eb56877ad4d");

const PREVIEW: (Size, Size) = (Size::Custom(280.0), Size::Custom(180.0));
