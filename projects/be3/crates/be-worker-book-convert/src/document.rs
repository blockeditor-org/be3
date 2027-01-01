//! A chapter's document as blocks: what of it is read, and as what.

use std::collections::{BTreeMap, BTreeSet};

use be_worker_book::{Chapter, Shown};

use crate::{
    epub::{Epub, has_scheme},
    markdown::{self, Block, Kind, Line, Link, Raise, Style},
    picture,
    styles::Styles,
    xml::{Node, is_block, one_line},
};

/// The height in pixels below which a picture is a part of its line, and is its alternative text.
const LINE: u32 = 24;
/// The elements in which nothing is for reading.
const UNREAD: [&str; 8] = [
    "annotation",
    "annotation-xml",
    "head",
    "iframe",
    "rp",
    "script",
    "style",
    "template",
];
/// How many quotes, lists and tables deep blocks lie. What is deeper lies in the last of them.
const DEEPEST: usize = 12;
/// How many columns a cell takes at most, whatever it says.
const SPAN: usize = 100;
/// The most cells a table is written with, past which its cells are paragraphs: a row of many cells
/// gives every other row as many.
const CELLS: usize = 200_000;

pub(crate) fn chapter(epub: &mut Epub, index: u32) -> Result<Chapter, String> {
    let missing = || "The book has no such chapter.".to_owned();
    let path = epub.chapter_path(index).ok_or_else(missing)?.to_owned();
    let document = epub.document(&path).ok_or_else(missing)?;
    let mut styles = Styles::default();
    for node in document.elements() {
        let href = node.attribute("href");
        if node.name == "style" {
            styles.add(&node.all_text());
        } else if let Some(href) = href.filter(|_| node.says("rel", "stylesheet"))
            && let Some(sheet) = epub.text_at(&path, href)
        {
            styles.add(&sheet);
        }
    }
    let mut walk = Walk {
        epub,
        path,
        styles,
        line: Line::default(),
        space: None,
        ids: Vec::new(),
        heading: 0,
        depth: 0,
        blocks: Vec::new(),
        links: Vec::new(),
    };
    let body = document.find("body").unwrap_or(&document);
    walk.node(body, Style::default());
    walk.end_line();
    if let Some(last) = walk.blocks.last_mut() {
        last.ids.extend(walk.ids);
    }
    Ok(markdown::write(&walk.blocks, &walk.links))
}

struct Walk<'a> {
    epub: &'a mut Epub,
    /// The document's.
    path: String,
    styles: Styles,
    /// The line being read.
    line: Line,
    /// The style of a space read and not yet in the line, as nothing has come after it.
    space: Option<Style>,
    /// The ids read for which nothing has come yet.
    ids: Vec<String>,
    /// The level of the heading the line is in, or 0.
    heading: usize,
    /// How many quotes, lists and tables it is in.
    depth: usize,
    /// The blocks of the innermost of those.
    blocks: Vec<Block>,
    links: Vec<Link>,
}

impl Walk<'_> {
    fn node(&mut self, node: &Node, style: Style) {
        if node.name.is_empty() {
            return self.say(&node.text, style);
        }
        let Some((mut style, preformatted)) = self.styled(node, style) else {
            return;
        };
        let name = node.name.as_str();
        let level = match name.as_bytes() {
            [b'h', level @ b'1'..=b'6'] => usize::from(level - b'0'),
            _ => self.heading,
        };
        // A heading is bold as it is.
        style.bold &= level == 0;

        if name == "pre" || preformatted && is_block(name) {
            return self.preformatted(node);
        }
        match name {
            "a" => {
                let named = node.attribute("name").map(str::to_owned);
                self.ids
                    .extend(named.filter(|it| node.attribute("id") != Some(it)));
                style.link = self.link(node).or(style.link);
                self.children(node, style);
            }
            "code" | "kbd" | "samp" | "tt" => {
                style.code = true;
                self.children(node, style);
            }
            "sup" | "sub" => {
                style.raise = if name == "sup" {
                    Raise::Up
                } else {
                    Raise::Down
                };
                self.children(node, style);
            }
            "q" => self.between("“", node, "”", style),
            "rt" => self.between("(", node, ")", style),
            "br" => self.break_line(),
            "hr" => {
                self.end_line();
                self.push(Kind::Rule);
            }
            "img" => self.picture(node.attribute("src"), node.attribute("alt"), style),
            "svg" => self.drawing(node, style),
            "math" => match (node.attribute("alttext"), node.attribute("altimg")) {
                (None, None) => self.children(node, style),
                (text, None) | (text @ Some(_), _) => self.say(text.unwrap_or_default(), style),
                (None, source) => self.picture(source, None, style),
            },
            "audio" | "video" => self.say(alternative(node).unwrap_or_default(), style),
            "blockquote" if self.depth < DEEPEST => {
                let blocks = self.within(node, style);
                if !blocks.is_empty() {
                    self.put(Kind::Quote(blocks));
                }
            }
            "ol" | "ul" if self.depth < DEEPEST => self.list(node, style),
            "table" if self.depth < DEEPEST => self.table(node, style),
            _ if is_block(name) => {
                self.end_line();
                let around = std::mem::replace(&mut self.heading, level);
                self.children(node, style);
                self.end_line();
                self.heading = around;
            }
            _ => self.children(node, style),
        }
    }

    /// How what is in `node` looks, within `style`, and whether it is preformatted; none when it is
    /// not read. What follows is at its id.
    fn styled(&mut self, node: &Node, style: Style) -> Option<(Style, bool)> {
        let looks = self.styles.of(node);
        let hidden = looks.hidden == Some(true) || looks.unseen == Some(true);
        if hidden || node.has("hidden") || UNREAD.contains(&&*node.name) {
            return None;
        }
        self.ids.extend(node.attribute("id").map(str::to_owned));
        let named = |names: &[&str]| names.contains(&&*node.name);
        let bold = style.bold || named(&["b", "strong"]);
        let italic = style.italic || named(&["cite", "dfn", "em", "i", "var"]);
        let style = Style {
            bold: looks.bold.unwrap_or(bold),
            italic: looks.italic.unwrap_or(italic),
            ..style
        };
        Some((style, looks.preformatted == Some(true)))
    }

    fn children(&mut self, node: &Node, style: Style) {
        for child in &node.children {
            self.node(child, style);
        }
    }

    fn between(&mut self, before: &str, node: &Node, after: &str, style: Style) {
        self.say(before, style);
        self.children(node, style);
        self.say(after, style);
    }

    /// Reads `text`, whose spaces and line ends are one space each time.
    fn say(&mut self, text: &str, style: Style) {
        for letter in text.chars() {
            let empty = matches!(self.line.letters.last(), None | Some(('\n', _)));
            match letter {
                // Hints for hyphenation, and a mark of the byte order.
                '\u{ad}' | '\u{feff}' => {}
                ' ' | '\u{2028}' | '\u{2029}' => self.space = Some(style),
                _ if letter.is_control() => self.space = Some(style),
                _ if letter.is_whitespace() && empty => {}
                _ => {
                    if let Some(style) = self.space.take().filter(|_| !empty) {
                        self.line.letters.push((' ', style));
                    }
                    let at = self.line.letters.len();
                    let ids = self.ids.drain(..).map(|id| (at, id));
                    self.line.ids.extend(ids);
                    self.line.letters.push((letter, style));
                }
            }
        }
    }

    /// Breaks the line, or ends it where it was broken just before.
    fn break_line(&mut self) {
        self.trim();
        match self.line.letters.last() {
            None => {}
            Some(('\n', _)) => self.end_line(),
            Some(_) => self.line.letters.push(('\n', Style::default())),
        }
    }

    /// Takes off the spaces the line ends with.
    fn trim(&mut self) {
        self.space = None;
        let letters = &mut self.line.letters;
        while letters
            .pop_if(|(it, _)| *it != '\n' && it.is_whitespace())
            .is_some()
        {}
    }

    fn end_line(&mut self) {
        self.trim();
        self.line.letters.pop_if(|(it, _)| *it == '\n');
        let line = std::mem::take(&mut self.line);
        if !line.letters.is_empty() {
            let kind = match self.heading {
                0 => Kind::Paragraph(line),
                level => Kind::Heading(level, line),
            };
            self.put(kind);
        }
    }

    /// Puts a block whose ids lie within it after the others.
    fn put(&mut self, kind: Kind) {
        let ids = Vec::new();
        self.blocks.push(Block { ids, kind });
    }

    /// Puts a block that is no line after what was read.
    fn push(&mut self, kind: Kind) {
        self.end_line();
        let ids = std::mem::take(&mut self.ids);
        self.blocks.push(Block { ids, kind });
    }

    /// The blocks of `node`, an item or a cell.
    fn part(&mut self, node: &Node, style: Style) -> Vec<Block> {
        match self.styled(node, style) {
            Some((style, _)) => self.within(node, style),
            None => Vec::new(),
        }
    }

    /// The blocks within `node`, whose style is `style`.
    fn within(&mut self, node: &Node, style: Style) -> Vec<Block> {
        self.end_line();
        let around = std::mem::take(&mut self.blocks);
        let heading = std::mem::take(&mut self.heading);
        self.depth += 1;
        self.children(node, style);
        self.end_line();
        self.depth -= 1;
        self.heading = heading;
        std::mem::replace(&mut self.blocks, around)
    }

    fn preformatted(&mut self, node: &Node) {
        self.end_line();
        let mut text = String::new();
        let mut pictures = Vec::new();
        self.gather(node, &mut text, &mut pictures);
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text: String = text
            .chars()
            .filter(|it| matches!(it, '\n' | '\t') || !it.is_control())
            .collect();
        let text = text.strip_prefix('\n').unwrap_or(&text).trim_end();
        if !text.is_empty() {
            self.push(Kind::Code(format!("{text}\n")));
        }
        for picture in pictures {
            self.node(picture, Style::default());
        }
    }

    /// Takes what is in a preformatted `node` apart into its text and its pictures.
    fn gather<'a>(&mut self, node: &'a Node, text: &mut String, pictures: &mut Vec<&'a Node>) {
        *text += &node.text;
        for child in &node.children {
            if child.name == "img" {
                pictures.push(child);
                continue;
            }
            if self.styled(child, Style::default()).is_none() {
                continue;
            }
            let apart = child.name == "br" || is_block(&child.name) && !at_line_start(text);
            if apart {
                text.push('\n');
            }
            self.gather(child, text, pictures);
            if is_block(&child.name) && !at_line_start(text) {
                text.push('\n');
            }
        }
    }

    fn link(&mut self, node: &Node) -> Option<usize> {
        let href = node.attribute("href")?;
        let url = if has_scheme(href) {
            let scheme = href.split(':').next()?.to_ascii_lowercase();
            let opened = matches!(scheme.as_str(), "http" | "https" | "mailto");
            opened.then(|| href.to_owned())?
        } else {
            let (chapter, id) = self.epub.chapter_at(&self.path, href)?;
            format!("#{chapter}/{}", id.unwrap_or_default())
        };
        self.links.push(Link {
            url,
            note: node.says("epub:type", "noteref") || node.says("role", "doc-noteref"),
        });
        Some(self.links.len() - 1)
    }

    fn picture(&mut self, source: Option<&str>, alternative: Option<&str>, style: Style) {
        let alternative = alternative.and_then(one_line).unwrap_or_default();
        let shown = source.and_then(|source| {
            let path = self.epub.path_at(&self.path, source)?;
            let size = picture::size(self.epub, &path)?;
            (size.1 >= LINE).then_some(Shown { path, size })
        });
        match shown {
            Some(picture) => self.push(Kind::Picture {
                alternative,
                picture,
            }),
            None => self.say(&alternative, style),
        }
    }

    /// An SVG: the picture it is only the frame of, or else its alternative text.
    fn drawing(&mut self, node: &Node, style: Style) {
        let drawn = |it: &&Node| !matches!(it.name.as_str(), "a" | "defs" | "desc" | "g" | "title");
        let mut drawn = node.elements().filter(drawn);
        let said = alternative(node).map(str::to_owned);
        let said = said.or_else(|| node.find("title").or_else(|| node.find("desc"))?.line());
        match (drawn.next(), drawn.next()) {
            (Some(image), None) if image.name == "image" => {
                let source = image
                    .attribute("xlink:href")
                    .or_else(|| image.attribute("href"));
                self.picture(source, said.as_deref(), style);
            }
            _ => self.say(&said.unwrap_or_default(), style),
        }
    }

    fn list(&mut self, node: &Node, style: Style) {
        self.end_line();
        let around = std::mem::take(&mut self.blocks);
        let mut items = Vec::new();
        for child in &node.children {
            if child.name == "li" {
                self.end_item(&mut items);
                items.push(self.part(child, style));
            } else {
                // What is in no item of its own, as a list within another may be, is the last one's.
                self.depth += 1;
                self.node(child, style);
                self.depth -= 1;
            }
        }
        self.end_item(&mut items);
        self.blocks = around;
        items.retain(|item| !item.is_empty());
        if !items.is_empty() {
            let first = node.attribute("start").and_then(|it| it.parse().ok());
            let start = (node.name == "ol").then(|| first.unwrap_or(1));
            self.put(Kind::List { start, items });
        }
    }

    /// Gives the last of `items` what was read since.
    fn end_item(&mut self, items: &mut Vec<Vec<Block>>) {
        self.end_line();
        let blocks = std::mem::take(&mut self.blocks);
        match items.last_mut() {
            Some(item) => item.extend(blocks),
            None => items.push(blocks),
        }
    }

    /// Reads the rows in `node`, a table or a part of one. What is in none, as a caption, comes before
    /// the table.
    fn rows(&mut self, node: &Node, style: Style, table: &mut Table) {
        for child in &node.children {
            match child.name.as_str() {
                "tbody" | "tfoot" | "thead" => {
                    if let Some((style, _)) = self.styled(child, style) {
                        self.rows(child, style, table);
                    }
                }
                "tr" => {
                    if let Some((style, _)) = self.styled(child, style) {
                        self.row(child, style, table);
                    }
                }
                _ => self.node(child, style),
            }
        }
    }

    fn row(&mut self, node: &Node, style: Style, table: &mut Table) {
        let taken = &mut table.taken;
        let mut cells = Vec::new();
        let mut column = 0;
        for cell in &node.children {
            if !matches!(cell.name.as_str(), "td" | "th") {
                self.node(cell, style);
                continue;
            }
            while taken.get(column).is_some_and(|rows| *rows > 0) {
                column += 1;
            }
            let span = |name: &str| {
                let said = cell.attribute(name).and_then(|it| it.parse().ok());
                said.unwrap_or(1_usize).max(1)
            };
            let end = column + span("colspan").min(SPAN);
            taken.resize(taken.len().max(end), 0);
            taken[column..end].fill(span("rowspan"));
            cells.push((column, self.part(cell, style)));
            column = end;
        }
        taken
            .iter_mut()
            .for_each(|rows| *rows = rows.saturating_sub(1));
        table.rows.push(cells);
    }

    fn table(&mut self, node: &Node, style: Style) {
        self.end_line();
        let mut table = Table::default();
        self.rows(node, style, &mut table);
        self.end_line();
        let table = table.rows;

        // Rows and columns with nothing to read only keep others apart.
        let said = table.iter().map(|row| {
            let cells = row.iter().map(|(column, blocks)| (*column, cell(blocks)));
            cells.filter(|(_, line)| !line.letters.is_empty()).collect()
        });
        let mut said: Vec<Vec<(usize, Line)>> = said.collect();
        said.retain(|row| !row.is_empty());
        let columns: BTreeSet<usize> = said.iter().flatten().map(|(column, _)| *column).collect();
        if said.len() < 2 || columns.len() < 2 || said.len() * columns.len() > CELLS {
            let cells = table.into_iter().flatten();
            return self.blocks.extend(cells.flat_map(|(_, blocks)| blocks));
        }
        let rows = said.into_iter().map(|row| {
            let mut row: BTreeMap<usize, Line> = row.into_iter().collect();
            let cells = columns.iter();
            cells.map(|it| row.remove(it).unwrap_or_default()).collect()
        });
        let rows = rows.collect();
        self.put(Kind::Table(rows));
    }
}

/// A table's cells as they are read.
#[derive(Default)]
struct Table {
    /// Each row's, with their columns.
    rows: Vec<Vec<(usize, Vec<Block>)>>,
    /// How many rows more each column is taken by a cell above.
    taken: Vec<usize>,
}

/// `blocks` as a table's cell has them: each on a line, and a picture as its alternative text.
fn cell(blocks: &[Block]) -> Line {
    let mut line = Line::default();
    for block in blocks {
        add_to_cell(&mut line, block);
    }
    line
}

fn add_to_cell(line: &mut Line, block: &Block) {
    let at = line.letters.len();
    line.ids.extend(block.ids.iter().map(|id| (at, id.clone())));
    let plain = |text: &str| Line {
        letters: text.chars().map(|it| (it, Style::default())).collect(),
        ids: Vec::new(),
    };
    match &block.kind {
        Kind::Paragraph(added) | Kind::Heading(_, added) => add_line(line, added),
        Kind::Quote(blocks) => blocks.iter().for_each(|it| add_to_cell(line, it)),
        Kind::List { items, .. } => items.iter().flatten().for_each(|it| add_to_cell(line, it)),
        Kind::Code(text) => text
            .lines()
            .for_each(|it| add_line(line, &plain(it.trim()))),
        Kind::Rule => {}
        Kind::Picture { alternative, .. } => add_line(line, &plain(alternative)),
        Kind::Table(rows) => rows.iter().flatten().for_each(|it| add_line(line, it)),
    }
}

fn add_line(line: &mut Line, added: &Line) {
    if added.letters.is_empty() {
        return;
    }
    if !line.letters.is_empty() {
        line.letters.push(('\n', Style::default()));
    }
    let at = line.letters.len();
    line.letters.extend(&added.letters);
    let ids = added.ids.iter().map(|(index, id)| (at + index, id.clone()));
    line.ids.extend(ids);
}

/// What an element says it is for those who can't see or hear it.
fn alternative(node: &Node) -> Option<&str> {
    let mut names = ["aria-label", "alt", "title"].into_iter();
    names.find_map(|name| node.attribute(name))
}

fn at_line_start(text: &str) -> bool {
    text.is_empty() || text.ends_with('\n')
}
