//! The status of a child an editor the root embeds placed (`stack.show-children`), as the stack's instance
//! that serves the editor words it: be-host's root serving and the stack's instance alike.

use be_sdk_api::{
    ChildId, ChildPreview, ChildStatus, CreationProgress, DialogAnswer, EditorCapabilities,
    EditorInstanceId, EditorState, InteractionMode, ResizeMode, ViewId,
};
use be_sdk_manifest::EditorManifest;
use be_wasm_stack_api::{Shown, ShownChild, ShownPreview};
use uuid::Uuid;

use crate::served_app::ServedApp;
use crate::serving::ServingHost;

/// What the host knows of a child beside what the root says of it.
pub struct ChildFacts<'a, H: ServingHost + Default> {
    /// The editor showing it, once open: its manifest, the block it shows (none for a dialog),
    /// and the `ServedApp` serving it with its id there.
    pub shown: Option<(
        &'a EditorManifest,
        Option<Uuid>,
        &'a ServedApp<H>,
        EditorInstanceId,
    )>,
    /// Until it is open, the editor that will show it, which says how it is placed (its
    /// interaction, capabilities and resizing), as the host knows it at once.
    pub will_show: Option<&'a EditorManifest>,
    /// How far a creation's block got.
    pub creation: Option<CreationProgress>,
    /// Whether its placer is the session's editor, the shell, which alone places program
    /// windows.
    pub by_shell: bool,
    /// Whether the session's editor is the desktop shell (`StartConfig`'s `desktop`), which
    /// alone shows program windows.
    pub desktop: bool,
}

/// Said of a program window placed by an editor other than the desktop shell, which alone
/// places them.
pub const WINDOW_UNAVAILABLE: &str = "only the desktop shows a program's window";

/// The status of `child`, which `view` places: available once an editor shows it and said its first
/// word, having its content (`ServedApp::said`), with what its app's manifest says of that editor.
/// A preview is available at once: waiting while its editor opens, then shown in its placer as a
/// picture, or drawn as its block's label by its placer when its editor draws none. A dialog (a
/// picker, a rename form, an Export dialog) is available at once too: its placer shows its frame
/// while its editor opens. One neither available nor in error is still opening.
pub fn child_status<H: ServingHost + Default>(
    (_, placer, view): PlacingView,
    child: &ShownChild,
    facts: ChildFacts<'_, H>,
) -> ChildStatus {
    let placed_by = (EditorInstanceId(placer), ViewId(view));
    if let Some(window) = &child.window {
        return window_status(placed_by, child, window, facts.desktop && facts.by_shell);
    }
    let manifest = facts.shown.map(|(manifest, ..)| manifest);
    let described = manifest.or(facts.will_show);
    let preview = match child.preview {
        ShownPreview::None => ChildPreview::Hosted,
        ShownPreview::Label => ChildPreview::Label,
        // Its picture, once offered to its placer (`preview-picture.offered`), says it is an
        // image.
        ShownPreview::View => match child
            .picture
            .and_then(|picture| Some((picture.image, picture.offered?)))
        {
            Some((image, offered)) => ChildPreview::Image(be_sdk_api::PreviewImage {
                image,
                width: offered.width,
                height: offered.height,
            }),
            None => ChildPreview::Waiting,
        },
    };
    let dialog_shown = matches!(child.shows, Some(Shown::Dialog(_)));
    let said = (facts.shown).and_then(|(_, _, app, editor)| app.said(editor));
    let available = said.is_some()
        || (dialog_shown && child.error.is_none())
        || (child.preview != ShownPreview::None && child.error.is_none());
    let error = facts
        .shown
        .and_then(|(_, block, ..)| block)
        .and_then(be_host_stack::revisions::error)
        .or_else(|| child.error.clone());
    let mut state = said.cloned().unwrap_or_default();
    // Placed to fit its content, the size it wants is the room that took.
    if let Some(room) = &child.room {
        state.intrinsic = Some(be_lib_geometry::Vec2::new(room.width, room.height));
    }
    ChildStatus {
        instance: placed_by.0,
        view: placed_by.1,
        child: ChildId(child.child),
        state,
        card: child.card,
        // A root that encodes what no editor can read shows the child with no menu.
        frame: be_sdk_api::ops::decode(&child.frame).unwrap_or_default(),
        available,
        active: available && child.active,
        taken_back: child.taken_back,
        interaction: described.map_or(InteractionMode::Preview, |editor| editor.interaction),
        capabilities: described
            .map_or_else(EditorCapabilities::default, |editor| editor.capabilities),
        resize: described.map_or(ResizeMode::None, |editor| editor.resize),
        error,
        reopens: child.reopens,
        creation: facts.creation,
        preview,
        // A host panel the root draws says it is done with its dialog accepted, which closes the
        // popover holding it. One that shows nothing closes too.
        answer: match &child.shows {
            Some(Shown::Dialog(shown)) if shown.done => Some(DialogAnswer::Accepted),
            Some(Shown::Dialog(_)) if child.error.is_some() => Some(DialogAnswer::Dismissed),
            _ => facts
                .shown
                .and_then(|(_, _, app, editor)| app.answer(editor)),
        },
        picked: facts
            .shown
            .and_then(|(_, _, app, editor)| app.picked(editor)),
        title: None,
        icon: None,
        group: None,
        raised: 0,
        rung: 0,
        unresponsive: false,
        notice: None,
    }
}

/// The status of a program window `child` shows (`shown-child.window`), as a desktop's own shell
/// hears it: available to the desktop shell alone (`available`), and worded from what the window
/// says of itself once its host tells of it, untitled until then.
fn window_status(
    (instance, view): (EditorInstanceId, ViewId),
    child: &ShownChild,
    window: &be_wasm_stack_api::ShownWindow,
    available: bool,
) -> ChildStatus {
    let state = window.state.as_ref().filter(|_| available);
    ChildStatus {
        instance,
        view,
        child: ChildId(child.child),
        state: EditorState {
            intrinsic: state
                .and_then(|state| state.intrinsic)
                .map(|size| be_lib_geometry::Vec2::new(size.width, size.height)),
            presents: state.is_some_and(|state| state.fullscreen),
            ..EditorState::default()
        },
        card: false,
        frame: Default::default(),
        available,
        active: available && child.active,
        taken_back: child.taken_back,
        interaction: InteractionMode::Preview,
        capabilities: EditorCapabilities::default(),
        resize: ResizeMode::None,
        error: (!available).then(|| WINDOW_UNAVAILABLE.to_owned()),
        reopens: false,
        creation: None,
        preview: ChildPreview::Hosted,
        answer: None,
        picked: None,
        title: state.map(|state| state.title.clone()),
        icon: state
            .and_then(|state| state.icon.as_ref())
            .map(|icon| be_sdk_api::Picture {
                width: icon.width,
                height: icon.height,
                rgba: icon.rgba.clone(),
            }),
        group: state
            .map(|state| state.group.clone())
            .filter(|group| !group.is_empty()),
        raised: state.map_or(0, |state| state.raised),
        rung: state.map_or(0, |state| state.rung),
        unresponsive: state.is_some_and(|state| state.unresponsive),
        notice: state.and_then(|state| state.notice.clone()),
    }
}

/// An editor a host opened for the root (`open-editor`): its app and editor, and the block it
/// shows with its view block, none for a dialog.
pub struct OpenedEditor {
    pub app: std::sync::Arc<be_sdk_manifest::AppManifest>,
    pub editor: Uuid,
    pub block: Option<Uuid>,
    pub view: Option<Uuid>,
}

impl OpenedEditor {
    /// Its editor's manifest.
    pub fn manifest(&self) -> Option<&EditorManifest> {
        self.app.editor(self.editor)
    }
}

/// Each editor opened, as drive's `running` lists it: its app's id, its block, or `-` for one
/// that shows none (a dialog), and the root's instance it runs in, in order.
pub fn running<'a>(
    opened: impl IntoIterator<Item = (u64, &'a be_sdk_manifest::AppManifest, Option<Uuid>)>,
) -> Vec<String> {
    let mut running: Vec<String> = opened
        .into_iter()
        .map(|(instance, app, block)| {
            let block = block.map_or_else(|| "-".to_owned(), |block| block.to_string());
            format!("{} {block} in {instance}", app.identity.id)
        })
        .collect();
    running.sort_unstable();
    running
}

/// A view of an editor the root embeds: the root's instance, the editor and the view.
pub type PlacingView = (u64, u64, u64);

/// The children each view of the editors the root embeds places, as the root last showed them
/// (`show-children`), and which editor places which, by the root's instance and the editor, as
/// a show request goes to the nearest placer that shows blocks.
#[derive(Default)]
pub struct Placed {
    pub placers: std::collections::HashMap<(u64, u64), (u64, u64)>,
    pub shown: std::collections::HashMap<PlacingView, Vec<ShownChild>>,
    /// The editors that only draw a preview.
    previewing: std::collections::HashSet<(u64, u64)>,
}

impl Placed {
    /// The children `view` places now, as the root shows them: answers the view, whose
    /// statuses are to be worded again.
    pub fn show(&mut self, view: PlacingView, children: Vec<ShownChild>) -> PlacingView {
        match children.is_empty() {
            true => self.shown.remove(&view),
            false => self.shown.insert(view, children),
        };
        // The editor places what each of its views places: a view shown anew (a dock tab
        // opening a block) leaves the children of its others (the Files tab beside it) placed
        // by it.
        let placer = (view.0, view.1);
        self.placers.retain(|_, held| *held != placer);
        for ((instance, editor, _), children) in &self.shown {
            if (*instance, *editor) != placer {
                continue;
            }
            for child in children {
                if let Some(opened) = &child.shown_in {
                    self.placers
                        .insert((opened.instance, opened.editor), placer);
                }
            }
        }
        let previewing = self
            .shown
            .values()
            .flatten()
            .filter(|child| child.preview != ShownPreview::None)
            .filter_map(|child| child.shown_in.as_ref())
            .map(|shown| (shown.instance, shown.editor))
            .collect();
        if self.previewing != previewing {
            self.previewing = previewing;
            // Which blocks are open in an editor here, for their host components, changed too.
            crate::serving::roles_changed();
        }
        view
    }

    /// Which child of `placer` the editor `opened` shows.
    pub fn child(&self, placer: (u64, u64), opened: (u64, u64)) -> Option<be_sdk_api::ChildId> {
        let views = self.shown.iter();
        let mut placed = views
            .filter(|((instance, editor, _), _)| (*instance, *editor) == placer)
            .flat_map(|(_, children)| children);
        let shows = |child: &&ShownChild| {
            let shown = child.shown_in.as_ref();
            shown.is_some_and(|shown| (shown.instance, shown.editor) == opened)
        };
        Some(be_sdk_api::ChildId(placed.find(shows)?.child))
    }

    /// The blocks shown as previews, each once.
    pub fn previewed(&self) -> std::collections::BTreeSet<Uuid> {
        self.shown
            .values()
            .flatten()
            .filter(|child| child.preview == ShownPreview::View)
            .filter_map(|child| match &child.shows {
                Some(Shown::Block(shown)) => Some(shown.block),
                _ => None,
            })
            .collect()
    }

    /// Whether the editor `opened` only draws a preview: a picture in its placer's view, which
    /// closing its block elsewhere leaves, and for which this device does not host the block.
    pub fn previews(&self, opened: &(u64, u64)) -> bool {
        self.previewing.contains(opened)
    }

    /// The views showing a child whose block's error (`error`, a revision's that cannot be read)
    /// is not what `told` says its placer was last told, and each such block's error now: a
    /// block `told` does not name was worded with its error as it was shown, so has not changed.
    /// `block_of` is the block the editor a child is shown in edits.
    pub fn errors_changed(
        &self,
        told: &std::collections::HashMap<Uuid, Option<String>>,
        block_of: impl Fn(&be_wasm_stack_api::OpenedIn) -> Option<Uuid>,
        error: impl Fn(Uuid) -> Option<String>,
    ) -> (
        Vec<PlacingView>,
        std::collections::HashMap<Uuid, Option<String>>,
    ) {
        let mut errors = std::collections::HashMap::new();
        let mut changed = Vec::new();
        let mut views: Vec<&PlacingView> = self.shown.keys().collect();
        views.sort_unstable();
        for view in views {
            for child in &self.shown[view] {
                let Some(block) = child.shown_in.as_ref().and_then(&block_of) else {
                    continue;
                };
                let now = errors.entry(block).or_insert_with(|| error(block));
                if told.get(&block).is_some_and(|told| told != now) && !changed.contains(view) {
                    changed.push(*view);
                }
            }
        }
        (changed, errors)
    }

    /// The placer of the editor `key`, its placer, and so on outward.
    pub fn around(&self, key: (u64, u64)) -> impl Iterator<Item = (u64, u64)> {
        std::iter::successors(self.placers.get(&key), |key| self.placers.get(key))
            .copied()
            .take(self.placers.len())
    }

    /// The editors showing the children `placer` places, in the order of its views and theirs.
    pub fn within(&self, placer: (u64, u64)) -> Vec<(u64, u64)> {
        let mut views: Vec<_> = self
            .shown
            .iter()
            .filter(|((instance, editor, _), _)| (*instance, *editor) == placer)
            .collect();
        views.sort_unstable_by_key(|(view, _)| **view);
        views
            .into_iter()
            .flat_map(|(_, children)| children)
            .filter_map(|child| child.shown_in.as_ref())
            .map(|shown| (shown.instance, shown.editor))
            .collect()
    }

    /// Lets go of what it kept of the editors `gone` names, which closed.
    pub fn forget(&mut self, gone: impl Fn(&(u64, u64)) -> bool) {
        self.placers
            .retain(|child, placer| !gone(child) && !gone(placer));
        self.shown
            .retain(|(instance, editor, _), _| !gone(&(*instance, *editor)));
    }

    /// Words again the statuses of the children `views` place, sorted and once each, as
    /// `status` words each, and tells each view's editor them (`show`).
    pub fn word(
        &self,
        mut views: Vec<PlacingView>,
        mut status: impl FnMut(PlacingView, &ShownChild) -> ChildStatus,
        mut show: impl FnMut(PlacingView, Vec<ChildStatus>),
    ) {
        views.sort_unstable();
        views.dedup();
        for view in views {
            let statuses = self.shown.get(&view).map_or_else(Vec::new, |children| {
                children.iter().map(|child| status(view, child)).collect()
            });
            show(view, statuses);
        }
    }
}

#[cfg(test)]
mod tests;
