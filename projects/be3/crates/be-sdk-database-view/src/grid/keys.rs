//! What the keys do, as spreadsheets have it.

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{Key, KeyPress, Vec2};

use super::Sheet;

/// How many lines a page is where the scroll around the grid does not say how much it shows.
const PAGE: usize = 20;

/// A key while a cell is typed in, before the field hears it.
pub(super) fn while_typing(sheet: &Sheet, press: KeyPress) -> bool {
    let data = sheet.data;
    let Some(typed) = data
        .editing
        .with_untracked(|editing| editing.as_ref().map(|editing| editing.typed.is_some()))
    else {
        return false;
    };
    let modifiers = press.modifiers;
    if !press.pressed || modifiers.ctrl || modifiers.alt || modifiers.logo {
        return false;
    }
    let then = match press.key {
        Key::Tab if modifiers.shift => (0, -1),
        Key::Tab => (0, 1),
        Key::Enter if modifiers.shift => (-1, 0),
        _ if !typed || modifiers.shift => return false,
        Key::ArrowLeft => (0, -1),
        Key::ArrowRight => (0, 1),
        Key::ArrowUp => (-1, 0),
        Key::ArrowDown => (1, 0),
        _ => return false,
    };
    sheet.then.set(Some(then));
    // The field is left, which keeps what was typed.
    data.keyboard.get().focus();
    true
}

/// A key while the cells have the keyboard.
pub(super) fn over_cells(sheet: &Sheet, press: KeyPress) -> bool {
    let took = take(sheet, press);
    if took {
        sheet.touched.set(false);
    }
    took
}

fn take(sheet: &Sheet, press: KeyPress) -> bool {
    let data = sheet.data;
    let modifiers = press.modifiers;
    if !press.pressed || data.editing.with_untracked(Option::is_some) || modifiers.logo {
        return false;
    }
    let (extend, far) = (modifiers.shift, modifiers.ctrl);
    let selected = data.selected.with_untracked(Option::is_some);
    if modifiers.alt {
        let menu = press.key == Key::ArrowDown && selected;
        if menu {
            let field = data
                .selected
                .with_untracked(|selected| selected.as_ref()?.field);
            sheet.menu.set(field);
        }
        return menu;
    }
    let (rows, columns) = match press.key {
        Key::ArrowLeft => (0, -1),
        Key::ArrowRight => (0, 1),
        Key::ArrowUp => (-1, 0),
        Key::ArrowDown => (1, 0),
        Key::Home | Key::End | Key::PageUp | Key::PageDown if selected => {
            page(sheet, press.key, extend, far);
            return true;
        }
        Key::Space if selected && far && !extend => {
            if let Some(field) = data.selected.with_untracked(|held| held.as_ref()?.field) {
                data.select_column(field, false);
            }
            return true;
        }
        Key::Space if selected && extend && !far => {
            if let Some((line, _)) = untrack(|| data.cursor()) {
                data.select_line(line, false);
            }
            return true;
        }
        Key::A if far => {
            data.select_all();
            return true;
        }
        Key::Space if !far && !extend => return sheet.toggle(),
        Key::Enter if selected && !far => {
            if !sheet.toggle() {
                sheet.edit(None);
            }
            return true;
        }
        Key::F2 if selected => {
            sheet.edit(None);
            return true;
        }
        Key::F10 if extend && selected => return cells_menu(sheet),
        Key::ContextMenu if selected => return cells_menu(sheet),
        Key::Escape if data.reach.with_untracked(Option::is_some) => {
            data.reach.set(None);
            return true;
        }
        _ => return false,
    };
    if !extend && !far {
        data.step_selection(rows, columns);
        return true;
    }
    let from = untrack(|| match extend {
        true => data.corner(),
        false => data.cursor(),
    });
    let Some((line, column)) = from else {
        data.step_selection(rows, columns);
        return true;
    };
    let (line, column) = match far {
        true => edge(sheet, (line, column), (rows, columns)),
        false => step(sheet, (line, column), (rows, columns)),
    };
    sheet.go(line, column, extend);
    true
}

/// Opens the menu of the cells selected below the selected one.
fn cells_menu(sheet: &Sheet) -> bool {
    let Some(at) = untrack(|| sheet.data.cursor()) else {
        return false;
    };
    let rect = untrack(|| sheet.rect(&crate::area::Area::cell(at.0, at.1)));
    sheet
        .cells_menu
        .set(Some(Vec2::new(rect.min.x, rect.max.y)));
    true
}

/// How many lines and columns there are.
fn size(sheet: &Sheet) -> (usize, usize) {
    (
        sheet.data.lines.with_untracked(Vec::len),
        sheet.data.columns.with_untracked(Vec::len),
    )
}

fn step(sheet: &Sheet, from: (usize, usize), by: (isize, isize)) -> (usize, usize) {
    let (lines, columns) = size(sheet);
    let to = |at: usize, by: isize, count: usize| {
        at.saturating_add_signed(by).min(count.saturating_sub(1))
    };
    (to(from.0, by.0, lines), to(from.1, by.1, columns))
}

/// The last cell of a run of filled ones that way, or from its end the first of the next.
fn edge(sheet: &Sheet, from: (usize, usize), by: (isize, isize)) -> (usize, usize) {
    let filled = |at: (usize, usize)| sheet.data.is_filled(at.0, at.1);
    let next = step(sheet, from, by);
    let run = filled(from) && filled(next);
    let mut at = next;
    loop {
        let next = step(sheet, at, by);
        let ends = match run {
            true => !filled(next),
            false => filled(at),
        };
        if ends || next == at {
            return at;
        }
        at = next;
    }
}

fn page(sheet: &Sheet, key: Key, extend: bool, far: bool) {
    let data = sheet.data;
    let from = untrack(|| match extend {
        true => data.corner(),
        false => data.cursor(),
    });
    let Some((line, column)) = from else {
        return;
    };
    let (lines, columns) = size(sheet);
    let shown = sheet
        .body
        .try_get()
        .and_then(|body| body.enclosing_scroll());
    let page = shown.map_or(PAGE, |shown| {
        // A line stays in view from one page to the next, and the head is over another.
        ((shown.viewport / sheet.row.get_untracked()) as usize).saturating_sub(2)
    });
    let page = page.max(1) as isize;
    let (line, column) = match key {
        Key::Home if far => (0, 0),
        Key::End if far => {
            let rows = data.row_count();
            (rows.saturating_sub(1), columns.saturating_sub(1))
        }
        Key::Home => (line, 0),
        Key::End => (line, columns.saturating_sub(1)),
        Key::PageUp => step(sheet, (line, column), (-page, 0)),
        _ => step(sheet, (line, column), (page, 0)),
    };
    sheet.go(line.min(lines.saturating_sub(1)), column, extend);
}
