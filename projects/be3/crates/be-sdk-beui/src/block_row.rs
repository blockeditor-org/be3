use beui::icons::Glyph;
use std::cell::RefCell;

use be_sdk_ui::{BlockLabel, BlockTypes, Reach};
use beui::reactive::*;
use beui::styled::*;
use beui::{Color32, NodeId};

use crate::{BlockList, BlockQuery, ChildTarget, Editor, LiveExt, OpenRequest};

#[derive(Clone, Default, PartialEq)]
pub struct BlockDisplay {
    pub name: String,
    pub glyph: Option<Glyph>,
    /// The colour its type has, where its glyph is that type's.
    pub color: Option<[u8; 3]>,
    pub type_name: String,
    pub automatic: bool,
    pub resolved: bool,
    pub reach: Reach,
    pub deleted: bool,
}

pub fn label_glyph(label: &BlockLabel) -> Option<Glyph> {
    match label.reach {
        Reach::Open if label.deleted => Some(beui::icons::ICON_TRASH),
        Reach::Open => label.icon,
        Reach::Locked | Reach::NoAccess => Some(beui::icons::ICON_LOCK),
    }
}

/// What a block's icon is drawn in: the `color` it or its type chose.
pub fn block_icon_color(theme: &ThemeStore, color: Option<[u8; 3]>) -> TextColor {
    match color {
        None => TextColor::Muted,
        Some([r, g, b]) => TextColor::Custom(theme.icon_color(Color32::from_rgb(r, g, b))),
    }
}

pub fn watch_block_label(
    editor: Editor,
    target: Memo<Option<ChildTarget>>,
) -> ReadSignal<BlockDisplay> {
    let shown = create_signal(BlockDisplay::default());
    let opened = RefCell::new(None::<(ChildTarget, BlockList)>);
    create_binding(move || {
        let Some(next) = target.get() else {
            opened.borrow_mut().take();
            shown.set(BlockDisplay::default());
            return;
        };
        let mut list = opened.borrow_mut();
        if list.as_ref().is_none_or(|(current, _)| *current != next) {
            *list = Some((next, editor.blocks(BlockQuery::Block(next.id))));
        }
        let info = list
            .as_ref()
            .and_then(|(_, list)| list.get().ok()?.into_iter().next());
        drop(list);
        let types = editor.block_types().get();
        let resolved = info.is_some();
        let label = match &info {
            Some(info) => info.label(types.as_ref()),
            None => BlockLabel::new(types.as_ref(), next.block_type, None, false),
        };
        let display = BlockDisplay {
            glyph: label_glyph(&label),
            color: (label.reach == Reach::Open && !label.deleted)
                .then(|| types.color(next.block_type))
                .flatten(),
            reach: label.reach,
            deleted: label.deleted,
            name: label.name,
            type_name: types
                .display_name(next.block_type)
                .map_or_else(|| next.block_type.to_string(), str::to_owned),
            automatic: label.automatic,
            resolved,
        };
        shown.set(display);
    });
    shown.read_only()
}

/// A block as a row that opens it: its name over `detail`, beside the icon of its type in that
/// type's colour. Without a block it is a row that does nothing and says `fallback`, as one does
/// that is not read yet.
#[component]
pub fn BlockRow(
    editor: Editor,
    block: Prop<Option<ChildTarget>>,
    #[prop(default = String::from("Loading…"))] fallback: Prop<String>,
    #[prop(default = String::new())] detail: Prop<String>,
) -> NodeId {
    let theme = use_theme();
    let target = block.memo();
    let shown = watch_block_label(editor, target);
    let label = move || {
        let name = shown.with(|shown| shown.name.clone());
        match name.is_empty() {
            true => fallback.get(),
            false => name,
        }
    };
    let open = move || {
        if let Some(target) = target.get_untracked() {
            editor.open(OpenRequest::of(target.id, target.block_type));
        }
    };
    view! {
        <ActionRow
            label={label}
            detail
            glyph={move || shown.with(|shown| shown.glyph)}
            glyph_color={move || Some(block_icon_color(&theme, shown.with(|shown| shown.color)))}
            disabled={move || target.with(Option::is_none)}
            on_click={open}
        />
    }
}
