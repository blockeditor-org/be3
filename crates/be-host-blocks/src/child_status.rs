//! The status of a child an editor the root embeds placed (`host.show-children`), as the host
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
    pub shown: Option<(&'a EditorManifest, Option<Uuid>, &'a Forwarded<H>, EditorInstanceId)>,
    /// Until it is open, the editor that will show it, which says how it is placed (its
    /// interaction, capabilities and resizing), as the host knows it at once.
    pub will_show: Option<&'a EditorManifest>,
    /// How far a creation's block got.
    pub creation: Option<CreationProgress>,
}

/// The status of `child`: available once an editor shows it, with what its app's manifest says
/// of that editor. A preview is available at once: waiting while its editor opens, then shown in
/// its placer as a picture, or drawn as its block's label by its placer when its editor draws
/// none. A dialog (a picker, a rename form, an Export dialog) is available at once too: its
/// placer shows its frame while its editor opens.
pub fn child_status<H: ServingHost + Default>(child: &ShownChild, facts: ChildFacts<'_, H>) -> HostChildStatus {
    let manifest = facts.shown.map(|(manifest, ..)| manifest);
    let described = manifest.or(facts.will_show);
    let preview = match child.preview {
        ShownPreview::None => ChildPreview::Hosted,
        ShownPreview::Label => ChildPreview::Label,
        // Its picture, once offered to its placer, says it is an image.
        ShownPreview::View => ChildPreview::Waiting,
    };
    let dialog_shown = matches!(child.shows, Some(Shown::Dialog(_)));
    let available = manifest.is_some()
        || (dialog_shown && child.error.is_none())
        || (child.preview != ShownPreview::None && child.error.is_none());
    // A dialog's pick, answer and card, as what it told the shell that the root relays says
    // (`host.tell-shell`).
    let dialog = facts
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
        // A host panel the root draws says it is done as be-host's own does: its dialog
        // accepted, which closes the popover holding it.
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
