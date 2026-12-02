use be_sdk_beui::be_block_content::ViewStateKind;
use std::cell::RefCell;

use be_sdk_beui::Editor;
use be_sdk_beui::Press;
use be_sdk_beui::beui::reactive::*;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::rows::{Row, RowKey, Tree as FileTree};

/// The folder zoomed into, kept in the view so the tree reopens zoomed.
#[derive(Deserialize, PartialEq, Serialize)]
struct Zoomed(Option<RowKey>);

impl ViewStateKind for Zoomed {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_7a6f_6f6d_0001);
}

#[derive(Clone, PartialEq)]
pub(crate) struct Focus {
    at: usize,
    pub(crate) depth: usize,
    pub(crate) row: Row,
    pub(crate) trail: Vec<(RowKey, String)>,
}

#[derive(Clone, Copy)]
pub(crate) struct Zoom {
    tree: FileTree,
    zoomed: Signal<Option<RowKey>>,
    focus: Memo<Option<Focus>>,
}

pub(crate) fn zooms(row: &Row) -> bool {
    match row.id {
        None => row.section,
        Some(_) => !row.is_reference && (row.is_workspace() || row.press == Press::Zoom),
    }
}

impl Zoom {
    pub(crate) fn new(editor: Editor, tree: FileTree) -> Self {
        let zoomed = tree.entered();
        let outline = tree.outline();
        // From the rows' places, and the rows it names: another row's change runs it not.
        let focus = create_memo(move || {
            let key = zoomed.get()?;
            let (at, depth, above) = outline.with(|outline| {
                let at = outline.iter().position(|row| row.key == key)?;
                let depth = outline[at].depth;
                let mut above = Vec::new();
                let mut reach = depth;
                for row in outline[..at].iter().rev() {
                    if row.depth < reach {
                        above.push(row.key.clone());
                        reach = row.depth;
                    }
                }
                above.reverse();
                Some((at, depth, above))
            })?;
            let trail = above
                .into_iter()
                .map(|key| {
                    let label = tree.find(&key).map(|row| row.label).unwrap_or_default();
                    (key, label)
                })
                .collect();
            Some(Focus {
                at,
                depth,
                row: tree.find(&key)?,
                trail,
            })
        });
        let seen = RefCell::new(None::<RowKey>);
        create_effect(move || {
            let Some(key) = zoomed.get() else {
                return;
            };
            if focus.with(Option::is_some) {
                *seen.borrow_mut() = Some(key);
            } else if seen.borrow().as_ref() == Some(&key) {
                zoomed.set(None);
            }
        });
        editor.view_state::<Zoomed>().keep(
            move |kept| zoomed.set(kept.and_then(|kept| kept.0)),
            move || Zoomed(zoomed.get()),
        );
        Self {
            tree,
            zoomed,
            focus,
        }
    }

    pub(crate) fn focus(&self) -> Memo<Option<Focus>> {
        self.focus
    }

    pub(crate) fn keys(&self) -> Memo<Vec<RowKey>> {
        let (outline, focus) = (self.tree.outline(), self.focus);
        // Where the focus is, not the row it shows: renaming the zoomed folder runs this not.
        let placed = create_memo(move || focus.with(|focus| focus.as_ref().map(|focus| (focus.at, focus.depth))));
        create_memo(move || {
            let focus = placed.get();
            outline.with(|rows| {
                let shown = match &focus {
                    None => &rows[..],
                    &Some((at, depth)) => {
                        let below = &rows[at + 1..];
                        let inside = below
                            .iter()
                            .take_while(|row| row.depth > depth)
                            .count();
                        &below[..inside]
                    }
                };
                shown.iter().map(|row| row.key.clone()).collect()
            })
        })
    }

    pub(crate) fn depth(&self, depth: usize) -> usize {
        self.focus.with(|focus| match focus {
            Some(focus) => depth.saturating_sub(focus.depth + 1),
            None => depth,
        })
    }

    pub(crate) fn enter(&self, key: RowKey) {
        let rows = self.tree.rows();
        let Some(row) = rows.with_untracked(|rows| rows.iter().find(|row| row.key == key).cloned())
        else {
            return;
        };
        if row.expandable && !row.expanded {
            self.tree.toggle(&row.key, row.id, false);
        }
        self.zoomed.set(Some(key));
    }

    pub(crate) fn up(&self) {
        let rows = self.tree.rows();
        let Some(focus) = self.focus.get_untracked() else {
            return;
        };
        let parent = rows.with_untracked(|rows| {
            rows[..focus.at]
                .iter()
                .rev()
                .find(|row| row.depth < focus.depth)
                .map(|row| row.key.clone())
        });
        self.zoomed.set(parent);
    }

    pub(crate) fn out_to(&self, key: RowKey) {
        self.zoomed.set(Some(key));
    }

    pub(crate) fn leave_for(&self, key: &RowKey) {
        let inside = match (self.zoomed.get_untracked(), key) {
            (None, _) => true,
            (Some(RowKey::Block(zoomed)), RowKey::Block(path)) => path.starts_with(&zoomed),
            (Some(_), _) => false,
        };
        if !inside {
            self.zoomed.set(None);
        }
    }
}
