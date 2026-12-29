//! What the PDF app and its workers say to each other (projects/be3/guides/adding_an_app.md, Workers). Its one
//! worker, the renderer (projects/be3/crates/be-worker-pdf-render), renders a page, or the part of one shown,
//! with PDFium, off the editor's own thread: the app calls it with a `Job` and is answered
//! the page's pixels as RGBA, which the app uploads. The renderer keeps the
//! last few documents it opened (`OPEN_DOCUMENTS`), so a job carries the PDF's bytes only when
//! its document is new to the renderer. The app depends on this crate alone, so it links no
//! PDFium.

use be_wasm_schema::Schema;
use std::time::Duration;

use be_lib_geometry::{Pos2, Vec2};
use be_sdk_worker::Worker;

pub const RENDERER: Worker<Job, Answer> = Worker::new("render.wasm");

/// The widest or tallest a rendered tile is, in pixels.
pub const DETAIL_MAX_DIM: f32 = 4096.0;
/// The fewest pixels a page is rendered at per PDF point.
pub const MIN_SCALE: f32 = 0.01;

/// What to render of a page.
#[derive(Clone, Copy, Debug, Schema)]
#[schema(unfrozen, closed)]
pub enum Target {
    /// The whole page, as large as fits in `max_width` by `max_height` pixels.
    FullPage { max_width: f32, max_height: f32 },
    /// The part of the page at `origin_pts` of `size_pts`, at `scale` pixels per PDF point.
    ShownView {
        scale: f32,
        origin_pts: Pos2,
        size_pts: Vec2,
        effects: Default::default(),
    },
}

/// How many documents the renderer keeps open, the most recently used, for every client.
pub const OPEN_DOCUMENTS: usize = 4;

/// A document the renderer holds: a revision of a block's PDF, as one client sent it. A client
/// holds one at a time, so opening another revision lets the one it held before go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen)]
pub struct Document {
    /// The client that sent it, unique among the app's clients of the renderer.
    pub client: u64,
    pub revision: u64,
}

/// What the app asks: render `target` of page `page` of `document`. `data` is the PDF's bytes,
/// sent when the renderer may not hold the document yet; without it, a renderer that does not
/// answers `Unrendered::Unopened`, and the app sends the job again with them.
#[derive(Schema)]
#[schema(unfrozen)]
pub struct Job {
    pub document: Document,
    #[schema(with = u64)]
    pub page: usize,
    pub target: Target,
    pub data: Option<Vec<u8>>,
}

/// Why a job was not rendered.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Unrendered {
    /// The job came without the PDF's bytes, and the renderer does not hold its document (it
    /// started anew, or let the document go for others).
    Unopened,
    /// The document or the page could not be rendered, and why.
    Failed(String),
}

/// A rendered tile of a page: `width` by `height` RGBA pixels covering `size_pts` from
/// `origin_pts`, and what the renderer learned of the document.
#[derive(Schema)]
#[schema(unfrozen)]
pub struct Rendered {
    #[schema(with = u64)]
    pub page_count: usize,
    #[schema(with = u64)]
    pub page_index: usize,
    pub page_size_pts: Vec2,
    pub scale: f32,
    pub origin_pts: Pos2,
    pub size_pts: Vec2,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the renderer measured while it rendered, for the app's performance report.
#[derive(Schema)]
#[schema(unfrozen, closed)]
pub enum Measure {
    Duration { name: String, took: Duration },
    Count { name: String, count: u64 },
}

/// The answer to one `Job`: the tile, or why it could not be rendered.
#[derive(Schema)]
#[schema(unfrozen)]
pub struct Answer {
    pub result: Result<Rendered, Unrendered>,
    pub measures: Vec<Measure>,
}
