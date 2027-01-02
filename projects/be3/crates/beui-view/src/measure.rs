use crate::contract::{Active, Backend};
use crate::painter::TextBlock;
use crate::reactive::{NodeId, ReadSignal, Set, Signal, create_effect};
use crate::types::{Pos2, Rect, TextLayout, TextRun, Vec2};
use beui_tree::reactive::Get;

pub use beui_types::text::LineBox;

/// A `Text`'s last layout. What it answers is in window coordinates, where the text is when it is
/// asked. Offsets are UTF-8 bytes of the text's content on every core:
/// a string or `Span` holds its bytes, a `glyphs` entry counts as the bytes it
/// covers, an `Icon`, `Gap` or `Break` holds none, an inline `TextItem` stands for
/// its `text` (U+FFFC when it has none) and one given `at` holds none
/// (`text_geometry_counts_utf8_bytes_and_only_the_bytes_inline_children_stand_for`).
#[derive(Clone, PartialEq, Debug)]
pub struct TextGeometry(crate::core::measure::TextGeometry);

impl TextGeometry {
    /// How large the text is, in its own units.
    pub fn size(&self) -> Vec2 {
        self.0.size()
    }

    pub fn bounds(&self) -> Rect {
        self.0.now().map_or(Rect::ZERO, |now| now.bounds())
    }

    /// The scale of the space the text sits in: multiply a length of the text's own
    /// (a padding) by it before comparing with window positions.
    pub fn scale(&self) -> f32 {
        self.0.now().map_or(1.0, |now| now.scale())
    }

    pub fn caret_rect(&self, index: usize, width: f32) -> Option<Rect> {
        self.0.now()?.caret_rect(index, width)
    }

    pub fn index_at(&self, pos: Pos2) -> Option<usize> {
        self.0.now()?.index_at(pos)
    }

    pub fn inline_at(&self, pos: Pos2) -> Option<usize> {
        self.0.now()?.inline_at(pos)
    }

    pub fn lines(&self) -> Vec<LineBox> {
        self.0.now().map_or_else(Vec::new, |now| now.lines())
    }
}

/// Where `node` was laid out, in its own units, in the nearest thing around it that moves what it
/// holds: a scroll's content, a `Canvas`'s camera, a `Frame` given a `translate`, or else the
/// window. So scrolling, panning or gliding it changes nothing here; where it is on screen is
/// `window_rect`. `None` until it is first laid out and again once it
/// is unplaced. The first call answers where it is now, on every core; a change after
/// comes on the HTML core (or under `delay_measurement`) a frame after its cause, so
/// callers must handle a late answer. One signal per node, made on the first call and
/// dropped with the node, so calling it again is cheap. On HTML the first call reads the DOM,
/// which lays the page out at once: don't make it for each node of a loop that builds the tree.
pub fn measure(node: NodeId) -> ReadSignal<Option<Rect>> {
    Active::measure(node)
}

/// Where `node` is now in its window (the coordinates of `PointerPress::pos`), through every
/// scroll and scale around it, `None` while it is not laid out: for an event handler, when it
/// needs it. It tracks nothing.
pub fn window_rect(node: NodeId) -> Option<Rect> {
    Active::window_rect(node)
}

/// The part of `window_rect` that no scroll or clip around `node` cuts off, empty where they cut
/// off all of it. It tracks nothing.
pub fn visible_rect(node: NodeId) -> Option<Rect> {
    Active::visible_rect(node)
}

/// As `window_rect`, run again in the memo or effect reading it whenever the node moves, each
/// frame of a scroll too: for what stays beside a node on screen, a few at a time, never for each
/// row of a list. As `measure`, a move may be told a frame late.
pub fn follow_window_rect(node: NodeId) -> Option<Rect> {
    Active::follow_window_rect(node)
}

/// How much larger `node` is shown now than its own units: 1 where nothing zooms it. It tracks
/// nothing.
pub fn window_scale(node: NodeId) -> f32 {
    let own = measure(node).get_untracked();
    let own = own.map_or(0.0, |own| own.width());
    match window_rect(node) {
        Some(shown) if own > 0.0 => shown.width() / own,
        _ => 1.0,
    }
}

/// Keeps `size` at the size `node` was last laid out at.
pub fn report_size(node: NodeId, size: Signal<Vec2>) {
    let measured = measure(node);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            size.set(measured.size());
        }
    });
}

#[derive(Clone, Copy)]
pub struct TextGeometrySignal(ReadSignal<Option<crate::core::measure::TextGeometry>>);

impl Get<Option<TextGeometry>> for TextGeometrySignal {
    fn with<R>(&self, f: impl FnOnce(&Option<TextGeometry>) -> R) -> R {
        let geometry = self.0.get().map(TextGeometry);
        f(&geometry)
    }
}

/// As `measure`, for how a `Text` is laid out: it changes with each layout that changes the text,
/// not as the text moves. Stays `None` for any other node.
pub fn measure_text(node: NodeId) -> TextGeometrySignal {
    TextGeometrySignal(crate::core::measure::measure_text(node))
}

/// Lays out text that is not in the tree, answering at once on both cores (the
/// HTML core from the browser's font metrics); `None` before the document has
/// fonts. `scale` is the `pixels_per_point()` of the window it is for, read in the memo that
/// calls this, which tracks `use_font_changes()` too, so it measures again when either changes.
///
/// The first of `runs` is a `Text`'s own string, which may be empty, in the `Text`'s font, and the
/// others are its `Span`s: natively that `Text` has the lines measured here, and so has one of
/// what is left from the start of any of them, if it holds no tab.
pub fn lay_out_text(runs: &[TextRun], layout: TextLayout, scale: f32) -> Option<TextBlock> {
    crate::core::painter::lay_out_text(runs, layout, scale).map(TextBlock)
}
