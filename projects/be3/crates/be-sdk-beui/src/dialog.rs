use beui::styled::on_back;

use be_sdk::DialogAnswer;
use be_sdk::placer::Placer;
use be_sdk::toolkit::Toolkit;
use beui::reactive::*;
use beui::styled::*;
use beui::{BackGesture, Key, KeyAt, KeyPhase, NodeId};

use crate::{Artifact, Editor, LiveExt, keep};

#[component]
pub(crate) fn AppDialog(editor: Editor, #[prop(children)] content: Build<NodeId>) -> NodeId {
    // Placed as anything else, it is laid out as in a wide one that blocks nothing.
    let shown = editor.dialog().signal();
    let narrow = create_memo(move || shown.get().is_some_and(|shown| shown.narrow));
    let modal = create_memo(move || shown.get().is_some_and(|shown| shown.modal));
    provide_context(Modality(modal));
    provide_context(DialogLayout {
        narrow,
        sheet: narrow,
    });
    let dismissal = DialogDismissal::new();
    provide_context(dismissal);
    let handled = create_memo(move || dismissal.handled());
    let toolkit = Toolkit::of(editor);
    let dismiss = Callback::new(move |()| {
        if !dismissal.dismiss() {
            Placer::of(editor).close(DialogAnswer::Dismissed);
        }
    });
    create_effect(move || {
        if handled.get() {
            keep(toolkit.on_dismiss(move |()| dismiss.call(())));
        }
    });
    on_key(
        KeyAt::Root,
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let escape = event
                .press()
                .is_some_and(|press| press.key == Key::Escape && press.pressed && !press.repeat);
            if escape {
                dismiss.call(());
            }
            escape
        },
    );
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            dismiss.call(());
        }
    });
    content.call()
}

#[component]
pub(crate) fn SettingsDialog(
    artifact: Artifact,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let settings = artifact.settings().signal();
    let saved = artifact.saved_settings().signal();
    let unchanged =
        create_memo(move || settings.with(|settings| saved.with(|saved| settings == saved)));
    let cancel = Placer::of(artifact.editor());
    let body = content.call();
    view! {
        <DialogBody
            title="Dynamic artifact settings"
            id="artifact-settings"
            actions={vec![
                DialogAction::cancel("Cancel"),
                DialogAction::primary("Apply", move || artifact.apply_settings())
                    .disabled(unchanged),
            ]}
            on_dismiss={move || cancel.close(DialogAnswer::Dismissed)}
        >
            {body}
        </DialogBody>
    }
}
