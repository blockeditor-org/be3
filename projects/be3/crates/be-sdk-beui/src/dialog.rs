use beui::styled::on_back;
use std::cell::Cell;
use std::rc::Rc;

use be_sdk::placer::Placer;
use be_sdk::toolkit::Toolkit;
use be_sdk::{DialogAnswer, DialogFrame};
use beui::reactive::*;
use beui::styled::*;
use beui::{BackGesture, Key, KeyAt, KeyPhase, NodeId};

use crate::{Artifact, Editor, LiveExt, keep};

#[derive(Clone, Copy)]
pub(crate) struct DialogControl {
    narrow: Signal<bool>,
    inset: Signal<f32>,
    modal: Signal<bool>,
}

impl DialogControl {
    pub(crate) fn frame(&self, frame: Option<DialogFrame>) {
        let frame = frame.unwrap_or_default();
        self.narrow.set(frame.narrow);
        self.inset.set(frame.bottom_inset);
        self.modal.set(frame.modal);
    }
}

#[component]
pub(crate) fn AppDialog(
    editor: Editor,
    /// Filled with what lays it out in the frame its placer gives it; without one it is laid out as
    /// in a wide one.
    control: Option<Rc<Cell<Option<DialogControl>>>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let narrow = create_signal(false);
    let inset = create_signal(0.0_f32);
    let modal = create_signal(false);
    provide_context(Modality(create_memo(move || modal.get())));
    let wide_or_narrow = create_memo(move || narrow.get());
    provide_context(DialogLayout {
        narrow: wide_or_narrow,
        sheet: wide_or_narrow,
        bottom_inset: create_memo(move || inset.get()),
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
    if let Some(control) = control {
        control.set(Some(DialogControl {
            narrow,
            inset,
            modal,
        }));
    }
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
