//! What is done to the cells selected, by keys and from a menu.

use std::ops::Range;
use std::rc::Rc;

use be_lib_window_system::clip::Clip;
use beui_view::reactive::*;
use beui_view::types::Key;
use beui_view::types::icons::{
    Glyph, ICON_ARROW_DOWN_TO_LINE, ICON_ARROW_RIGHT_TO_LINE, ICON_CLIPBOARD, ICON_COPY,
    ICON_ERASER, ICON_LIST_ORDERED, ICON_SCISSORS,
};

use super::{GridArea, GridEdit, GridKey, GridSelection, GridSource, cells_to_text};
use crate::{Action, Chord, MenuItem};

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

fn deeds<R: GridKey, C: GridKey>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
) -> Vec<Deed> {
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
        if let Some(area) = selection.area.get_untracked() {
            copy(Clip::items(copied(selection, source, &area)));
        }
    };
    let clears = move || {
        if let Some(area) = selection.area.get_untracked() {
            source.on_edit.call(GridEdit::Cleared(area));
        }
    };
    let cuts = move || {
        copies();
        clears();
    };
    let pastes = move || {
        // What has the keyboard hears the paste.
        selection.focus();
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
                Rc::new(move || fill_from_first(selection, source, true)),
            )
        },
        deed(
            "fill-right",
            "Fill right",
            ICON_ARROW_RIGHT_TO_LINE,
            Chord::ctrl(Key::R),
            Rc::new(move || fill_from_first(selection, source, false)),
        ),
        deed(
            "fill-series",
            "Fill series",
            ICON_LIST_ORDERED,
            Chord::ctrl(Key::D).shift(),
            Rc::new(move || fill_series(selection, source)),
        ),
        Deed {
            keys: vec![Chord::key(Key::Delete), Chord::key(Key::Backspace)],
            ..deed(
                "clear",
                "Clear",
                ICON_ERASER,
                Chord::key(Key::Delete),
                Rc::new(clears),
            )
        },
    ]
}

impl Deed {
    fn enabled<R: GridKey, C: GridKey>(
        &self,
        selection: GridSelection<R, C>,
        source: GridSource<R, C>,
    ) -> Memo<bool> {
        let reads = self.reads;
        create_memo(move || {
            selection.area.with(Option::is_some)
                && !selection.is_typed_in()
                && (reads || !source.read_only.get())
        })
    }
}

/// Has the keys do them while the keyboard is in the grid, whose scope this is asked in.
pub(super) fn register<R: GridKey, C: GridKey>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
) {
    for deed in deeds(selection, source) {
        let enabled = deed.enabled(selection, source);
        let run = deed.run;
        let action = Action::new(format!("grid.{}", deed.id), deed.label, move || run())
            .glyph(deed.glyph)
            .enabled(enabled);
        let keys = deed.keys.into_iter();
        keys.fold(action, |action, key| action.shortcut(key))
            .register();
    }
}

/// The items of a menu of the cells selected.
#[component]
pub fn DataGridItems<R, C>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    parts_test_id: String,
) -> DynamicSegment<MenuItem>
where
    R: GridKey,
    C: GridKey,
{
    let held = Rc::new(deeds(selection, source));
    let all = create_signal((0..held.len()).collect::<Vec<usize>>());
    view! {
        <ForEach value={all}>|at: usize| {
            let deed = &held[at];
            let enabled = deed.enabled(selection, source);
            let run = Rc::clone(&deed.run);
            view! {
                <MenuItem
                    label={deed.label}
                    glyph={deed.glyph}
                    shortcut={deed.keys[0].label()}
                    separated={deed.separated}
                    disabled={move || !enabled.get()}
                    @test_id={format!("{parts_test_id}.cells.{}", deed.id)}
                    on_click={move || run()}
                />
            }
        }</ForEach>
    }
}

/// The cells as the caller has them, and as text.
fn copied<R: GridKey, C: GridKey>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    area: &GridArea,
) -> impl Iterator<Item = ClipItem> {
    untrack(|| {
        let cell = |row: usize, column: usize| {
            let cell = selection.cell_of(row, column);
            cell.map_or_else(String::new, |cell| source.value.call(cell).text)
        };
        let rows = area.rows.clone().map(|row| {
            let columns = area.columns.clone();
            columns.map(|column| cell(row, column)).collect()
        });
        let text = ClipItem::text(cells_to_text(rows));
        let own = source
            .format
            .and_then(|format| format.copied.call(area.clone()));
        own.into_iter().chain([text])
    })
}

/// Has every cell selected hold what the first does of its column (`down`) or its row; of one row
/// or column alone, what the one before it does.
fn fill_from_first<R: GridKey, C: GridKey>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    down: bool,
) {
    let Some(selected) = selection.area.get_untracked() else {
        return;
    };
    let (mut area, mut from) = (selected.clone(), selected.clone());
    let (along, first) = match down {
        true => (&mut area.rows, &mut from.rows),
        false => (&mut area.columns, &mut from.columns),
    };
    if along.len() > 1 {
        along.start += 1;
    }
    let Some(before) = along.start.checked_sub(1) else {
        return;
    };
    *first = before..before + 1;
    if let Some(item) = copied(selection, source, &from).next() {
        source.on_edit.call(GridEdit::Pasted { area, item });
        selection.select_area(&selected);
    }
}

/// Goes on from the cells selected that hold something over the blank ones selected after them,
/// down or else across; with none blank, from the first row, or of one row from its first cell.
fn fill_series<R: GridKey, C: GridKey>(selection: GridSelection<R, C>, source: GridSource<R, C>) {
    let Some(to) = selection.area.get_untracked() else {
        return;
    };
    let blank = |row: usize, column: usize| {
        let cell = untrack(|| selection.cell_of(row, column));
        cell.is_none_or(|cell| untrack(|| source.value.call(cell)).text.is_empty())
    };
    // Where the blank ones at the end of `places` begin.
    let end = |places: &Range<usize>, blank: &dyn Fn(usize) -> bool| {
        let held = places.clone().rev().find(|at| !blank(*at));
        held.map(|last| last + 1)
    };
    let rows = end(&to.rows, &|row| {
        to.columns.clone().all(|column| blank(row, column))
    });
    let columns = end(&to.columns, &|column| {
        to.rows.clone().all(|row| blank(row, column))
    });
    let (Some(rows), Some(columns)) = (rows, columns) else {
        return;
    };
    let mut from = to.clone();
    if rows < to.rows.end {
        from.rows.end = rows;
    } else if columns < to.columns.end {
        from.columns.end = columns;
    } else if to.rows.len() > 1 {
        from.rows.end = from.rows.start + 1;
    } else {
        from.columns.end = from.columns.start + 1;
    }
    fill(selection, source, from, to);
}

/// Goes on from `from` over the rest of `to`, which is selected then.
pub(super) fn fill<R: GridKey, C: GridKey>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    from: GridArea,
    to: GridArea,
) {
    if to != from {
        let selected = to.clone();
        source.on_edit.call(GridEdit::Filled { from, to });
        selection.select_area(&selected);
    }
}
