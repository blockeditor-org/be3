use std::cell::Cell;
use std::rc::Rc;

use be_lib_geometry::{CanvasView, Rect, Vec2};

use super::Editor;
use crate::host::Host;
use crate::live::{Live, Subject, Told};

/// Which value of how an editor is shown.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum ShownValue {
    Chrome,
    BarsKept,
    PlacedContent,
    FrameAnchor,
    Editable,
    Presenting,
    OnCanvas,
    OnPhone,
    Placed,
    Canvas,
    CanvasRect,
    World,
    Scale,
    InPlace,
    PixelsPerPoint,
    Visible,
}

/// How an editor is shown, in its frame's points. It is told apart from what its host says of the
/// rest, as the editors of one instance (its view, its preview) share their host.
pub(super) struct ShownEditor {
    told: Rc<Told>,
    pub(super) chrome: Shown<bool>,
    pub(super) bars_kept: Shown<bool>,
    pub(super) placed_content: Shown<Option<Rect>>,
    pub(super) frame_anchor: Shown<Option<Rect>>,
    pub(super) editable: Shown<bool>,
    pub(super) presenting: Shown<bool>,
    pub(super) on_canvas: Shown<bool>,
    pub(super) on_phone: Shown<bool>,
    pub(super) placed: Shown<Rect>,
    pub(super) canvas: Shown<Option<CanvasView>>,
    pub(super) canvas_rect: Shown<Rect>,
    pub(super) world: Shown<Option<Vec2>>,
    pub(super) scale: Shown<f32>,
    pub(super) in_place: Shown<bool>,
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

    pub(super) fn get(&self) -> T {
        self.value.get()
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
            chrome: Shown::new(told, ShownValue::Chrome, true),
            bars_kept: Shown::new(told, ShownValue::BarsKept, true),
            placed_content: Shown::new(told, ShownValue::PlacedContent, None),
            frame_anchor: Shown::new(told, ShownValue::FrameAnchor, None),
            editable: Shown::new(told, ShownValue::Editable, host.editable()),
            presenting: Shown::new(told, ShownValue::Presenting, false),
            on_canvas: Shown::new(told, ShownValue::OnCanvas, false),
            on_phone: Shown::new(told, ShownValue::OnPhone, false),
            placed: Shown::new(told, ShownValue::Placed, Rect::ZERO),
            canvas: Shown::new(told, ShownValue::Canvas, None),
            canvas_rect: Shown::new(told, ShownValue::CanvasRect, Rect::ZERO),
            world: Shown::new(told, ShownValue::World, None),
            scale: Shown::new(told, ShownValue::Scale, 1.0),
            in_place: Shown::new(told, ShownValue::InPlace, false),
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

    /// Whether the host shows this instance's chrome this frame. It is false for a block
    /// edited inside a canvas, a slide in a deck, or while a child has taken the frame; hide
    /// sidebars and bars when it reads false.
    pub fn chrome_shown(&self) -> Live<bool> {
        self.state().shown.chrome.live()
    }

    /// Whether the bars of its dock have what they show: while its chrome shows, and while a child
    /// holds that, so they are there again in the frame the child leaves.
    pub fn bars_kept(&self) -> Live<bool> {
        self.state().shown.bars_kept.live()
    }

    /// Whether it lies on a canvas, which everyone sees the same amount of.
    pub fn on_canvas(&self) -> Live<bool> {
        self.state().shown.on_canvas.live()
    }

    /// Whether the shell lays out as on a phone.
    pub fn on_phone(&self) -> Live<bool> {
        self.state().shown.on_phone.live()
    }

    /// Where the editor's content is laid out.
    pub fn placed(&self) -> Live<Rect> {
        self.state().shown.placed.live()
    }

    /// For a child that took its parent's frame: the rect it was placed at. Content outside
    /// it is where the parent's world shows, and a press there gives the frame back, so a
    /// child drawing a world of its own clips it here.
    pub fn placed_content(&self) -> Live<Option<Rect>> {
        self.state().shown.placed_content.live()
    }

    pub fn frame_anchor(&self) -> Live<Option<Rect>> {
        self.state().shown.frame_anchor.live()
    }

    pub fn pixels_per_point(&self) -> Live<f32> {
        self.state().shown.pixels_per_point.live()
    }

    /// The host's camera in the points of the editor's canvas (`place_canvas`). Until the canvas is
    /// first laid out it is taken to be at the frame's corner.
    pub fn canvas(&self) -> Live<Option<CanvasView>> {
        self.state().shown.canvas.live()
    }

    /// Where the editor's canvas is laid out: the corner to take off a point the pointer gives to
    /// have it in `canvas()`'s points. The two change together, so they never disagree for a
    /// frame. It is `Rect::ZERO` until the canvas is first laid out.
    pub fn canvas_rect(&self) -> Live<Rect> {
        self.state().shown.canvas_rect.live()
    }

    /// The size of the world the host's camera shows, none without one.
    pub fn world(&self) -> Live<Option<Vec2>> {
        self.state().shown.world.live()
    }

    pub fn scale(&self) -> Live<f32> {
        self.state().shown.scale.live()
    }

    /// Whether it shows where another editor placed it, with no camera of its own: `world()` is
    /// then the size it told (`set_intrinsic_size`), so it centres its canvas on what that is the
    /// size of.
    pub fn in_place(&self) -> Live<bool> {
        self.state().shown.in_place.live()
    }
}
