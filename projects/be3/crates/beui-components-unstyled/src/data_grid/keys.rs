//! What the keys do, as spreadsheets have it.

use beui_view::reactive::*;
use beui_view::types::{Key, KeyPress, Vec2};

use super::{GridArea, GridKey, GridTyping, Sheet};

/// How many rows a page is where the scroll around the grid does not say how much it shows.
const PAGE: usize = 20;

/// Which way a key goes on to another cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GoOn {
    /// To the next cell of the row, which a later `Down` comes back from.
    Across {
        back: bool,
    },
    /// Down a row, to the column in which what was gone across began.
    Down,
    By(isize, isize),
}

impl GoOn {
    fn by(key: Key, back: bool) -> Option<Self> {
        Some(match key {
            Key::Tab => Self::Across { back },
            Key::Enter if back => Self::By(-1, 0),
            Key::Enter => Self::Down,
            Key::ArrowLeft => Self::By(0, -1),
            Key::ArrowRight => Self::By(0, 1),
            Key::ArrowUp => Self::By(-1, 0),
            Key::ArrowDown => Self::By(1, 0),
            _ => return None,
        })
    }
}

/// A key while a cell is typed in, before the field hears it.
pub(super) fn while_typing<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>, press: KeyPress) -> bool {
    let selection = sheet.selection;
    let Some(typed) = selection
        .editing
        .with_untracked(|editing| editing.as_ref().map(|editing| editing.typed.is_some()))
    else {
        return false;
    };
    let formula = selection
        .typing
        .with_untracked(|typing| typing.as_ref().is_some_and(GridTyping::is_formula));
    let modifiers = press.modifiers;
    if !press.pressed || modifiers.ctrl || modifiers.alt || modifiers.logo {
        return false;
    }
    if formula && sheet.over_suggestions(press) {
        return true;
    }
    let then = match press.key {
        Key::Tab | Key::Enter => GoOn::by(press.key, modifiers.shift),
        // The arrows go about a formula.
        _ if !typed || formula || modifiers.shift => None,
        key => GoOn::by(key, false),
    };
    if then.is_none() {
        return false;
    }
    sheet.then.set(then);
    // The field is left, which keeps what was typed.
    selection.focus();
    true
}

/// A key while the cells have the keyboard.
pub(super) fn over_cells<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>, press: KeyPress) -> bool {
    let took = take(sheet, press);
    if press.pressed {
        sheet.spaced.set(took && press.key == Key::Space);
    }
    if took {
        sheet.touched.set(false);
    }
    took
}

fn take<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>, press: KeyPress) -> bool {
    let selection = sheet.selection;
    let modifiers = press.modifiers;
    if !press.pressed || selection.editing.with_untracked(Option::is_some) || modifiers.logo {
        return false;
    }
    let (extend, far) = (modifiers.shift, modifiers.ctrl);
    let picked = selection.picked.with_untracked(Option::is_some);
    if modifiers.alt {
        let menu = press.key == Key::ArrowDown && picked;
        if menu {
            let column = sheet.picked().map(|(_, column)| column);
            sheet.menu.set(column);
        }
        return menu;
    }
    let (down, across) = match press.key {
        Key::ArrowLeft => (0, -1),
        Key::ArrowRight => (0, 1),
        Key::ArrowUp => (-1, 0),
        Key::ArrowDown => (1, 0),
        Key::Home | Key::End | Key::PageUp | Key::PageDown if picked => {
            page(sheet, press.key, extend, far);
            return true;
        }
        Key::Space if picked && far && !extend => {
            if let Some((_, column)) = sheet.picked() {
                selection.select_column(column, false);
            }
            return true;
        }
        Key::Space if picked && extend && !far => {
            if let Some((row, _)) = untrack(|| selection.cursor()) {
                selection.select_row(row, false);
            }
            return true;
        }
        Key::A if far => {
            selection.select_all();
            return true;
        }
        Key::Space if !far && !extend => return sheet.toggle(),
        Key::Enter if picked && !far => {
            if let Some(on) = GoOn::by(press.key, extend) {
                sheet.go_on(on);
            }
            return true;
        }
        Key::F2 if picked => {
            sheet.edit(None);
            return true;
        }
        Key::F10 if extend && picked => return cells_menu(sheet),
        Key::ContextMenu if picked => return cells_menu(sheet),
        Key::Escape if selection.reach.with_untracked(Option::is_some) => {
            selection.reach.set(None);
            return true;
        }
        _ => return false,
    };
    if !extend && !far {
        selection.step(down, across);
        return true;
    }
    let from = untrack(|| match extend {
        true => selection.corner(),
        false => selection.cursor(),
    });
    let Some((row, column)) = from else {
        selection.step(down, across);
        return true;
    };
    let (row, column) = match far {
        true => edge(sheet, (row, column), (down, across)),
        false => step(sheet, (row, column), (down, across)),
    };
    sheet.go(row, column, extend);
    true
}

/// Opens the menu of the cells selected below the selected one.
fn cells_menu<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>) -> bool {
    let Some(at) = untrack(|| sheet.selection.cursor()) else {
        return false;
    };
    let rect = untrack(|| sheet.rect(&GridArea::cell(at.0, at.1)));
    sheet
        .cells_menu
        .set(Some(Vec2::new(rect.min.x, rect.max.y)));
    true
}

/// Whether the cell at this place holds something.
fn is_filled<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>, at: (usize, usize)) -> bool {
    let cell = untrack(|| sheet.selection.cell_of(at.0, at.1));
    cell.is_some_and(|(row, column)| !sheet.value(row, column).text.is_empty())
}

fn step<R: GridKey, C: GridKey>(
    sheet: &Sheet<R, C>,
    from: (usize, usize),
    by: (isize, isize),
) -> (usize, usize) {
    let (rows, columns) = sheet.selection.size();
    let to = |at: usize, by: isize, count: usize| {
        at.saturating_add_signed(by).min(count.saturating_sub(1))
    };
    (to(from.0, by.0, rows), to(from.1, by.1, columns))
}

/// The last cell of a run of filled ones that way, or from its end the first of the next.
fn edge<R: GridKey, C: GridKey>(
    sheet: &Sheet<R, C>,
    from: (usize, usize),
    by: (isize, isize),
) -> (usize, usize) {
    let filled = |at: (usize, usize)| is_filled(sheet, at);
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

fn page<R: GridKey, C: GridKey>(sheet: &Sheet<R, C>, key: Key, extend: bool, far: bool) {
    let selection = sheet.selection;
    let from = untrack(|| match extend {
        true => selection.corner(),
        false => selection.cursor(),
    });
    let Some((row, column)) = from else {
        return;
    };
    let (rows, columns) = sheet.selection.size();
    let shown = sheet
        .body
        .try_get()
        .and_then(|body| body.enclosing_scroll());
    let totals = sheet.source.totals;
    let totals = usize::from(totals.is_some_and(|totals| totals.shown.get_untracked()));
    let page = shown.map_or(PAGE, |shown| {
        // A row stays in view from one page to the next, and the head is over another,
        // as the totals are.
        ((shown.viewport / sheet.metrics.row.get_untracked()) as usize).saturating_sub(2 + totals)
    });
    let page = page.max(1) as isize;
    let (row, column) = match key {
        Key::Home if far => (0, 0),
        Key::End if far => {
            let filled = selection.filled();
            (filled.saturating_sub(1), columns.saturating_sub(1))
        }
        Key::Home => (row, 0),
        Key::End => (row, columns.saturating_sub(1)),
        Key::PageUp => step(sheet, (row, column), (-page, 0)),
        _ => step(sheet, (row, column), (page, 0)),
    };
    sheet.go(row.min(rows.saturating_sub(1)), column, extend);
}
