use std::any::Any;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use be_lib_geometry::{Rect, Vec2};
use be_lib_stable_hash::HashSet;
use be_sdk_api::{FitArea, FrameChrome, ViewChange};
use uuid::Uuid;

use super::{ChildState, ContentCache, OwnedEditor, PlacedChild, PointScale};
use crate::live::{Live, Subject};
use crate::toolkit::Toolkit;

/// What an editor is told of the frame it is in, and says of it.
impl Toolkit {
    /// The size its content wants (`Editor::set_intrinsic_size`), none until it says one.
    pub fn intrinsic_size(&self) -> Live<Option<Vec2>> {
        let host = self.0.host();
        let said = Rc::clone(&host.said);
        let read = move || said.borrow().intrinsic;
        Live::new(host.told(), Subject::Intrinsic, read)
    }

    /// Sets what it is laid out at, which the editors beside it share.
    pub fn set_scale(&self, scale: PointScale) {
        self.0.state().scale.set(scale);
    }

    pub fn to_host(&self, rect: Rect) -> Rect {
        rect.scaled(self.ratio().recip())
    }

    pub fn occlude(&self, rect: Rect) {
        self.0.host().occlude(self.to_host(rect));
    }

    /// Tells the host where the shown view's content is.
    pub fn report_content(&self, rect: Rect) {
        self.0.host().report_content(self.to_host(rect));
    }

    /// Reports where the editor's content was laid out, in the frame's points: `placed` tells of a
    /// move here, in the layout that moved it. Where an editor with a camera is first is heard in
    /// the next frame, as the host sets the camera by it: until then the editor would load what it
    /// never shows.
    pub fn place_content(&self, rect: Rect) {
        let state = self.0.state();
        state.content_rect.set(rect);
        let (host, shown) = (&state.host, &state.shown);
        let placed = shown.placed.get();
        if placed == rect {
            return;
        }
        if !placed.is_positive() && host.capabilities().pan_and_zoom {
            host.request_frame_in(std::time::Duration::ZERO);
            return;
        }
        shown.placed.set(rect);
        shown.tell();
    }

    /// Reports where the editor's canvas was laid out, in the frame's points: `canvas()` is
    /// the camera in its own points from then on, and tells of it here.
    pub fn place_canvas(&self, rect: Rect) {
        let state = self.0.state();
        let shown = &state.shown;
        if shown.canvas_rect.get() == rect {
            return;
        }
        shown.canvas_rect.set(rect);
        // A preview is drawn through no camera, which only its frame knows it is (`begin_frame`).
        let framed = shown.world.get().is_some();
        shown.canvas.set(self.0.canvas_view().filter(|_| framed));
        shown.tell();
    }

    pub fn keep_fitted(&self, area: Option<FitArea>) {
        self.0.host().change_view(ViewChange::KeepFitted(area));
    }

    /// For a toolkit: `take`, which calls `begin_frame`, takes the turns of an editor nothing shows
    /// (`Opening::Host`, `Opening::Artifact`), which no frame does.
    pub fn on_turn(&self, take: impl Fn() + 'static) {
        *self.0.state().turn.borrow_mut() = Some(Rc::new(take));
    }

    pub(crate) fn take_turn(&self) {
        let take = self.0.state().turn.borrow().clone();
        match take {
            Some(take) => take(),
            None => self.begin_frame(),
        }
    }

    /// Takes the editor's turn: tells its callbacks what changed since the last.
    pub fn begin_frame(&self) {
        let inner = self.0.state();
        let ratio = self.ratio();
        let rescaled = inner.seen_ratio.replace(Some(ratio)) != Some(ratio);
        let pushed = inner.pushed.replace(false) | rescaled;
        if pushed {
            inner.host.flush_changes();
        }
        let mut due = std::mem::take(&mut *inner.contents.due.borrow_mut());
        if pushed {
            due.extend(inner.host.updated_content());
        }
        pump(&inner.contents, due);
        let wakes = inner.wakes.borrow().clone();
        for (_, woken, run) in wakes {
            if woken.swap(false, Ordering::AcqRel) {
                run();
            }
        }
        let (host, shown) = (&inner.host, &inner.shown);
        shown.placed.set(inner.content_rect.get());
        if pushed {
            let in_frame = |rect: Rect| rect.scaled(ratio);
            shown.chrome.set(host.chrome() == FrameChrome::Drawn);
            shown.bars_kept.set(host.chrome() != FrameChrome::None);
            shown
                .placed_content
                .set(host.placed_content().map(in_frame));
            shown.frame_anchor.set(host.frame_anchor().map(in_frame));
            shown.editable.set(host.editable());
            shown.presenting.set(host.presenting());
            shown.on_canvas.set(host.on_canvas());
            shown.on_phone.set(host.on_phone());
            shown.visible.set(host.visible());
            let scale = self.0.view_scale();
            let world = |rect: Rect| rect.size() / scale.max(f32::EPSILON);
            shown.canvas.set(self.0.canvas_view());
            shown.world.set(self.0.view_rect().map(world));
            shown.scale.set(scale);
            shown
                .in_place
                .set(host.view_frame().is_some_and(|frame| frame.placed));
        }
        let pixels_per_point = inner.scale.get().pixels_per_point;
        shown.pixels_per_point.set(pixels_per_point);
        shown.tell();
        if pushed || inner.children.take_moved() {
            inner.children.follow(host);
        }
        if pushed {
            host.tell_happened();
        }
    }

    pub fn add_child(
        &self,
        on_state: impl Fn(&ChildState) + 'static,
        on_details: impl Fn() + 'static,
        on_focus: impl Fn() + 'static,
    ) -> PlacedChild {
        self.0.state().children.add(on_state, on_details, on_focus)
    }

    /// The scale it is laid out at (`set_scale`).
    pub fn ratio(&self) -> f32 {
        self.0.state().scale.get().ratio
    }

    /// Another editor of its block, for a view with children of its own: they share the content
    /// they read and the scale they are shown at.
    pub fn beside(&self) -> OwnedEditor {
        OwnedEditor::beside(self.0)
    }

    /// Whether the editor is still open.
    pub fn is_open(&self) -> bool {
        self.0.is_open()
    }

    /// What a toolkit keeps of the editor until it closes, as `make` makes it on the first ask.
    pub fn kept<T: 'static>(&self, make: impl FnOnce() -> T) -> Rc<T> {
        let state = self.0.state();
        let held = state.toolkit.borrow().clone();
        let kept = held.unwrap_or_else(|| {
            let made: Rc<dyn Any> = Rc::new(make());
            *state.toolkit.borrow_mut() = Some(Rc::clone(&made));
            made
        });
        kept.downcast().expect("an app has one toolkit")
    }
}

fn pump(contents: &ContentCache, blocks: Vec<Option<Uuid>>) {
    let pumps: Vec<_> = {
        let held = contents.pumps.borrow();
        let mut pumped = HashSet::default();
        blocks
            .into_iter()
            .filter(|block| pumped.insert(*block))
            .filter_map(|block| held.get(&block).cloned())
            .collect()
    };
    for pump in pumps {
        pump();
    }
}
