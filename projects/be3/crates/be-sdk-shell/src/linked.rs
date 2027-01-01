use be_sdk_beui::be_block_content::VIEW_EDITOR;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_LINK, ICON_UNLINK};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, BlockParent, label_glyph};

use super::menu::unlink_permission;
use super::panel::Refs;
use super::said::Subject;
use super::tab::TabItem;
use super::workspace::Workspace;

#[component]
pub(crate) fn LinkedBar(workspace: Workspace, said: Subject) -> DynamicSegment<ListItem> {
    let info = said.info;
    let backrefs = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .map(|info| places(&info.backrefs))
                .unwrap_or_default()
        })
    });
    let shown = move || {
        info.with(|info| {
            info.as_ref().is_some_and(|info| {
                info.access.can_view()
                    && info.backrefs.state.is_ok()
                    && backrefs.with(|places| places.list.len() > 1)
                    && info.parent.is_some()
            })
        })
    };
    let via_reference = create_memo(move || {
        info.with(|info| {
            info.as_ref().is_some_and(|info| {
                info.container
                    .is_some_and(|container| info.parent != Some(BlockParent::Block(container)))
            })
        })
    });
    let count = create_memo(move || backrefs.with(|places| places.list.len()));
    let caption = create_memo(move || {
        let count = count.get();
        match (via_reference.get(), count.saturating_sub(1)) {
            (true, others) => format!(
                "This block also appears in {others} other place{}. Editing it here changes it everywhere it appears.",
                match others == 1 {
                    true => "",
                    false => "s",
                }
            ),
            (false, _) => format!(
                "This block appears in {count} places. Editing it here changes it everywhere."
            ),
        }
    });
    let permission = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .is_some_and(|info| unlink_permission(&workspace, info.container).is_ok())
        })
    });
    view! {
        <Show value={shown}>
            <Banner glyph=ICON_LINK title={said.titled("Linked block")} caption>
                <Show value={move || !via_reference.get()}>
                    <ReferenceMenu
                        workspace={workspace}
                        name="Show references"
                        empty="No backrefs"
                        refs={backrefs}
                        named="workspace.linked.references"
                    />
                </Show>
                <Show value={via_reference}>
                    <Button
                        @test_id={"workspace.linked.original"}
                        label="Go to original"
                        on_click={move || {
                            let Some(id) = info.with(|info| info.as_ref().map(|info| info.item.id))
                            else {
                                return;
                            };
                            workspace.forget_container(id);
                        }}
                    />
                </Show>
                <Show value={via_reference}>
                    <Button
                        @test_id={"workspace.linked.unlink"}
                        label="Unlink"
                        glyph=ICON_UNLINK
                        disabled={move || !permission.get()}
                        on_click={move || {
                            let Some(info) = info.get_untracked() else {
                                return;
                            };
                            if let Some(container) = info.container {
                                workspace.editor().unlink_block(info.item.id, container);
                            }
                        }}
                    />
                </Show>
            </Banner>
        </Show>
    }
}

fn places(backrefs: &Refs) -> Refs {
    Refs {
        state: backrefs.state.clone(),
        list: backrefs
            .list
            .iter()
            .filter(|block| !block.metadata.contains(&VIEW_EDITOR) && !block.deleted)
            .cloned()
            .collect(),
    }
}

#[component]
pub(crate) fn ReferenceMenu(
    workspace: Workspace,
    name: String,
    empty: String,
    refs: Memo<Refs>,
    named: String,
) -> NodeId {
    let label = create_memo(move || {
        refs.with(|refs| {
            let deleted = refs
                .list
                .iter()
                .filter(|reference| reference.deleted)
                .count();
            match (refs.state.is_ok(), deleted) {
                (false, _) => format!("{name}: …"),
                (true, 0) => format!("{name}: {}", refs.list.len()),
                (true, deleted) => {
                    format!("{name}: {} (+{deleted} deleted)", refs.list.len() - deleted)
                }
            }
        })
    });
    let indices = create_memo(move || refs.with(|refs| (0..refs.list.len()).collect::<Vec<_>>()));
    let nothing_label = create_memo(move || match refs.with(|refs| refs.state.clone()) {
        Ok(()) => empty.clone(),
        Err(Pending::Loading) => "Loading…".to_owned(),
        Err(Pending::Failed(error)) => error,
    });
    let failed =
        create_memo(move || refs.with(|refs| matches!(refs.state, Err(Pending::Failed(_)))));
    let button = NodeRef::new();
    view! {
        <Button
            @node_ref=&button
            @test_id={named}
            label={label}
            menu={view! {
                <ForEach
                    value={indices}
                    fallback={move || view! {
                        <MenuNote label={nothing_label} />
                        <Show value={failed}>
                            <MenuItem
                                label="Try again"
                                on_click={move || workspace.editor().try_again()}
                            />
                        </Show>
                    }}
                >|index: usize| {
                    let reference = create_memo(move || {
                        refs.with(|refs| refs.list.get(index).cloned())
                    });
                    view! {
                        <Place workspace reference />
                    }
                }</ForEach>
            }}
        />
    }
}

/// A place the block appears in, which the press opens.
#[component]
fn Place(workspace: Workspace, reference: Memo<Option<BlockInfo>>) -> MenuItem {
    let label = create_memo(move || {
        let types = workspace.types();
        reference.with(|reference| {
            reference
                .as_ref()
                .map(|reference| reference.label(types.as_ref()))
        })
    });
    let open = move || {
        if let Some(place) = reference.get_untracked() {
            let via = place.parent.and_then(BlockParent::block);
            workspace.open(TabItem::new(place.id, place.block_type), via);
        }
    };
    view! {
        <MenuItem
            label={move || label.get().map(|label| label.name).unwrap_or_default()}
            glyph={move || label.with(|label| label.as_ref().and_then(label_glyph))}
            on_click={open}
        />
    }
}
