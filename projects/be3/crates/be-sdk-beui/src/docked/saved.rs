use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use be_block::DisplaySettings;
use be_sdk::EditorHost;
use be_sdk_api as api;
use be_wasm_schema::Schema;
use beui::dock::{
    DockHostLink, DockKeeper, DockKept, DockOutside, DockOutsidePlace, DockRequest, DockSpec,
    DockSpecEntry, DockSpecNode, DockSpecPane, DockSpecWindow, DockState, DockWindowOpening,
    SIDEBAR_WIDTH, TabId,
};
use beui::reactive::*;

use super::{Own, ProtocolLink, layout_to_spec, spec_to_layout};
use crate::{Editor, LayeredSettings};

#[derive(Schema)]
#[schema(unfrozen)]
struct SavedDock {
    layout: api::DockLayout,
    keys: Vec<(u64, String)>,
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
    /// The layout to keep: `None` while the dock has yet to take the restore it asked for last.
    fn layout(&self) -> Option<api::DockLayout>;
    fn keys(&self) -> Vec<(u64, String)>;
    fn restore(&self, spec: DockSpec);
}

pub(super) fn dock_layout_key(block_type: uuid::Uuid) -> String {
    format!("{}/frame", block_type.simple())
}

fn keep_joined(link: &Rc<ProtocolLink>, editor: Editor) {
    let declares = link.declares.handle();
    let declaring = link.declaring.read_only();
    let pushed = link.pushed;
    let leaving = Rc::downgrade(link);
    on_cleanup(move || {
        if let Some(link) = leaving.upgrade() {
            link.saving.forget();
        }
    });
    keep_layout(
        Rc::downgrade(link),
        &link.host,
        editor,
        move || {
            pushed.track();
            declares.track();
        },
        create_memo(move || declaring.get()),
    );
}

/// Keeps the layout of the editor's dock: `joined`'s where the root hosts it.
pub(super) fn keeper(
    host: EditorHost,
    editor: Editor,
    claimed: Signal<bool>,
    joined: Weak<ProtocolLink>,
) -> DockKeeper {
    DockKeeper::new(move |kept: Option<DockKept>| {
        let Some(kept) = kept else {
            if let Some(joined) = joined.upgrade() {
                keep_joined(&joined, editor);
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
            &host,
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
    host: &EditorHost,
    editor: Editor,
    changed: impl Fn() + 'static,
    declared: Memo<bool>,
) {
    let Some(block_type) = host.block_type() else {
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
        untrack(|| follow_saved(&*kept, saved));
    });
    create_effect(move || {
        changed();
        if !ready.get() || !declared.get() {
            return;
        }
        let Some(kept) = kept.upgrade() else {
            return;
        };
        if let Some(layout) = untrack(|| changed_layout(&*kept)) {
            untrack(|| settings.set(&setting, Some(layout)));
        }
    });
}

fn encoded(kept: &impl Kept) -> Option<Vec<u8>> {
    let mut layout = kept.layout()?;
    layout.tree.focus = None;
    be_wasm_schema::encode(&SavedDock {
        layout,
        keys: kept.keys(),
    })
    .ok()
}

/// Lays the dock out as another instance kept it. What it comes to is no change to keep, even where
/// this instance holds other tabs than that one and so cannot be laid out quite like it: the two
/// would follow each other for good.
fn follow_saved(kept: &impl Kept, saved: Option<Vec<u8>>) {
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
    let current: HashMap<String, TabId> = kept
        .keys()
        .into_iter()
        .map(|(tab, key)| (key, TabId::new(tab)))
        .collect();
    let old: HashMap<u64, String> = saved.keys.into_iter().collect();
    let spec = layout_to_spec(&saved.layout, &mut |path| {
        let key = old.get(&path.tab).filter(|_| path.is_own())?;
        current.get(key).copied()
    });
    kept.restore(spec);
    match encoded(kept) {
        Some(now) => _ = saving.seen.replace(Some(now)),
        None => saving.following.set(true),
    }
}

fn changed_layout(kept: &impl Kept) -> Option<Vec<u8>> {
    let saving = kept.saving();
    let encoded = encoded(kept)?;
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

    /// A joined dock's root takes a restore some frames after it is asked, and what it hosts
    /// meanwhile (as many layouts as the declaration changed in that time) is not the person's
    /// to keep. The root counts the restores it took (`DockHosted::restored`), so nothing is
    /// kept until it has taken the last.
    fn layout(&self) -> Option<api::DockLayout> {
        if !self.host.dock_restored(self.view) {
            return None;
        }
        Some(self.host.dock_hosted(self.view)?.layout)
    }

    fn keys(&self) -> Vec<(u64, String)> {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return Vec::new();
        };
        let mut keys: Vec<(u64, String)> = declaration
            .tabs
            .iter()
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

    fn restore(&self, spec: DockSpec) {
        let spec = windows_outside(spec);
        self.request(DockRequest::Restore(DockState::from_spec(&spec)));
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

    fn layout(&self) -> Option<api::DockLayout> {
        let spec = self.kept.layout.with_untracked(DockState::spec);
        Some(spec_to_layout(&spec, &Own))
    }

    fn keys(&self) -> Vec<(u64, String)> {
        self.kept.keys.with_untracked(|keys| {
            keys.iter()
                .map(|(tab, key)| (tab.value(), key.clone()))
                .collect()
        })
    }

    fn restore(&self, spec: DockSpec) {
        let spec = outside_windows(spec);
        self.kept.restore.call(DockState::from_spec(&spec));
    }
}

fn windows_outside(mut spec: DockSpec) -> DockSpec {
    for window in std::mem::take(&mut spec.windows) {
        let mut tabs = Vec::new();
        if let Some(root) = &window.root {
            node_tabs(root, &mut tabs);
        }
        spec.outside.extend(tabs.into_iter().map(|tab| DockOutside {
            tab,
            place: DockOutsidePlace::Window {
                rect: window.opens.rect(),
            },
        }));
    }
    spec
}

fn outside_windows(mut spec: DockSpec) -> DockSpec {
    let (windows, kept): (Vec<DockOutside>, Vec<DockOutside>) = std::mem::take(&mut spec.outside)
        .into_iter()
        .partition(|outside| matches!(outside.place, DockOutsidePlace::Window { .. }));
    spec.outside = kept;
    for outside in windows {
        let DockOutsidePlace::Window { rect } = outside.place else {
            continue;
        };
        spec.windows.push(DockSpecWindow {
            key: String::new(),
            opens: DockWindowOpening::At(rect),
            placed: None,
            hidden: false,
            root: Some(DockSpecNode::Pane(DockSpecPane {
                key: String::new(),
                entries: vec![DockSpecEntry::Tab(outside.tab)],
                active: 0,
                vertical: false,
                icons_only: false,
                sidebar: SIDEBAR_WIDTH,
                keep: false,
                area: None,
                bare: false,
                hide_empty_bar: false,
            })),
        });
    }
    spec
}

fn node_tabs(node: &DockSpecNode, tabs: &mut Vec<TabId>) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            node_tabs(first, tabs);
            node_tabs(second, tabs);
        }
        DockSpecNode::Pane(pane) => {
            for entry in &pane.entries {
                match entry {
                    DockSpecEntry::Tab(tab) => tabs.push(*tab),
                    DockSpecEntry::Group { root, .. } => node_tabs(root, tabs),
                }
            }
        }
    }
}
