use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use be_block::DisplaySettings;
use be_block_content::SettingsLayer;
use be_sdk::toolkit::Toolkit;
use be_sdk_api as api;
use be_sdk_beui_dock::{lengths, split_size};
use be_wasm_schema::Schema;
use beui::dock::{
    DockHostLink, DockKeeper, DockKept, DockRequest, DockState, DockTurned, DockTurnedKept, TabId,
};
use beui::reactive::*;

use super::{ProtocolLink, TabKeys, kept_nodes, own_arrange, own_arranged, own_state};
use crate::{Editor, KeptEdit, LayeredSettings};

#[derive(Schema)]
#[schema(unfrozen)]
struct SavedDock {
    nodes: Vec<api::DockTreeNode>,
    arranged: api::DockArranged,
    /// What the tabs and bars `arranged` names are known as.
    keys: Vec<(u64, String)>,
    /// The panes turned on and off, by their keys.
    shown: Vec<(String, bool)>,
    /// The sizes the splits dragged before then have again with them.
    sizes: Vec<(String, (api::DockLength, api::DockLength))>,
}

/// What a dock's layout keeper last saw kept.
#[derive(Default)]
pub(super) struct Saving {
    seen: RefCell<Option<Vec<u8>>>,
    /// The dock has yet to take a layout another instance kept.
    following: Cell<bool>,
}

impl Saving {
    fn forget(&self) {
        self.seen.replace(None);
        self.following.set(false);
    }
}

trait Kept {
    fn saving(&self) -> &Saving;
    /// The layout to keep: `None` while nothing shows the dock.
    fn layout(&self) -> Option<DockState>;
    fn keys(&self) -> Vec<(u64, String)>;
    fn restore(&self, state: DockState);
}

pub(super) fn dock_layout_key(block_type: uuid::Uuid) -> String {
    format!("{}/frame", block_type.simple())
}

fn keep_joined(link: &Rc<ProtocolLink>, editor: Editor, turned: DockTurnedKept) {
    let declares = link.declares.handle();
    let declaring = link.declaring.read_only();
    let pushed = link.pushed;
    let edited = link.edited.handle();
    let leaving = Rc::downgrade(link);
    on_cleanup(move || {
        if let Some(link) = leaving.upgrade() {
            link.saving.forget();
        }
    });
    keep_layout(
        Rc::downgrade(link),
        turned,
        editor,
        move || {
            pushed.track();
            edited.track();
            declares.track();
        },
        create_memo(move || declaring.get()),
    );
}

/// Keeps the layout of the editor's dock: `joined`'s where the root hosts it.
pub(super) fn keeper(
    editor: Editor,
    claimed: Signal<bool>,
    joined: Weak<ProtocolLink>,
) -> DockKeeper {
    DockKeeper::new(move |turned: DockTurnedKept, kept: Option<DockKept>| {
        let Some(kept) = kept else {
            if let Some(joined) = joined.upgrade() {
                keep_joined(&joined, editor, turned);
            }
            return;
        };
        if !claimed.get_untracked() {
            claimed.set(true);
        }
        let standalone = Rc::new(Standalone {
            kept,
            saving: Saving::default(),
        });
        let keys = kept.keys;
        let layout = kept.layout;
        keep_layout(
            Rc::downgrade(&standalone),
            turned,
            editor,
            move || {
                layout.track();
                keys.track();
            },
            create_memo(move || keys.with(|keys| !keys.is_empty())),
        );
        on_cleanup(move || drop(standalone));
    })
}

fn keep_layout<T: Kept + 'static>(
    kept: Weak<T>,
    turned: DockTurnedKept,
    editor: Editor,
    changed: impl Fn() + 'static,
    declared: Memo<bool>,
) {
    let Some(block_type) = Toolkit::of(editor).block_type() else {
        return;
    };
    let setting = DisplaySettings::dock_layout_setting(&dock_layout_key(block_type));
    let settings = LayeredSettings::<DisplaySettings>::this_device(editor);
    let ready = settings.ready();
    let saved = settings.value(&setting);
    let following = Weak::clone(&kept);
    create_effect(move || {
        if !ready.get() {
            return;
        }
        let Some(kept) = following.upgrade() else {
            return;
        };
        if !declared.get() {
            kept.saving().forget();
            return;
        }
        let saved = saved.get();
        untrack(|| follow_saved(&*kept, turned, saved));
    });
    create_effect(move || {
        changed();
        turned.turned.track();
        if !ready.get() || !declared.get() {
            return;
        }
        let Some(kept) = kept.upgrade() else {
            return;
        };
        if let Some(layout) = untrack(|| changed_layout(&*kept, turned)) {
            let setting = setting.clone();
            let edit: KeptEdit<DisplaySettings> =
                Rc::new(move |own| setting.set(own, Some(layout.clone())));
            // Nobody asked for it, as a dock's layout also changes by itself, so one not kept goes
            // unsaid.
            let _ = settings.write_all(SettingsLayer::ThisDevice, &[edit]);
        }
    });
}

fn encoded(kept: &impl Kept, turned: DockTurnedKept) -> Option<Vec<u8>> {
    let state = kept.layout()?;
    let keys = kept.keys();
    let DockTurned { shown, sizes } = turned.turned.get_untracked();
    let sizes = sizes.into_iter();
    be_wasm_schema::encode(&SavedDock {
        nodes: kept_nodes(&state, &tab_keys(&keys)),
        arranged: own_arranged(&state),
        keys,
        shown: shown.into_iter().collect(),
        sizes: sizes.map(|(key, size)| (key, lengths(size))).collect(),
    })
    .ok()
}

fn tab_keys(keys: &[(u64, String)]) -> TabKeys {
    let keys = keys.iter();
    keys.map(|(tab, key)| (TabId::new(*tab), key.clone()))
        .collect()
}

/// Lays the dock out as another instance kept it. What it comes to is no change to keep, even where
/// this instance holds other tabs than that one and so cannot be laid out quite like it: the two
/// would follow each other for good.
fn follow_saved(kept: &impl Kept, turned: DockTurnedKept, saved: Option<Vec<u8>>) {
    let saving = kept.saving();
    if *saving.seen.borrow() == saved {
        return;
    }
    saving.seen.replace(saved.clone());
    let Some(saved) = saved else {
        return;
    };
    let Ok(saved) = be_wasm_schema::decode::<SavedDock>(&saved) else {
        return;
    };
    let sizes = saved.sizes.into_iter();
    let sizes = sizes.map(|(key, (first, second))| (key, split_size(first, second)));
    let kept_turned = DockTurned {
        shown: saved.shown.into_iter().collect(),
        sizes: sizes.collect(),
    };
    if turned
        .turned
        .with_untracked(|turned| *turned != kept_turned)
    {
        turned.restore.call(kept_turned);
    }
    let keys = kept.keys();
    let state = own_state(&saved.nodes, &tab_keys(&keys));
    let current: HashMap<String, TabId> = keys
        .into_iter()
        .map(|(tab, key)| (key, TabId::new(tab)))
        .collect();
    let old: HashMap<u64, String> = saved.keys.into_iter().collect();
    let state = own_arrange(&state, &saved.arranged, &mut |path| {
        let key = old.get(&path.tab).filter(|_| path.is_own())?;
        current.get(key).copied()
    });
    kept.restore(state);
    match encoded(kept, turned) {
        Some(now) => _ = saving.seen.replace(Some(now)),
        None => saving.following.set(true),
    }
}

fn changed_layout(kept: &impl Kept, turned: DockTurnedKept) -> Option<Vec<u8>> {
    let saving = kept.saving();
    let encoded = encoded(kept, turned)?;
    let following = saving.following.replace(false);
    if saving.seen.borrow().as_ref() == Some(&encoded) {
        return None;
    }
    saving.seen.replace(Some(encoded.clone()));
    (!following).then_some(encoded)
}

impl Kept for ProtocolLink {
    fn saving(&self) -> &Saving {
        &self.saving
    }

    fn layout(&self) -> Option<DockState> {
        Some(self.shown()?.state)
    }

    fn keys(&self) -> Vec<(u64, String)> {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return Vec::new();
        };
        let mut keys: Vec<(u64, String)> = declaration
            .described()
            .map(|tab| (tab.tab.value(), tab.key.clone()))
            .chain(
                declaration
                    .bars
                    .iter()
                    .map(|bar| (bar.tab.value(), bar.key.clone())),
            )
            .collect();
        keys.sort();
        keys
    }

    fn restore(&self, state: DockState) {
        self.request(DockRequest::Restore(state));
    }
}

struct Standalone {
    kept: DockKept,
    saving: Saving,
}

impl Kept for Standalone {
    fn saving(&self) -> &Saving {
        &self.saving
    }

    fn layout(&self) -> Option<DockState> {
        Some(self.kept.layout.get_untracked())
    }

    fn keys(&self) -> Vec<(u64, String)> {
        self.kept.keys.with_untracked(|keys| {
            keys.iter()
                .map(|(tab, key)| (tab.value(), key.clone()))
                .collect()
        })
    }

    fn restore(&self, state: DockState) {
        self.kept.restore.call(state);
    }
}
