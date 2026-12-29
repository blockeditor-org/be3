use be_sdk_beui::be_block_content::ViewStateKind;
use be_wasm_schema::Schema;
use std::cell::RefCell;

use be_sdk_beui::Press;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{Editor, EditorExt};

use uuid::Uuid;

use super::rows::{Row, RowKey, Tree as FileTree};

/// How many of the tabs shown last the files list, which list them all zoomed into.
const RECENT_SHOWN: usize = 5;

/// The folder zoomed into, kept in the view so the tree reopens zoomed.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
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

impl Focus {
    fn above(focus: &Option<Self>) -> Option<RowKey> {
        let (key, _) = focus.as_ref()?.trail.last()?;
        Some(key.clone())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Zoom {
    tree: FileTree,
    zoomed: Signal<Option<RowKey>>,
    focus: Memo<Option<Focus>>,
    /// What the files are zoomed into, which this is but for the page `above`.
    files: Signal<Option<RowKey>>,
}

pub(crate) fn zooms(row: &Row) -> bool {
    match row.id {
        None => row.section,
        Some(_) => !row.is_reference && (row.is_workspace() || row.press == Press::Zoom),
    }
}

fn focused(tree: FileTree, zoomed: Signal<Option<RowKey>>) -> Memo<Option<Focus>> {
    let outline = tree.outline();
    // From the rows' places, and the rows it names: another row's change runs it not.
    create_memo(move || {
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
    })
}

impl Zoom {
    pub(crate) fn new(editor: Editor, tree: FileTree) -> Self {
        let zoomed = tree.entered();
        let focus = focused(tree, zoomed);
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
            files: zoomed,
        }
    }

    /// The files a level above, where `up` goes.
    pub(crate) fn above(&self) -> Self {
        let zoomed = create_signal(self.focus.with_untracked(Focus::above));
        Self {
            tree: self.tree,
            zoomed,
            focus: focused(self.tree, zoomed),
            files: self.files,
        }
    }

    /// The folder zoomed into.
    pub(crate) fn folder(&self) -> Option<RowKey> {
        self.zoomed.get()
    }

    pub(crate) fn focus(&self) -> Memo<Option<Focus>> {
        self.focus
    }

    pub(crate) fn keys(&self) -> Memo<Vec<RowKey>> {
        let (outline, focus) = (self.tree.outline(), self.focus);
        // Where the focus is, not the row it shows: renaming the zoomed folder runs this not.
        let placed = create_memo(move || {
            focus.with(|focus| focus.as_ref().map(|focus| (focus.at, focus.depth)))
        });
        create_memo(move || {
            let focus = placed.get();
            outline.with(|rows| {
                let (shown, room) = match &focus {
                    None => (&rows[..], RECENT_SHOWN),
                    &Some((at, depth)) => {
                        let below = &rows[at + 1..];
                        let inside = below.iter().take_while(|row| row.depth > depth).count();
                        (&below[..inside], usize::MAX)
                    }
                };
                let mut recent = 0;
                let shown = shown.iter().filter(|row| {
                    let tab = matches!(row.key, RowKey::RecentTab(_));
                    recent += usize::from(tab);
                    !tab || recent <= room
                });
                shown.map(|row| row.key.clone()).collect()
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
        let Some(row) = untrack(|| self.tree.find(&key)) else {
            return;
        };
        if row.expandable && !row.expanded {
            self.tree.toggle(&row.key, false);
        }
        self.files.set(Some(key));
    }

    pub(crate) fn up(&self) {
        self.files.set(self.focus.with_untracked(Focus::above));
    }

    pub(crate) fn out_to(&self, key: RowKey) {
        self.files.set(Some(key));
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
