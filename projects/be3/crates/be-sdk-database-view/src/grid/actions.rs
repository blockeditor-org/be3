//! What is done to the cells selected, by keys and from a menu.

use std::rc::Rc;

use be_lib_window_system::clip::Clip;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_DOWN_TO_LINE, ICON_ARROW_RIGHT_TO_LINE, ICON_CLIPBOARD, ICON_COPY,
    ICON_ELLIPSIS, ICON_ERASER, ICON_SCISSORS,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{Action, Button, Chord, MenuItem};
use be_sdk_beui::beui::{Key, NodeId};
use beui::clipboard::{ClipFormat as _, ClipItem};

use crate::table::TableView;

/// One thing that is done to the cells selected.
struct Deed {
    id: &'static str,
    label: &'static str,
    glyph: Glyph,
    keys: Vec<Chord>,
    /// Whether it leaves the cells as they are.
    reads: bool,
    /// Whether it begins another group in a menu.
    separated: bool,
    run: Rc<dyn Fn()>,
}

fn deeds(data: TableView) -> Vec<Deed> {
    let deed = |id, label, glyph, key: Chord, run: Rc<dyn Fn()>| Deed {
        id,
        label,
        glyph,
        keys: vec![key],
        reads: false,
        separated: false,
        run,
    };
    let copies = move || {
        if let Some(cells) = data.copied() {
            let text = ClipItem::text(cells.written());
            copy(Clip::items([cells.to_item(), text]));
        }
    };
    let cuts = move || {
        copies();
        data.clear();
    };
    let pastes = move || {
        // What has the keyboard hears the paste.
        data.keyboard.get().focus();
        request_paste();
    };
    vec![
        deed(
            "cut",
            "Cut",
            ICON_SCISSORS,
            Chord::ctrl(Key::X),
            Rc::new(cuts),
        ),
        Deed {
            reads: true,
            ..deed(
                "copy",
                "Copy",
                ICON_COPY,
                Chord::ctrl(Key::C),
                Rc::new(copies),
            )
        },
        deed(
            "paste",
            "Paste",
            ICON_CLIPBOARD,
            Chord::ctrl(Key::V),
            Rc::new(pastes),
        ),
        Deed {
            separated: true,
            ..deed(
                "fill-down",
                "Fill down",
                ICON_ARROW_DOWN_TO_LINE,
                Chord::ctrl(Key::D),
                Rc::new(move || data.fill_from_first(true)),
            )
        },
        deed(
            "fill-right",
            "Fill right",
            ICON_ARROW_RIGHT_TO_LINE,
            Chord::ctrl(Key::R),
            Rc::new(move || data.fill_from_first(false)),
        ),
        Deed {
            keys: vec![Chord::key(Key::Delete), Chord::key(Key::Backspace)],
            ..deed(
                "clear",
                "Clear",
                ICON_ERASER,
                Chord::key(Key::Delete),
                Rc::new(move || data.clear()),
            )
        },
    ]
}

impl Deed {
    fn enabled(&self, data: TableView) -> Memo<bool> {
        let reads = self.reads;
        create_memo(move || {
            data.area.with(Option::is_some)
                && data.editing.with(Option::is_none)
                && (reads || !data.table_read_only.get())
        })
    }
}

/// Has the keys do them while the keyboard is in the grid, whose scope this is asked in.
pub(super) fn register(data: TableView) {
    for deed in deeds(data) {
        let enabled = deed.enabled(data);
        let run = deed.run;
        let action = Action::new(format!("table.{}", deed.id), deed.label, move || run())
            .glyph(deed.glyph)
            .enabled(enabled);
        let keys = deed.keys.into_iter();
        keys.fold(action, |action, key| action.shortcut(key))
            .register();
    }
}

/// The rows of a menu of the cells selected.
#[component]
pub(super) fn Deeds(data: TableView) -> DynamicSegment<MenuItem> {
    let held = Rc::new(deeds(data));
    let all = create_signal((0..held.len()).collect::<Vec<usize>>());
    view! {
        <ForEach value={all}>|at: usize| {
            let deed = &held[at];
            let enabled = deed.enabled(data);
            let run = Rc::clone(&deed.run);
            view! {
                <MenuItem
                    label={deed.label}
                    glyph={deed.glyph}
                    shortcut={deed.keys[0].label()}
                    separated={deed.separated}
                    disabled={move || !enabled.get()}
                    @test_id={format!("database-view.cells.{}", deed.id)}
                    on_click={move || run()}
                />
            }
        }</ForEach>
    }
}

/// The menu of the cells selected, as a button for a bar beside the table: for a finger, which opens
/// none on the cells themselves.
#[component]
pub fn CellsMenu(data: TableView) -> NodeId {
    view! {
        <Button
            icon_only=true
            glyph=ICON_ELLIPSIS
            label="Cells"
            disabled={move || data.area.with(Option::is_none)}
            @test_id={"database-view.cells"}
            menu={view! {
                <Deeds data={data} />
            }}
        />
    }
}
