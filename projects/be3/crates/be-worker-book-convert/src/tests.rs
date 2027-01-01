use std::io::{Cursor, Write as _};

use be_worker_book::{Block, Chapter, Converted, HeldFile, Opened, Shown};
use comrak::{
    Arena, Options,
    nodes::{AstNode, NodeValue},
    parse_document,
};
use image::{ExtendedColorType, ImageEncoder as _, codecs::png::PngEncoder};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::*;

/// A book being made: its package is `OPS/book.opf`, in which `items` are the manifest and `spine`
/// the spine, and its files are in `OPS`.
struct Made {
    metadata: String,
    items: String,
    spine: String,
    spine_attributes: String,
    files: Vec<(String, Vec<u8>)>,
}

impl Made {
    fn new() -> Self {
        Self {
            metadata: String::new(),
            items: String::new(),
            spine: String::new(),
            spine_attributes: String::new(),
            files: Vec::new(),
        }
    }

    fn file(mut self, path: &str, bytes: impl AsRef<[u8]>) -> Self {
        self.files
            .push((path.to_owned(), bytes.as_ref().to_owned()));
        self
    }

    /// The document `name` with `body`, as the spine's next.
    fn chapter(mut self, name: &str, body: &str) -> Self {
        self.items +=
            &format!("<item id='{name}' href='{name}' media-type='application/xhtml+xml'/>");
        self.spine += &format!("<itemref idref='{name}'/>");
        let document = format!(
            "<?xml version='1.0'?><html xmlns:epub='http://www.idpf.org/2007/ops'><head>\
             <title>Not read</title><link rel='stylesheet' href='book.css'/></head>\
             <body>{body}</body></html>"
        );
        self.file(&format!("OPS/{name}"), document)
    }

    fn item(mut self, name: &str, attributes: &str, bytes: impl AsRef<[u8]>) -> Self {
        self.items += &format!("<item id='{name}' href='{name}' {attributes}/>");
        self.file(&format!("OPS/{name}"), bytes)
    }

    fn zip(&self) -> Vec<u8> {
        let package = format!(
            "<package xmlns:opf='http://www.idpf.org/2007/opf'><metadata>{}</metadata>\
             <manifest>{}</manifest><spine {}>{}</spine></package>",
            self.metadata, self.items, self.spine_attributes, self.spine
        );
        let container =
            "<container><rootfiles><rootfile full-path='OPS/book.opf'/></rootfiles></container>";
        zipped(
            [
                ("mimetype", "application/epub+zip".as_bytes()),
                ("META-INF/container.xml", container.as_bytes()),
                ("OPS/book.opf", package.as_bytes()),
            ]
            .into_iter()
            .chain(
                self.files
                    .iter()
                    .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
            ),
        )
    }
}

fn zipped<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, bytes) in files {
        zip.start_file(path, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const BOOK: HeldFile = HeldFile {
    client: 1,
    revision: 1,
};

fn run(data: Vec<u8>, task: Task) -> Answer {
    Converter::default().run(Job {
        book: BOOK,
        data: Some(data),
        task,
    })
}

fn opened(made: &Made) -> Opened {
    match run(made.zip(), Task::Open) {
        Ok(Converted::Opened(opened)) => opened,
        other => panic!("{other:?}"),
    }
}

/// The chapter at `index`, whose text was counted as comrak reads it.
fn chapter(made: &Made, index: u32) -> Chapter {
    match run(made.zip(), Task::Chapter(index)) {
        Ok(Converted::Chapter(chapter)) => {
            check(&chapter);
            chapter
        }
        other => panic!("{other:?}"),
    }
}

/// The Markdown of a document with `body`.
fn markdown(body: &str) -> String {
    chapter(&Made::new().chapter("a.xhtml", body), 0).markdown
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options
}

/// The Markdown of the chapter's blocks, and the text it counted for each.
fn parts(chapter: &Chapter) -> Vec<(&str, usize)> {
    let end = Block {
        markdown: chapter.markdown.len() as u32,
        text: chapter.length,
    };
    let ends = chapter.blocks.iter().skip(1).chain([&end]);
    let parts = chapter.blocks.iter().zip(ends);
    parts
        .map(|(block, next)| {
            let markdown = &chapter.markdown[block.markdown as usize..next.markdown as usize];
            (markdown, (next.text - block.text) as usize)
        })
        .collect()
}

/// Checks that comrak reads each block alone as one, with as much text as was counted, and the
/// whole as all of them.
fn check(chapter: &Chapter) {
    let mut whole = String::new();
    let parts = parts(chapter);
    for (markdown, length) in &parts {
        let arena = Arena::new();
        let root = parse_document(&arena, markdown, &options());
        assert_eq!(root.children().count(), 1, "{markdown:?}");
        let text = text(root);
        assert_eq!(text.len(), *length, "{markdown:?} reads as {text:?}");
        assert!(*length > 0, "{markdown:?}");
        whole += &text;
    }
    let arena = Arena::new();
    let root = parse_document(&arena, &chapter.markdown, &options());
    assert_eq!(root.children().count(), parts.len(), "{}", chapter.markdown);
    assert_eq!(text(root), whole);
}

/// The text of `node`, as be-worker-book says what it is, with `\x01` for what has none.
fn text<'a>(node: &'a AstNode<'a>) -> String {
    match &node.data().value {
        NodeValue::Text(text) => text.to_string(),
        NodeValue::Code(code) => code.literal.clone(),
        NodeValue::CodeBlock(code) => code.literal.clone(),
        NodeValue::LineBreak => "\n".to_owned(),
        NodeValue::HtmlInline(tag) => match tag.as_str() {
            "<br>" => "\n".to_owned(),
            "<sup>" | "</sup>" | "<sub>" | "</sub>" => String::new(),
            tag => panic!("{tag} is not for the reader"),
        },
        NodeValue::Image(_) | NodeValue::ThematicBreak => "\x01".to_owned(),
        NodeValue::SoftBreak | NodeValue::HtmlBlock(_) => panic!("{:?}", node.data().value),
        _ => node.children().map(text).collect(),
    }
}

/// A picture of one colour.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let pixels = [10, 20, 30].repeat((width * height) as usize);
    PngEncoder::new(&mut bytes)
        .write_image(&pixels, width, height, ExtendedColorType::Rgb8)
        .unwrap();
    bytes
}

mod a_book_is_sent_once_until_others_take_its_place;
mod a_book_says_what_it_is_and_either_way_what_its_cover_is;
mod a_broken_document_is_read_as_far_as_it_can_be;
mod a_picture_is_a_block_of_its_own_and_a_small_one_its_description;
mod a_picture_is_no_larger_than_it_is_shown;
mod a_protected_book_and_what_is_none_are_refused;
mod a_size_that_lies_is_not_believed;
mod a_table_is_one_when_it_has_rows_and_columns;
mod links_lead_to_a_place_in_the_book_or_out_of_it;
mod of_the_styles_only_italic_bold_hidden_and_preformatted_count;
mod raised_text_formulas_readings_and_what_has_only_a_description_are_text;
mod random_documents_read_as_they_were_written;
mod the_contents_are_read_in_both_their_forms;
mod what_markdown_has_signs_for_is_written_with_them;
mod what_the_text_has_of_markdowns_signs_is_no_sign;
