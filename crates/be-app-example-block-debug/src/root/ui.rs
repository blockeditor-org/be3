use std::collections::HashSet;

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockQuery, ChildBlock, ChildLayer, ChildMode, ChildTarget, Editor};

use super::entries::{self, Row};

const PADDING: Space = Space::Md;
const ROW_SPACING: Space = Space::Xs2;
const WARNING: &str =
    "Changing this data by hand can corrupt the block, so that its editors can no longer open it.";

#[component]
pub fn BlockDebug(editor: Editor) -> NodeId {
    let head = editor.stored_head(editor.block_id());
    let listed = editor.watch_blocks(BlockQuery::Block(editor.block_id()));
    let known = editor.block_types_known();
    let roots = create_memo(move || {
        known.track();
        let types = editor.block_types();
        let info =
            listed.with(|listed| listed.as_ref().ok().and_then(|list| list.first().cloned()));
        vec![
            entries::block(info.as_ref(), types.as_ref()),
            head.with(|head| entries::content(head.as_ref().unwrap_or(&Ok(None)), types.as_ref())),
        ]
    });
    let toggled = create_signal(HashSet::<String>::new());
    // Editing waits behind a warning, dismissed for as long as this view is open.
    let editable = editor.editable();
    let unlocked = create_signal(false);
    let warning = create_memo(move || {
        (editable.get() && !unlocked.get()).then(|| WARNING.to_owned())
    });
    let hinted = create_memo(move || editable.get() && unlocked.get());
    let editing = create_signal(None::<String>);
    let rows = create_memo(move || {
        roots.with(|roots| toggled.with(|toggled| entries::rows(roots, toggled)))
    });
    let keys = create_memo(move || {
        rows.with(|rows| rows.iter().map(|row| row.path.clone()).collect::<Vec<_>>())
    });
    let item = Func::new(move |path: String| {
        rows.with(|rows| {
            rows.iter()
                .find(|row| row.path == path)
                .map_or_else(TreeItem::default, |row: &Row| TreeItem {
                    // What the edit field starts from: the value alone.
                    label: match editing.with(|editing| editing.as_ref() == Some(&path)) {
                        true => row.value.clone(),
                        false => row.label.clone(),
                    },
                    depth: row.depth,
                    expandable: row.expandable,
                    expanded: row.expanded,
                })
        })
    });
    let start = move |path: String| {
        let may = editable.get_untracked()
            && unlocked.get_untracked()
            && rows.with_untracked(|rows| rows.iter().any(|row| row.path == path && row.at.is_some()));
        if may {
            editing.set(Some(path));
        }
    };
    // Why the last value typed was not taken: it could not be written where it was typed
    // (`unwritten`), or the block's replica refused the edit sent as `sent`
    // (`Editor::edited_toward`). Shown until dismissed or another value is typed.
    let unwritten = create_signal(None::<String>);
    let sent = create_signal(None::<u64>);
    let answers = editor.edited_toward();
    let failed = create_memo(move || {
        unwritten.get().or_else(|| {
            let id = sent.get()?;
            answers.with(|answers| match answers.get(&id) {
                Some(Err(why)) => Some(format!("That change was not made: {why}.")),
                _ => None,
            })
        })
    });
    // The value typed goes to the block as an edit of the type's own (`edit_content_toward`),
    // so undo and sync take it as any other.
    let commit = move |(path, typed): (String, String)| {
        editing.set(None);
        let at = rows.with_untracked(|rows| {
            rows.iter()
                .find(|row| row.path == path)
                .and_then(|row| row.at.clone())
        });
        let edited = at.and_then(|at| {
            head.with_untracked(|head| match head {
                Ok(Ok(Some(content))) => entries::replaced(&content.bytes, &at, &typed),
                _ => None,
            })
        });
        match edited {
            Some((base, wanted)) => {
                unwritten.set(None);
                sent.set(Some(editor.host().edit_content_toward(base, wanted)));
            }
            None => {
                sent.set(None);
                unwritten.set(Some(
                    "That change was not made: the content no longer holds that value.".to_owned(),
                ));
            }
        }
    };
    // The block's first child, in an editor of its own: a block is never placed inside itself.
    let children = editor.watch_blocks(BlockQuery::Children(editor.block_id()));
    let target = create_memo(move || {
        children.with(|listed| {
            listed
                .as_ref()
                .ok()
                .and_then(|list| list.first())
                .map(|info| {
                    // Never this editor: a child placed with the editor holding it shares its view.
                    let types = editor.block_types();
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
                <Preview editor target />
            </Frame>
            <Banner
                message={warning}
                tone=BannerTone::Warning
                id="block-debug.warning"
                dismiss_label="Edit anyway"
                on_dismiss={move || unlocked.set(true)}
            />
            <Banner
                message={failed}
                id="block-debug.refused"
                on_dismiss={move || {
                    unwritten.set(None);
                    sent.set(None);
                }}
            />
            <Show value={hinted}>
                <Frame padding={Padding::symmetric(PADDING, Space::Xs)}>
                    <Text style=TextStyle::CAPTION color=TextColor::Muted>
                        "Double-click a value, or press F2 on it, to change it."
                    </Text>
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <Tree
                    keys={keys}
                    item={item}
                    selected={None}
                    editing={editing}
                    on_open={start}
                    on_edit={start}
                    on_rename={commit}
                    on_cancel_edit={move |_: String| editing.set(None)}
                    spacing=ROW_SPACING
                    padding=PADDING
                    row_test_id={Func::new(|path: String| format!("block-debug.{path}"))}
                    on_select={move |_: String| {}}
                    on_expand={move |(path, _): (String, bool)| {
                        toggled.update(|toggled| {
                            if !toggled.insert(path.clone()) {
                                toggled.remove(&path);
                            }
                        });
                    }}
                    // The key, kept beside the field while the value is changed.
                    leading={move |face: TreeRowFace<String>| {
                        let key = row_text(rows, face.key, |row| row.key.clone());
                        view! {
                            <Text style=TextStyle::CODE>{key}</Text>
                        }
                    }}
                >|face: TreeRowFace<String>| {
                    let value = row_text(rows, face.key, |row| row.value.clone());
                    view! {
                        <Text style=TextStyle::CODE color=TextColor::Muted>{value}</Text>
                    }
                }</Tree>
            </ListItem>
        </List>
    }
}

/// What `read` takes of the row at `path`, as it changes.
fn row_text(rows: Memo<Vec<Row>>, path: String, read: impl Fn(&Row) -> String + 'static) -> Memo<String> {
    create_memo(move || {
        rows.with(|rows| {
            rows.iter()
                .find(|row| row.path == path)
                .map_or_else(String::new, &read)
        })
    })
}

/// The block's first child in its own editor, in a popover: a child placed above an anchored
/// view, which every host shows over it (guides/running/web.md, Apps on the page).
#[component]
fn Preview(editor: Editor, target: Memo<Option<ChildTarget>>) -> NodeId {
    view! {
        <Popover label="Preview" @test_id={"block-debug.preview"}>|_|
            <Frame width={Length::Size(PREVIEW.0)} height={Length::Size(PREVIEW.1)}>
                <ChildBlock
                    editor
                    block={target}
                    mode=ChildMode::Live
                    layer=ChildLayer::Above
                    @test_id={"block-debug.preview.child"}
                />
            </Frame>
        </Popover>
    }
}

/// This app's editor (manifest.json).
const DEBUG_EDITOR: uuid::Uuid = uuid::uuid!("777b1dfa-5369-402e-b22d-7eb56877ad4d");

const PREVIEW: (Size, Size) = (Size::Custom(280.0), Size::Custom(180.0));
