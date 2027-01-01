//! What is drawn over a grid's cells: what is selected, what draws it on, and the field a cell is
//! typed in.

use std::fmt::Display;

use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{
    Align2, Area as Within, CursorIcon, Extent, FingerClaim, PointerPress, Pos2, Rect, Vec2,
};

use super::keys::GoOn;
use super::{Editing, GridArea, GridEdit, GridKey, Sheet};
use crate::{Drag, DragEnd, NameEnd, Press};

/// What of the corner that fills is pressed.
const FILL_REACH: f32 = 14.0;
/// What of an end of a selection a finger lands on.
const HANDLE_REACH: f32 = 40.0;

/// A line around the picked cell and around them all, and what draws them on.
#[component]
pub(super) fn Selected<R, C>(sheet: Sheet<R, C>, area: ReadSignal<GridArea>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let selection = sheet.selection;
    let whole = create_memo(move || area.get());
    let several = create_memo(move || !area.with(GridArea::is_cell));
    let cursor = create_memo(move || {
        let (row, column) = selection.cursor().unwrap_or_default();
        GridArea::cell(row, column)
    });
    let still = create_memo(move || !selection.is_typed_in());
    let drawn = create_memo(move || still.get() && sheet.touched.get());
    let fills =
        create_memo(move || still.get() && !sheet.touched.get() && !sheet.source.read_only.get());
    view! {
        <Layers>
            <Show value={still}>
                <Outlined sheet area={whole} />
            </Show>
            <Show value={several}>
                <Outlined sheet area={cursor} />
            </Show>
            <Show value={fills}>
                <FillMark sheet area={whole} />
            </Show>
            <Show value={drawn}>
                <Handle sheet area={whole} last=false />
            </Show>
            <Show value={drawn}>
                <Handle sheet area={whole} last=true />
            </Show>
        </Layers>
    }
}

/// The cells a fill under way would be over.
#[component]
pub(super) fn Filling<R, C>(sheet: Sheet<R, C>, area: ReadSignal<GridArea>) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    view! {
        <Outlined sheet area={create_memo(move || area.get())} />
    }
}

#[component]
fn Outlined<R, C>(sheet: Sheet<R, C>, area: Memo<GridArea>) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let rect = create_memo(move || area.with(|area| sheet.rect(area)));
    view! {
        <Placed rect>{sheet.face.outline.call()}</Placed>
    }
}

/// `children` at `rect` of the cells.
#[component]
fn Placed(rect: Memo<Rect>, children: NodeId) -> NodeId {
    view! {
        <Frame align=Align2::START>
            <Frame
                translate={move || rect.get().min.to_vec2()}
                width={move || Extent::px(rect.get().width())}
                height={move || Extent::px(rect.get().height())}
            >
                {children}
            </Frame>
        </Frame>
    }
}

/// A square of this size about the first corner of the cells, or about the last.
fn corner<R: GridKey, C: GridKey>(
    sheet: Sheet<R, C>,
    area: Memo<GridArea>,
    last: bool,
    size: f32,
) -> Memo<Rect> {
    create_memo(move || {
        let rect = area.with(|area| sheet.rect(area));
        let at = match last {
            true => rect.max,
            false => rect.min,
        };
        Rect::from_center_size(at, Vec2::splat(size))
    })
}

/// The corner of the selection that fills the cells it is drawn over.
#[component]
fn FillMark<R, C>(sheet: Sheet<R, C>, area: Memo<GridArea>) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let filling = sheet.filling;
    let fill = move |to: GridArea| {
        let from = area.get_untracked();
        if to != from {
            sheet.source.on_edit.call(GridEdit::Filled {
                from,
                to: to.clone(),
            });
            sheet.selection.select_area(&to);
        }
    };
    // Pressed twice, it fills as far down as there are rows.
    let press = Press::new().on_click_at(move |press: PointerPress| {
        if press.clicks == 2 {
            let mut to = area.get_untracked();
            to.rows.end = to.rows.end.max(sheet.selection.filled());
            fill(to);
        }
    });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            let from = area.get_untracked();
            let to = sheet.filled_to(&from, press.pos);
            if let Some(to) = to.as_ref().filter(|to| **to != from) {
                sheet.show(&GridArea::cell(to.rows.end - 1, to.columns.end - 1));
            }
            filling.set(to);
        })
        .on_drag_end(move |end: DragEnd| {
            let to = filling.get_untracked();
            filling.set(None);
            if let Some(to) = to.filter(|_| !end.cancelled) {
                fill(to);
            }
        })
        .repeat(true)
        .press(press);
    view! {
        <Placed rect={corner(sheet, area, true, FILL_REACH)}>
            <Interactive
                @test_id={sheet.part("fill")}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                cursor={Some(CursorIcon::Crosshair)}
            >
                <Frame align=Align2::CENTER>{sheet.face.fill.call()}</Frame>
            </Interactive>
        </Placed>
    }
}

/// An end of the selection, which a finger draws over more cells or fewer.
#[component]
fn Handle<R, C>(sheet: Sheet<R, C>, area: Memo<GridArea>, last: bool) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let selection = sheet.selection;
    let other = create_signal((0, 0));
    let press = Press::new().on_press(move |_: PointerPress| {
        let area = area.get_untracked();
        other.set(match last {
            true => (area.rows.start, area.columns.start),
            false => (area.rows.end - 1, area.columns.end - 1),
        });
    });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if let Some((row, column)) = sheet.cell_at(press.pos) {
                let (held, across) = other.get_untracked();
                selection.select_at(held, across);
                selection.reach_to(row, column);
            }
        })
        .repeat(true)
        .press(press);
    let end = match last {
        true => "selection.end",
        false => "selection.start",
    };
    view! {
        <Placed rect={corner(sheet, area, last, HANDLE_REACH)}>
            <Interactive
                @test_id={sheet.part(end)}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                takes={FingerClaim::all()}
            >
                <Frame align=Align2::CENTER>{sheet.face.handle.call()}</Frame>
            </Interactive>
        </Placed>
    }
}

/// What the field a cell is typed in is made from: a `NameField` in the place of the cell.
pub struct GridFieldHandle {
    pub test_id: String,
    /// What it begins with, and whether that is selected.
    pub text: String,
    pub select: bool,
    /// What a screen reader calls it: the column.
    pub label: String,
    pub height: Memo<f32>,
    pub on_end: Callback<NameEnd>,
}

/// The field a cell is typed in, in its place.
#[component]
pub(super) fn Typing<R, C>(sheet: Sheet<R, C>, editing: Editing<R, C>) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let selection = sheet.selection;
    let Editing { row, column, typed } = editing;
    let held = sheet.value(row, column).text;
    let select = typed.is_none();
    let text = typed.unwrap_or_else(|| held.clone());
    let label = untrack(|| sheet.source.column.call(column)).name;
    let rect = create_memo(move |was: Option<&Rect>| {
        let cell = selection.row_at(row).zip(selection.column_at(column));
        match cell {
            Some((row, column)) => sheet.rect(&GridArea::cell(row, column)),
            None => was
                .copied()
                .unwrap_or(Rect::from_min_max(Pos2::ZERO, Pos2::ZERO)),
        }
    });
    let ended = Callback::new(move |end: NameEnd| {
        selection.editing.set(None);
        let (text, then) = match end {
            NameEnd::Enter(text) => (Some(text), Some(GoOn::Down)),
            NameEnd::Left(text) => (Some(text), sheet.then.get_untracked()),
            NameEnd::Escaped => (None, Some(GoOn::By(0, 0))),
        };
        sheet.then.set(None);
        if let Some(text) = text.filter(|text: &String| !select || *text != held) {
            sheet
                .source
                .on_edit
                .call(GridEdit::Typed { row, column, text });
        }
        if let Some(then) = then {
            selection.focus();
            sheet.go_on(then);
        }
    });
    let field = sheet.face.field.call(GridFieldHandle {
        test_id: sheet.part("typing"),
        text,
        select,
        label,
        height: create_memo(move || rect.get().height()),
        on_end: ended,
    });
    view! {
        <Placed rect>
            <Interactive capture_presses=Within::Whole>{field}</Interactive>
        </Placed>
    }
}
