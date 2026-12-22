//! The status of a child an editor the root embeds placed (`stack.show-children`), as the stack's instance
//! that serves the editor words it: be-host's root serving and the stack's instance alike.

use be_sdk_api::{
    ChildId, ChildPreview, CreationProgress, DialogStatus, EditorCapabilities, EditorInstanceId,
    InteractionMode, ResizeMode,
};
use be_sdk_manifest::EditorManifest;
use be_wasm_stack_api::{Shown, ShownChild, ShownPreview};
use uuid::Uuid;

use crate::forwarded::Forwarded;
use crate::serving::{HostChildStatus, ServingHost};

/// Said of a child the root shows nothing of and gave no reason for: one whose editor is still
/// being opened.
pub const CHILD_OPENING: &str = "the block's editor is opening";

/// What the host knows of a child beside what the root says of it.
pub struct ChildFacts<'a, H: ServingHost + Default> {
    /// The editor showing it, once open: its manifest, the block it shows (none for a dialog),
    /// and the `Forwarded` serving it with its id there.
    pub shown: Option<(
        &'a EditorManifest,
        Option<Uuid>,
        &'a Forwarded<H>,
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

/// The status of `child`: available once an editor shows it, with what its app's manifest says
/// of that editor. A preview is available at once: waiting while its editor opens, then shown in
/// its placer as a picture, or drawn as its block's label by its placer when its editor draws
/// none. A dialog (a picker, a rename form, an Export dialog) is available at once too: its
/// placer shows its frame while its editor opens.
pub fn child_status<H: ServingHost + Default>(
    child: &ShownChild,
    facts: ChildFacts<'_, H>,
) -> HostChildStatus {
    if let Some(window) = &child.window {
        return window_status(child, window, facts.desktop && facts.by_shell);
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
    let available = manifest.is_some()
        || (dialog_shown && child.error.is_none())
        || (child.preview != ShownPreview::None && child.error.is_none());
    // A dialog's pick, answer and card, as what it told the shell that the root relays says
    // (`stack.tell-shell`).
    let dialog =
        facts
            .shown
            .filter(|(_, block, ..)| block.is_none())
            .map(|(_, _, forwarded, editor)| {
                (
                    forwarded.picked(editor),
                    forwarded.dialog_status(editor),
                    forwarded.card(editor),
                )
            });
    let error = facts
        .shown
        .and_then(|(_, block, ..)| block)
        .and_then(be_host_stack::revisions::error)
        .or_else(|| child.error.clone())
        .or_else(|| (!available).then(|| CHILD_OPENING.to_owned()));
    HostChildStatus {
        child: ChildId(child.child),
        available,
        intrinsic: child
            .intrinsic
            .as_ref()
            .map(|size| be_lib_geometry::Vec2::new(size.width, size.height)),
        active: available && child.active,
        interaction: described.map_or(InteractionMode::Preview, |editor| editor.interaction),
        capabilities: described
            .map_or_else(EditorCapabilities::default, |editor| editor.capabilities),
        resize: described.map_or(ResizeMode::None, |editor| editor.resize),
        error,
        // A root that encodes what no editor can read shows the child with no menu.
        menu: be_sdk_api::ops::decode::<Vec<be_sdk_api::MenuItem>>(&child.menu)
            .and_then(|items| be_sdk_api::MenuEntry::nest(items).ok())
            .unwrap_or_default(),
        creation: facts.creation,
        preview,
        // A host panel the root draws says it is done with its dialog accepted, which closes the
        // popover holding it.
        dialog: match &child.shows {
            Some(Shown::Dialog(shown)) if shown.done => DialogStatus {
                answer: Some(be_sdk_api::DialogAnswer::Accepted),
                ..DialogStatus::default()
            },
            _ => dialog
                .as_ref()
                .map_or_else(DialogStatus::default, |(_, dialog, _)| *dialog),
        },
        picked: dialog.as_ref().and_then(|(picked, ..)| picked.clone()),
        card: dialog.as_ref().is_some_and(|(.., card)| *card),
        title: None,
        icon: None,
        group: None,
        raised: 0,
        rung: 0,
        minimized: 0,
        fullscreen: false,
        notice: None,
        menu_asked: None,
    }
}

/// The status of a program window `child` shows (`shown-child.window`), as a desktop's own shell
/// hears it: available to the desktop shell alone (`available`), and worded from what the window
/// says of itself once its host tells of it, untitled until then.
fn window_status(
    child: &ShownChild,
    window: &be_wasm_stack_api::ShownWindow,
    available: bool,
) -> HostChildStatus {
    let state = window.state.as_ref().filter(|_| available);
    HostChildStatus {
        child: ChildId(child.child),
        available,
        intrinsic: state
            .and_then(|state| state.intrinsic)
            .map(|size| be_lib_geometry::Vec2::new(size.width, size.height)),
        active: available && child.active,
        interaction: InteractionMode::Preview,
        capabilities: EditorCapabilities::default(),
        resize: ResizeMode::None,
        error: (!available).then(|| WINDOW_UNAVAILABLE.to_owned()),
        menu: Vec::new(),
        creation: None,
        preview: ChildPreview::Hosted,
        dialog: DialogStatus::default(),
        picked: None,
        card: false,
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
        minimized: state.map_or(0, |state| state.minimized),
        fullscreen: state.is_some_and(|state| state.fullscreen),
        notice: state.and_then(|state| state.notice.clone()),
        menu_asked: state
            .and_then(|state| state.menu_asked)
            .map(|ask| be_sdk_api::MenuAsk {
                asked: ask.asked,
                at: be_lib_geometry::pos2(ask.x, ask.y),
            }),
    }
}

/// An editor a host opened for the root (`open-editor`): its app and editor, and the block it
/// shows, none for a dialog.
pub struct OpenedEditor {
    pub app: std::sync::Arc<be_sdk_manifest::AppManifest>,
    pub editor: Uuid,
    pub block: Option<Uuid>,
}

impl OpenedEditor {
    /// Its editor's manifest.
    pub fn manifest(&self) -> Option<&EditorManifest> {
        self.app.editor(self.editor.into_bytes())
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
        view
    }

    /// The blocks shown as previews, each once.
    pub fn previewed(&self) -> std::collections::BTreeSet<Uuid> {
        self.shown
            .values()
            .flatten()
            .filter(|child| child.preview == ShownPreview::View)
            .filter_map(|child| match &child.shows {
                Some(Shown::Block(shown)) => Some(Uuid::from_bytes(shown.block)),
                _ => None,
            })
            .collect()
    }

    /// Whether the editor `opened` only draws a preview: a picture in its placer's view, which
    /// closing its block elsewhere leaves.
    pub fn previews(&self, opened: &(u64, u64)) -> bool {
        self.shown.values().flatten().any(|child| {
            child.preview != ShownPreview::None
                && child
                    .shown_in
                    .as_ref()
                    .is_some_and(|shown| (shown.instance, shown.editor) == *opened)
        })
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
        mut status: impl FnMut(PlacingView, &ShownChild) -> HostChildStatus,
        mut show: impl FnMut(PlacingView, Vec<HostChildStatus>),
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

/// What an editor the root embeds told the shell (`tell-shell`), relayed to `forwarded`: the
/// block the shell says has the focus is the host's, whether a block's editor presents, what
/// any editor copied, and what an artifact's exporter (a headless editor) says it makes or why
/// making it failed go on, and a dialog's placer hears the rest, which its status says. For a
/// dialog that told its placer more, answers what it committed (`commit-child`) last, if
/// anything, as a commit told later replaces one told before, so the host makes a creation's
/// block or applies an artifact's settings; none otherwise.
pub fn relay_shell_tell<H: ServingHost + Default>(
    forwarded: &mut Forwarded<H>,
    editor: EditorInstanceId,
    messages: Vec<be_sdk_api::shell_types::ShellMessage>,
    dialog: bool,
) -> Option<Option<be_sdk_api::shell_types::ChildCreation>> {
    use be_sdk_api::shell_types::ShellMessage;
    forwarded.shell_focus(editor, &messages);
    let for_any_editor: Vec<ShellMessage> = messages
        .iter()
        .filter(|message| {
            matches!(
                message,
                ShellMessage::Present(_)
                    | ShellMessage::Copy(_)
                    | ShellMessage::ArtifactDescribed(_)
                    | ShellMessage::ArtifactFailed(_)
            )
        })
        .cloned()
        .collect();
    if !for_any_editor.is_empty() {
        forwarded.shell_told(editor, for_any_editor);
    }
    if !dialog {
        return None;
    }
    // What it copied went on above.
    let messages: Vec<ShellMessage> = messages
        .into_iter()
        .filter(|message| !matches!(message, ShellMessage::Copy(_)))
        .collect();
    if messages.is_empty() {
        return None;
    }
    let commit = messages.iter().rev().find_map(|message| match message {
        ShellMessage::CommitChild(commit) => Some(commit.clone()),
        _ => None,
    });
    forwarded.shell_told(editor, messages);
    Some(commit)
}

#[cfg(test)]
mod tests;
