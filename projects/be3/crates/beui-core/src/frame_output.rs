//! What a context's frame produced (`Context::run`): each window's shapes, filters, damage and
//! the move it may copy, what escaped layers painted, and what the frame asks of the platform.

use std::rc::Rc;
use std::time::Duration;

use accesskit::TreeUpdate;
use beui_types::geometry::Region;
use beui_types::layer::EscapedLayer;
use beui_types::{ActionGroup, Rect, Vec2, WindowId, WindowRequest};

use crate::accessibility::{self, Fragment};
use crate::display::Layer;
use crate::filter::Filter;
use crate::painter::Shape;
use crate::program::accessibility_dump::{AccessibilityDump, Rendered, TestIds};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::{ClipboardRead, PasteRequest};
use be_lib_window_system::file_picker::FilePickRequest;
use be_lib_window_system::file_saver::FileSaveRequest;
use be_lib_window_system::window::WindowState;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Moved {
    pub from: Rect,
    pub by: beui_types::Vec2,
}

impl Moved {
    pub fn to(&self) -> Rect {
        self.from.translate(self.by)
    }

    /// Whether this moves by whole pixels at `pixels_per_point`, which a copy needs: a copy by a
    /// rounded offset lands off, more with every move.
    pub fn whole_pixels(&self, pixels_per_point: f32) -> bool {
        let whole = |value: f32| {
            ((value * pixels_per_point).round() - value * pixels_per_point).abs() < 1e-3
        };
        whole(self.by.x) && whole(self.by.y)
    }
}

#[derive(Clone)]
pub struct WindowOutput {
    pub id: WindowId,
    pub size: Vec2,
    pub layers: Rc<Vec<Layer>>,
    pub window: WindowState,
    pub changed: bool,
    pub damage: Region,
    pub moved: Option<Moved>,
    pub pixels_per_point: f32,
}

impl WindowOutput {
    pub fn shapes(&self) -> Vec<Shape> {
        crate::display::flatten(&self.layers)
    }

    pub fn filters(&self) -> Vec<Filter> {
        crate::display::filters(&self.layers)
    }

    pub fn damaged(&self) -> Option<Region> {
        let damage = self.unmoved();
        (!damage.is_empty()).then_some(damage)
    }

    pub fn moved(&self) -> Option<Moved> {
        self.moved
    }

    pub fn unmoved(&self) -> Region {
        match self.moved {
            Some(moved) => self.damage.union(moved.to().into()),
            None => self.damage,
        }
    }

    pub fn damage(&self) -> Option<Rect> {
        let bounds = self.unmoved().bounds();
        bounds.is_positive().then_some(bounds)
    }
}

#[derive(Clone)]
pub struct EscapedOutput {
    pub layer: EscapedLayer,
    pub output: WindowOutput,
}

pub struct FrameOutput {
    pub windows: Vec<WindowOutput>,
    pub escaped: Vec<EscapedOutput>,
    pub window_requests: Vec<WindowRequest>,
    pub(crate) dump: Option<AccessibilityDump>,
    pub fullscreen: Option<bool>,
    pub close_requested: bool,
    pub raise_requested: bool,
    pub copied: Option<Clip>,
    /// What the frame handed to the platform's share sheet.
    pub shared: Option<Clip>,
    pub paste: Option<PasteRequest>,
    pub clipboard_reads: Vec<ClipboardRead>,
    pub file_picks: Vec<FilePickRequest>,
    pub file_saves: Vec<FileSaveRequest>,
    pub repaint: bool,
    pub repaint_after: Duration,
    pub animating: bool,
    pub(crate) accessibility: Vec<Fragment>,
    /// While automated, every document's actions (`Actions::every_document_action`), then what the host
    /// published this frame (`Actions::publish`).
    pub actions: Vec<ActionGroup>,
    pub unran_actions: Vec<String>,
    pub hits: Option<Vec<String>>,
    pub comps: Option<Vec<String>>,
    pub overflows: Vec<String>,
    pub window_overflows: Vec<(WindowId, String)>,
    pub typed: Vec<beui_types::Input>,
    pub(crate) pixels_per_point: f32,
}

impl FrameOutput {
    /// The plain text of what the frame copied.
    pub fn copied_text(&self) -> Option<String> {
        self.copied.as_ref().and_then(Clip::plain_text)
    }

    pub fn main(&self) -> &WindowOutput {
        self.window(WindowId::MAIN)
            .expect("a frame always holds the main window")
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowOutput> {
        self.windows.iter().find(|window| window.id == id)
    }

    /// Whether what the window shows changed in this frame: what it draws, or what its
    /// accessibility tree says, which is all a frame changes of an app's screen that a window
    /// without a GPU holds no picture of.
    pub fn shows_anew(&self) -> bool {
        self.accessibility.iter().any(|said| !said.nodes.is_empty())
            || self.windows.iter().any(|window| window.damaged().is_some())
    }

    pub fn pixels_per_point(&self) -> f32 {
        self.pixels_per_point
    }

    /// The accessibility tree as `drive` reads it, empty unless the frame was automated.
    pub fn tree(&self) -> Rc<Rendered> {
        self.dump
            .as_ref()
            .map(AccessibilityDump::rendered)
            .unwrap_or_default()
    }

    pub fn test_ids(&self) -> Rc<TestIds> {
        Rc::clone(self.tree().test_ids())
    }

    pub fn test_id_rect(&self, test_id: &str) -> Option<Rect> {
        self.test_ids().rect(test_id)
    }

    pub fn accessibility_tree(&self, title: &str, viewport: beui_types::Vec2) -> TreeUpdate {
        accessibility::tree_update(
            title,
            viewport,
            self.pixels_per_point,
            self.accessibility.clone(),
        )
    }

    pub fn escaped_accessibility_tree(
        &self,
        layer: u64,
        viewport: beui_types::Vec2,
        origin: beui_types::Pos2,
        to_host: beui_types::HostTransform,
    ) -> Option<TreeUpdate> {
        accessibility::escaped_tree_update(
            layer,
            viewport,
            (to_host.origin - origin, to_host.scale),
            &self.accessibility,
        )
    }

    pub fn window_accessibility_tree(
        &self,
        window: WindowId,
        title: &str,
        viewport: beui_types::Vec2,
    ) -> TreeUpdate {
        let shown = self.windows.iter().find(|shown| shown.id == window);
        let scale = shown.map_or(self.pixels_per_point, |shown| shown.pixels_per_point);
        accessibility::window_tree_update(window, title, viewport, scale, &self.accessibility)
    }
}
