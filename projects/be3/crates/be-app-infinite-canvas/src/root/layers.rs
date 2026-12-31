use std::ops::Range;

use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::drag::Carry;
use be_sdk_beui::beui::icons::{ICON_EYE, ICON_EYE_OFF};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{KeyAt, KeyPhase, NodeId};
use be_type_infinite_canvas::{CanvasEntity, CanvasShape};
use beui::{Align, Direction};
use uuid::Uuid;

use crate::geometry::entity_kind_label;

use super::state::CanvasState;

/// The rows of the panel: what lies on top first, and what a thing holds beneath it.
#[derive(Default, PartialEq)]
struct Rows {
    ids: Vec<Uuid>,
    nested: HashMap<Uuid, Nested>,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Nested {
    depth: usize,
    holds: bool,
}

impl Rows {
    /// Of the entities `nested`, in the order they are drawn, each with how many others hold it,
    /// but for what those `collapsed` hold. `draft` is on top of what its holder holds.
    fn new(
        nested: &[(Uuid, usize)],
        draft: Option<(Uuid, Option<Uuid>)>,
        collapsed: &HashSet<Uuid>,
    ) -> Self {
        // Where what each holds ends.
        let mut ends = vec![nested.len(); nested.len()];
        let mut open: Vec<usize> = Vec::new();
        for (at, (_, depth)) in nested.iter().enumerate() {
            for closed in open.drain((*depth).min(open.len())..) {
                ends[closed] = at;
            }
            open.push(at);
        }
        let mut rows = Self::default();
        rows.add(nested, &ends, draft, collapsed, 0..nested.len(), None);
        rows
    }

    fn add(
        &mut self,
        nested: &[(Uuid, usize)],
        ends: &[usize],
        draft: Option<(Uuid, Option<Uuid>)>,
        collapsed: &HashSet<Uuid>,
        within: Range<usize>,
        holder: Option<Uuid>,
    ) {
        let depth = holder.map_or(0, |holder| self.nested[&holder].depth + 1);
        if let Some((draft, _)) = draft.filter(|(_, held_by)| *held_by == holder) {
            self.push(draft, depth, false);
        }
        let next = |at: &usize| Some(ends[*at]).filter(|end| *end < within.end);
        let siblings: Vec<usize> =
            std::iter::successors(Some(within.start).filter(|at| *at < within.end), next).collect();
        for at in siblings.into_iter().rev() {
            let (id, _) = nested[at];
            let held = at + 1..ends[at];
            let holds = !held.is_empty() || draft.is_some_and(|(_, held_by)| held_by == Some(id));
            self.push(id, depth, holds);
            if holds && !collapsed.contains(&id) {
                self.add(nested, ends, draft, collapsed, held, Some(id));
            }
        }
    }

    fn push(&mut self, id: Uuid, depth: usize, holds: bool) {
        self.ids.push(id);
        self.nested.insert(id, Nested { depth, holds });
    }
}

#[component]
pub(crate) fn CanvasLayers(state: CanvasState) -> NodeId {
    let entities = state.entities;
    let collapsed = create_signal(HashSet::<Uuid>::default());
    let drafted = create_memo(move || {
        let id = entities.drafted().get()?;
        Some((id, entities.named(id).and_then(|draft| draft.holder())))
    });
    let rows = create_memo(move || {
        entities.nested().with(|nested| {
            let written = |(id, _): &(Uuid, _)| nested.iter().any(|(written, _)| written == id);
            let draft = drafted.get().filter(|draft| !written(draft));
            collapsed.with(|collapsed| Rows::new(nested, draft, collapsed))
        })
    });
    let ids = create_memo(move || rows.with(|rows| rows.ids.clone()));
    let empty = create_memo(move || ids.with(Vec::is_empty));
    let nested =
        move |id: Uuid| rows.with(|rows| rows.nested.get(&id).copied().unwrap_or_default());
    let item = move |id: Uuid| {
        let holds = nested(id).holds;
        let entity = entities.named(id);
        CollectionItem {
            label: (entity.as_ref())
                .map(|entity| layer_label(&state, entity))
                .unwrap_or_default(),
            description: match entity.is_some_and(|entity| entity.is_hidden()) {
                true => "Hidden".to_owned(),
                false => String::new(),
            },
            expandable: holds,
            expanded: holds && collapsed.with(|collapsed| !collapsed.contains(&id)),
            ..CollectionItem::default()
        }
    };
    let selected = create_memo(move || {
        (state.selection).with(|selection| selection.iter().copied().collect::<Vec<Uuid>>())
    });
    let current = create_memo(move || {
        selected.with(|selected| match selected[..] {
            [id] => Some(id),
            _ => None,
        })
    });
    let ancestors = move |id: Uuid| -> Vec<Uuid> {
        entities.nested().track();
        entities.holders_untracked(id)
    };
    let expand = move |ids: &[Uuid], expanded: bool| {
        collapsed.update(|collapsed| {
            for id in ids {
                match expanded {
                    true => _ = collapsed.remove(id),
                    false => _ = collapsed.insert(*id),
                }
            }
        });
    };
    let editable = move || untrack(|| state.editor().editable().get());
    // The panel has the topmost first, the canvas last.
    let placing = move |carried: &Layers, drop: &RowDrop<Uuid>| {
        let moved: Vec<Uuid> = carried.0.iter().rev().copied().collect();
        match *drop {
            RowDrop::Into(holder) => state.placing(&moved, Some(holder), None),
            RowDrop::Among { parent, after } => state.placing(&moved, parent, after),
        }
    };
    let drops = RowDrops::new(
        move |carried: &Layers| {
            let carried = carried.clone();
            move |drop: &RowDrop<Uuid>| placing(&carried, drop).is_some()
        },
        move |carried: Layers, drop: RowDrop<Uuid>| {
            if let Some(operation) = placing(&carried, &drop) {
                state.hold(operation);
                state.select_all_of(&carried.0);
            }
        },
    );
    let panel = NodeRef::new();
    on_key(
        KeyAt::Node(panel),
        KeyPhase::Bubble,
        KeyReveal::Nothing,
        move |event| event.press().is_some_and(|press| state.delete_key(press)),
    );
    view! {
        <Frame @node_ref={&panel}>
            <Show
                value={move || !empty.get()}
                fallback={|| view! {
                    <EmptyState title="Nothing on the canvas yet." />
                }}
            >
                <Collection
                    label="Layers"
                    item
                    current
                    selected
                    on_select={move |ids: Vec<Uuid>| state.select_all_of(&ids)}
                    drag={move |ids: Vec<Uuid>| editable().then(|| Carry::new(Layers(ids)))}
                    drops={vec![drops.clone()]}
                >||
                    <CollectionTree
                        @test_id={"infinite-canvas.layers"}
                        keys={ids}
                        depth={move |id: Uuid| nested(id).depth}
                        ancestors
                        padding=Space::Xs
                        entry_test_id={|id: Uuid| format!("infinite-canvas.layer.{id}")}
                        reveal_test_id={"infinite-canvas.layers.reveal".to_owned()}
                        on_expand={move |(id, expanded): (Uuid, bool)| expand(&[id], expanded)}
                        on_reveal={move |id: Uuid| expand(&ancestors(id), true)}
                    >|row: CollectionEntryHandle<Uuid>|
                        <LayerRow state row />
                    </CollectionTree>
                </Collection>
            </Show>
        </Frame>
    }
}

/// What a drag of rows carries, from the top one down.
#[derive(Clone)]
struct Layers(Vec<Uuid>);

#[component]
fn LayerRow(state: CanvasState, row: CollectionEntryHandle<Uuid>) -> NodeId {
    let id = row.key;
    let entity = create_memo(move || state.entities.watch(id.get()).drawn().get());
    let label = create_memo(move || row.item.with(|item| item.label.clone()));
    let hidden = create_memo(move || {
        entity.with(|entity| entity.as_ref().is_some_and(|entity| entity.hidden))
    });
    let glyph = create_memo(move || match hidden.get() {
        true => ICON_EYE_OFF,
        false => ICON_EYE,
    });
    let toggle_label = create_memo(move || match hidden.get() {
        true => "Show".to_owned(),
        false => "Hide".to_owned(),
    });
    let shows = create_memo(move || {
        entity.with(|entity| entity.as_ref().is_none_or(|entity| !entity.is_hidden()))
    });
    let text = create_memo(move || match !shows.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let named = create_memo(move || format!("infinite-canvas.layer.{}.visibility", id.get()));
    let toggle = move || state.set_hidden(id.get_untracked(), !hidden.get_untracked());
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <ListItem grow=1.0>
                <Text color={text}>{label}</Text>
            </ListItem>
            <Interactive capture_presses=true>
                <Toolbar>||
                    <Button
                        icon_only=true
                        glyph={glyph}
                        label={toggle_label}
                        @test_id={named}
                        on_click={toggle}
                    />
                </Toolbar>
            </Interactive>
        </List>
    }
}

pub(super) fn layer_label(state: &CanvasState, entity: &CanvasEntity) -> String {
    let text = entity.text.to_str_lossy();
    let written = text.lines().next().filter(|line| !line.trim().is_empty());
    match (entity.shape, written, entity.block) {
        (_, Some(line), _) => line.to_owned(),
        (CanvasShape::Text, None, _) => entity.placeholder.clone(),
        (shape, None, Some(block)) if shape.embeds_block() => state
            .label_of(block)
            .map(|label| label.name)
            .unwrap_or_else(|| entity_kind_label(entity).to_owned()),
        _ => entity_kind_label(entity).to_owned(),
    }
}
