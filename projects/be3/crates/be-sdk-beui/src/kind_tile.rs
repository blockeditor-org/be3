use be_sdk::toolkit::Toolkit;
use be_sdk_ui::BlockTypes;
use beui::reactive::*;
use beui::styled::IconTile;
use beui::{Color32, NodeId};

use crate::{Editor, LiveExt};

/// The icon and colour of the kind of block `editor` is on, which an empty page of it shows over
/// what it says.
#[component]
pub fn KindTile(editor: Editor) -> NodeId {
    let kind = create_memo(move || {
        let types = editor.block_types().get();
        let of = Toolkit::of(editor).block_type();
        of.map_or((None, None), |of| (types.icon(of), types.color(of)))
    });
    view! {
        <IconTile
            glyph={move || kind.get().0}
            color={move || kind.get().1.map(|[r, g, b]| Color32::from_rgb(r, g, b))}
        />
    }
}
