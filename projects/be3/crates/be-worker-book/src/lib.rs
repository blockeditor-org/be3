//! What the book reader and its worker say to each other (projects/be3/guides/adding_an_app.md, Workers). The
//! one worker, the converter (projects/be3/crates/be-worker-book-convert), reads an EPUB: what the book is, then
//! a chapter at a time as Markdown, and a picture at a time as pixels. It keeps the last few books
//! it opened (`OPEN_BOOKS`), so a job carries a file's bytes only when its book is new to the
//! converter.
//!
//! # A chapter's text
//!
//! A place in a chapter is a byte of its *text*: what is read, in UTF-8, without the Markdown's own
//! signs. Of the nodes comrak parses a block into, in their order, it is
//!
//! - the literal of a `Text`, a `Code` and a `CodeBlock`;
//! - one byte for a `LineBreak` and for a `<br>`, and none for any other tag;
//! - one byte for an `Image`, whatever is in it, and for a `ThematicBreak`.

use be_sdk_worker::Worker;
use be_wasm_schema::Schema;

pub const CONVERTER: Worker<Job, Answer> = Worker::new("convert.wasm");

/// How many books the converter keeps open, the most recently used, for every client.
pub const OPEN_BOOKS: usize = 4;

/// A book the converter holds: a revision of a block's file, as one client sent it. A client holds
/// one at a time, so opening another revision lets the one it held before go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen)]
pub struct Book {
    /// The client that sent it, unique among the app's clients of the converter.
    pub client: u64,
    pub revision: u64,
}

/// What the app asks of `book`. `data` is the file's bytes, sent when the converter may not hold
/// the book yet; without it, a converter that does not answers `Unconverted::Unopened`, and the app
/// sends the job again with them.
#[derive(Debug, Schema)]
#[schema(unfrozen)]
pub struct Job {
    pub book: Book,
    pub data: Option<Vec<u8>>,
    pub task: Task,
}

#[derive(Debug, Schema)]
#[schema(unfrozen, closed)]
pub enum Task {
    /// What the book is, answered `Converted::Opened`.
    Open,
    /// The chapter at this index of `Opened::chapters`, answered `Converted::Chapter`.
    Chapter(u32),
    /// The picture at `path` of the file, no larger than `largest` pixels wide and high and never
    /// enlarged, answered `Converted::Picture`.
    Picture { path: String, largest: (u32, u32) },
}

pub type Answer = Result<Converted, Unconverted>;

#[derive(Debug, Schema)]
#[schema(unfrozen, closed)]
pub enum Converted {
    Opened(Opened),
    Chapter(Chapter),
    Picture(Picture),
}

/// Why a job was not done.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Unconverted {
    /// The job came without the file's bytes, and the converter does not hold its book (it started
    /// anew, or let the book go for others).
    Unopened,
    /// Why it can't be, as a sentence to show.
    Failed(String),
}

/// What a book says of itself.
#[derive(Debug, Schema)]
#[schema(unfrozen)]
pub struct Opened {
    pub title: Option<String>,
    /// The path of the cover's picture, for `Task::Picture`.
    pub cover: Option<String>,
    /// The language it is in, as BCP 47 has it.
    pub language: Option<String>,
    /// Whether its pages go from right to left.
    pub right_to_left: bool,
    /// Its table of contents, in order; empty when it has none.
    pub contents: Vec<Entry>,
    /// The size of each chapter's document, in bytes, in reading order.
    pub chapters: Vec<u64>,
}

/// An entry of the table of contents.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Entry {
    pub label: String,
    /// How many entries it lies within.
    pub depth: u32,
    pub chapter: u32,
    /// The id within the chapter it leads to, one of `Chapter::ids`; none is the chapter's start.
    pub id: Option<String>,
}

/// One document of the book as Markdown: CommonMark with GFM's tables, and of HTML only `<sup>`,
/// `<sub>` and, in a table's cell or a heading, `<br>`.
///
/// A link within the book leads to `#chapter/id`: the chapter's index, and the id in it, if any. One
/// the book marks as a footnote's has the title `NOTE`. Any other link leads out of the book.
#[derive(Debug, Schema)]
#[schema(unfrozen)]
pub struct Chapter {
    pub markdown: String,
    /// Its blocks at the top level, each of which stands alone, in order.
    pub blocks: Vec<Block>,
    /// How many bytes of text it has.
    pub length: u32,
    /// Where in the text each id of the document lies, in order.
    pub ids: Vec<(String, u32)>,
    /// The pictures that are blocks of their own, in order; an image's URL in the Markdown is its
    /// picture's path.
    pub pictures: Vec<Shown>,
}

/// The title of a link that the book marks as a footnote's.
pub const NOTE: &str = "note";

/// Where a block begins, and the one before it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct Block {
    /// The byte of the Markdown.
    pub markdown: u32,
    /// The byte of the text.
    pub text: u32,
}

/// A picture a chapter shows.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Shown {
    pub path: String,
    /// Its own size, in pixels.
    pub size: (u32, u32),
}

/// A picture's RGBA pixels, `width` by `height`.
#[derive(Debug, Schema)]
#[schema(unfrozen)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
