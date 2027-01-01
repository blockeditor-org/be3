use std::cell::Cell;
use std::rc::Rc;

use be_lib_geometry::Rect;
use be_sdk_api::DialogFrame;

use super::Editor;
use crate::host::Host;
use crate::live::{Live, Subject, Told};

/// Which value of how an editor is shown.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum ShownValue {
    FrameAnchor,
    Editable,
    Presenting,
    OnPhone,
    Dialog,
    Placed,
    PixelsPerPoint,
    Visible,
}

/// How an editor is shown, in its frame's points. It is told apart from what its host says of the
/// rest, as the editors of one instance (its view, its preview) share their host.
pub(super) struct ShownEditor {
    told: Rc<Told>,
    pub(super) frame_anchor: Shown<Option<Rect>>,
    pub(super) editable: Shown<bool>,
    pub(super) presenting: Shown<bool>,
    pub(super) on_phone: Shown<bool>,
    pub(super) dialog: Shown<Option<DialogFrame>>,
    pub(super) placed: Shown<Rect>,
    pub(super) pixels_per_point: Shown<f32>,
    pub(super) visible: Shown<bool>,
}

pub(super) struct Shown<T> {
    told: Rc<Told>,
    subject: Subject,
    value: Rc<Cell<T>>,
}

impl<T: Copy + PartialEq + 'static> Shown<T> {
    fn new(told: &Rc<Told>, subject: ShownValue, value: T) -> Self {
        Self {
            told: Rc::clone(told),
            subject: Subject::Shown(subject),
            value: Rc::new(Cell::new(value)),
        }
    }

    /// Sets it, which the next `ShownEditor::tell` tells if it changed.
    pub(super) fn set(&self, value: T) {
        if self.value.replace(value) != value {
            self.told.note(self.subject.clone());
        }
    }

    fn live(&self) -> Live<T> {
        let value = Rc::clone(&self.value);
        Live::new(&self.told, self.subject.clone(), move || value.get())
    }
}

impl ShownEditor {
    pub(super) fn of(host: &Host) -> Self {
        let told = &Rc::<Told>::default();
        Self {
            frame_anchor: Shown::new(told, ShownValue::FrameAnchor, None),
            editable: Shown::new(told, ShownValue::Editable, host.editable()),
            presenting: Shown::new(told, ShownValue::Presenting, false),
            on_phone: Shown::new(told, ShownValue::OnPhone, false),
            dialog: Shown::new(told, ShownValue::Dialog, None),
            placed: Shown::new(told, ShownValue::Placed, Rect::ZERO),
            pixels_per_point: Shown::new(told, ShownValue::PixelsPerPoint, 1.0),
            visible: Shown::new(told, ShownValue::Visible, false),
            told: Rc::clone(told),
        }
    }

    /// Tells what was set since, all of it being set.
    pub(super) fn tell(&self) {
        self.told.flush();
    }
}

/// How the editor is shown. What is placed or laid out is in the frame's points, and changes in the
/// layout that moved it; the rest changes in the editor's turn.
impl Editor {
    pub fn editable(&self) -> Live<bool> {
        self.state().shown.editable.live()
    }

    /// Whether the person sees it now, for what is shared of who looks at it.
    pub fn visible(&self) -> Live<bool> {
        self.state().shown.visible.live()
    }

    /// Whether it has the whole window with no chrome (`present`).
    pub fn presenting(&self) -> Live<bool> {
        self.state().shown.presenting.live()
    }

    /// Whether the shell lays out as on a phone.
    pub fn on_phone(&self) -> Live<bool> {
        self.state().shown.on_phone.live()
    }

    /// How its dialog is laid out, while it is shown as one.
    pub fn dialog(&self) -> Live<Option<DialogFrame>> {
        self.state().shown.dialog.live()
    }

    /// Where the editor's content is laid out.
    pub fn placed(&self) -> Live<Rect> {
        self.state().shown.placed.live()
    }

    pub fn frame_anchor(&self) -> Live<Option<Rect>> {
        self.state().shown.frame_anchor.live()
    }

    pub fn pixels_per_point(&self) -> Live<f32> {
        self.state().shown.pixels_per_point.live()
    }
}
