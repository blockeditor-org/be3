//! A chapter's blocks written as Markdown, and its text counted along the way
//! (projects/be3/crates/be-worker-book, "A chapter's text").

use be_worker_book::{Block as Place, Chapter, NOTE, Shown};
use finl_unicode::categories::CharacterCategories;

/// A block of a chapter.
#[derive(Debug)]
pub(crate) struct Block {
    /// The ids that lie where it begins.
    pub(crate) ids: Vec<String>,
    pub(crate) kind: Kind,
}

#[derive(Debug)]
pub(crate) enum Kind {
    Paragraph(Line),
    Heading(usize, Line),
    Quote(Vec<Block>),
    List {
        /// The first one's number, of a numbered list.
        start: Option<u32>,
        /// None of them empty.
        items: Vec<Vec<Block>>,
    },
    Code(String),
    Rule,
    Picture {
        alternative: String,
        picture: Shown,
    },
    /// Its rows, all of as many cells. The first is what Markdown makes the head.
    Table(Vec<Vec<Line>>),
}

/// The text of a paragraph, a heading or a cell.
#[derive(Debug, Default)]
pub(crate) struct Line {
    /// A `\n` is a line break.
    pub(crate) letters: Vec<(char, Style)>,
    /// Ids, each with the index of the letter it lies before, in order.
    pub(crate) ids: Vec<(usize, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Style {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    pub(crate) raise: Raise,
    /// The index of the link it is part of.
    pub(crate) link: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Raise {
    #[default]
    None,
    Up,
    Down,
}

impl Raise {
    fn tag(self) -> Option<&'static str> {
        match self {
            Raise::None => None,
            Raise::Up => Some("sup"),
            Raise::Down => Some("sub"),
        }
    }
}

impl Style {
    /// Whether the letters of both stand together within the same signs, but for emphasis.
    fn beside(self, other: Style) -> bool {
        (self.code, self.raise, self.link) == (other.code, other.raise, other.link)
    }

    /// How many `*` stand on either side of it.
    fn stars(self) -> usize {
        usize::from(self.italic) + 2 * usize::from(self.bold)
    }

    fn plain(&mut self) {
        (self.bold, self.italic) = (false, false);
    }
}

#[derive(Debug)]
pub(crate) struct Link {
    pub(crate) url: String,
    pub(crate) note: bool,
}

pub(crate) fn write(blocks: &[Block], links: &[Link]) -> Chapter {
    let mut writer = Writer {
        links,
        out: String::new(),
        prefix: String::new(),
        text: 0,
        ids: Vec::new(),
        pictures: Vec::new(),
    };
    let mut places: Vec<Place> = Vec::new();
    writer.blocks(blocks, true, &mut |writer| {
        places.push(Place {
            markdown: writer.out.len() as u32,
            text: writer.text as u32,
        });
    });
    // What lies past the end is at the last block, so that there is something to read at it.
    let last = places.last().map_or(0, |place| place.text);
    let length = writer.text as u32;
    let ids = writer.ids.into_iter().map(|(id, at)| match at as u32 {
        at if at < length => (id, at),
        _ => (id, last),
    });
    Chapter {
        ids: ids.collect(),
        markdown: writer.out,
        blocks: places,
        length,
        pictures: writer.pictures,
    }
}

struct Writer<'a> {
    links: &'a [Link],
    out: String,
    /// What every line of the block being written begins with, past its first.
    prefix: String,
    /// The bytes of text so far.
    text: usize,
    ids: Vec<(String, usize)>,
    pictures: Vec<Shown>,
}

/// Where a line is written, which says how it breaks.
#[derive(Clone, Copy, PartialEq)]
enum Within {
    Paragraph,
    Heading,
    Cell,
}

impl Writer<'_> {
    fn new_line(&mut self) {
        self.out.push('\n');
        self.out += &self.prefix;
    }

    /// Begins what comes next, past a blank line if it is `apart`.
    fn next(&mut self, apart: bool) {
        if apart {
            self.out.push('\n');
            self.out += self.prefix.trim_end();
        }
        self.new_line();
    }

    /// Writes `blocks`, a blank line between any two when they are `apart`, calling `begins` as each
    /// begins.
    fn blocks(&mut self, blocks: &[Block], apart: bool, begins: &mut dyn FnMut(&Self)) {
        // Lists one after the other would be one, if their signs were the same.
        let mut other = false;
        for (index, block) in blocks.iter().enumerate() {
            if let Some(before) = index.checked_sub(1) {
                self.next(apart);
                other = !other
                    && match (&blocks[before].kind, &block.kind) {
                        (Kind::List { start: before, .. }, Kind::List { start, .. }) => {
                            before.is_some() == start.is_some()
                        }
                        _ => false,
                    };
            }
            begins(self);
            self.block(block, other);
        }
    }

    fn block(&mut self, block: &Block, other: bool) {
        let at = self.text;
        self.ids.extend(block.ids.iter().map(|id| (id.clone(), at)));
        match &block.kind {
            Kind::Paragraph(line) => self.line(line, Within::Paragraph),
            Kind::Heading(level, line) => {
                self.out.extend(std::iter::repeat_n('#', *level));
                self.out.push(' ');
                self.line(line, Within::Heading);
            }
            Kind::Quote(blocks) => self.within("> ", "> ", blocks, true),
            Kind::List { start, items } => {
                let close = items.iter().all(|item| is_close(item));
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.next(!close);
                    }
                    let sign = match start {
                        // A number has at most nine digits.
                        Some(start) => {
                            let number = (*start as usize).saturating_add(index).min(999_999_999);
                            format!("{number}{} ", if other { ')' } else { '.' })
                        }
                        None => format!("{} ", if other { '+' } else { '-' }),
                    };
                    self.within(&sign, &" ".repeat(sign.len()), item, !close);
                }
            }
            Kind::Code(text) => {
                let fence = "`".repeat(longest_run(text.chars()).max(2) + 1);
                self.out += &fence;
                for line in text.lines() {
                    self.new_line();
                    self.out += line;
                }
                self.new_line();
                self.out += &fence;
                self.text += text.len();
            }
            Kind::Rule => {
                self.out += "***";
                self.text += 1;
            }
            Kind::Picture {
                alternative,
                picture,
            } => {
                self.out += "![";
                for letter in alternative.chars() {
                    self.letter(letter);
                }
                self.out += "](";
                self.url(&picture.path);
                self.out.push(')');
                self.pictures.push(picture.clone());
                self.text += 1;
            }
            Kind::Table(rows) => {
                for (index, row) in rows.iter().enumerate() {
                    if index > 0 {
                        self.new_line();
                    }
                    if index == 1 {
                        self.out.push('|');
                        self.out.extend(std::iter::repeat_n(" --- |", row.len()));
                        self.new_line();
                    }
                    self.out.push('|');
                    for cell in row {
                        self.out.push(' ');
                        self.line(cell, Within::Cell);
                        self.out += " |";
                    }
                }
            }
        }
    }

    /// Writes `blocks` after `first`, each line past the first after `rest`.
    fn within(&mut self, first: &str, rest: &str, blocks: &[Block], apart: bool) {
        self.out += first;
        let around = self.prefix.len();
        self.prefix += rest;
        self.blocks(blocks, apart, &mut |_| {});
        self.prefix.truncate(around);
    }

    fn line(&mut self, line: &Line, within: Within) {
        let mut ids = line.ids.iter().peekable();
        for (index, (letter, _)) in line.letters.iter().enumerate() {
            while let Some((_, id)) = ids.next_if(|(at, _)| *at <= index) {
                self.ids.push((id.clone(), self.text));
            }
            self.text += letter.len_utf8();
        }
        self.ids.extend(ids.map(|(_, id)| (id.clone(), self.text)));

        let letters = sayable(line.letters.clone(), within);
        // Where a line begins, a letter may be a sign that it is none elsewhere.
        let mut start = Start::Line;
        let mut link = None;
        for run in letters.chunk_by(|(_, one), (_, other)| one.beside(*other)) {
            let style = run[0].1;
            if link != style.link {
                self.end_link(link);
                link = style.link;
                if link.is_some() {
                    self.out.push('[');
                    start = Start::Past;
                }
            }
            if let Some(tag) = style.raise.tag() {
                self.out += &format!("<{tag}>");
                start = Start::Past;
            }
            if style.code {
                self.code(run.iter().map(|(letter, _)| *letter));
                start = Start::Past;
            } else {
                for same in run.chunk_by(|(_, one), (_, other)| one == other) {
                    let stars = "*".repeat(same[0].1.stars());
                    if !stars.is_empty() {
                        self.out += &stars;
                        start = Start::Past;
                    }
                    for (letter, _) in same {
                        start = self.letter_at(*letter, start, within);
                    }
                    self.out += &stars;
                }
            }
            if let Some(tag) = style.raise.tag() {
                self.out += &format!("</{tag}>");
            }
        }
        self.end_link(link);
    }

    fn end_link(&mut self, link: Option<usize>) {
        let Some(link) = link.map(|link| &self.links[link]) else {
            return;
        };
        self.out += "](";
        self.url(&link.url);
        if link.note {
            self.out += &format!(" \"{NOTE}\"");
        }
        self.out.push(')');
    }

    fn url(&mut self, url: &str) {
        self.out.push('<');
        for letter in url.chars().filter(|letter| !letter.is_control()) {
            if matches!(letter, '<' | '>' | '\\' | '&' | '|') {
                self.out.push('\\');
            }
            self.out.push(letter);
        }
        self.out.push('>');
    }

    fn code(&mut self, letters: impl Iterator<Item = char> + Clone) {
        let text = || {
            letters.clone().map(|letter| match letter {
                '\n' => ' ',
                _ => letter,
            })
        };
        let fence = "`".repeat(longest_run(text()) + 1);
        // One space within either end is taken off when both have one.
        let ends = (text().next(), text().last());
        let padded = matches!(
            ends,
            (Some('`'), _) | (_, Some('`')) | (Some(' '), Some(' '))
        );
        let pad = if padded { " " } else { "" };
        self.out += &fence;
        self.out += pad;
        self.out.extend(text());
        self.out += pad;
        self.out += &fence;
    }

    /// Writes `letter`, which may be a break, and answers where on its line what follows is.
    fn letter_at(&mut self, letter: char, start: Start, within: Within) -> Start {
        if letter == '\n' {
            if within != Within::Paragraph {
                self.out += "<br>";
                return Start::Past;
            }
            self.out.push('\\');
            self.new_line();
            return Start::Line;
        }
        let sign = match start {
            Start::Line => matches!(letter, '-' | '+' | '=' | ':'),
            Start::Number => matches!(letter, '.' | ')'),
            Start::Past => false,
        };
        if sign {
            self.out.push('\\');
        }
        self.letter(letter);
        match start {
            Start::Line | Start::Number if letter.is_ascii_digit() => Start::Number,
            _ => Start::Past,
        }
    }

    fn letter(&mut self, letter: char) {
        if matches!(
            letter,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~' | '|' | '#' | '!'
        ) {
            self.out.push('\\');
        }
        self.out.push(letter);
    }
}

/// How far into its line a letter stands.
#[derive(Clone, Copy)]
enum Start {
    Line,
    /// Past nothing but digits.
    Number,
    Past,
}

/// Whether an item is a line, or one and a list that may begin right below it.
fn is_close(item: &[Block]) -> bool {
    match item {
        [line] => matches!(line.kind, Kind::Paragraph(_)),
        [line, list] => {
            matches!(line.kind, Kind::Paragraph(_))
                && matches!(list.kind, Kind::List { start, .. } if start.is_none_or(|it| it == 1))
        }
        _ => false,
    }
}

fn longest_run(letters: impl Iterator<Item = char>) -> usize {
    let (mut longest, mut run) = (0, 0);
    for letter in letters {
        run = if letter == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// `letters` with the styles that Markdown has a way to say where they stand.
fn sayable(mut letters: Vec<(char, Style)>, within: Within) -> Vec<(char, Style)> {
    for run in letters.chunk_by_mut(|(_, one), (_, other)| one.link == other.link) {
        if run.iter().all(|(letter, _)| letter.is_whitespace()) {
            run.iter_mut().for_each(|(_, style)| style.link = None);
        }
    }
    for run in letters.chunk_by_mut(|(_, one), (_, other)| one.beside(*other)) {
        if !run[0].1.code {
            continue;
        }
        // A cell ends at a `|` also within code, where no `\` takes that from it.
        let sayable = within != Within::Cell || run.iter().all(|(letter, _)| *letter != '|');
        let sayable = sayable && run.iter().any(|(letter, _)| !letter.is_whitespace());
        for (_, style) in run {
            style.code = sayable;
            if sayable {
                style.plain();
            }
        }
    }
    for run in letters.chunk_by_mut(|(_, one), (_, other)| one.beside(*other)) {
        emphasize(run);
    }
    letters
}

/// What CommonMark takes a letter for beside a `*`.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Space,
    Sign,
    Word,
}

/// Takes emphasis off the letters of `run` where its `*` would be read as such: beside a space, or
/// between a word and a sign. What else is beside a run is the end of the line or a sign.
fn emphasize(run: &mut [(char, Style)]) {
    let side = |letter: char| match letter {
        _ if letter.is_whitespace() => Side::Space,
        _ if letter.is_punctuation() || letter.is_symbol() => Side::Sign,
        _ => Side::Word,
    };
    // The first letter of the present emphasis, and how many `*` stand together before it.
    let (mut first, mut opened) = (0, 0);
    let mut at = 0;
    while at <= run.len() {
        let before = at.checked_sub(1).map(|before| run[before]);
        let after = run.get(at).copied();
        let sides = (
            before.map_or(Side::Sign, |(letter, _)| side(letter)),
            after.map_or(Side::Sign, |(letter, _)| side(letter)),
        );
        let close = before.map_or(0, |(_, style)| style.stars());
        let open = after.map_or(0, |(_, style)| style.stars());
        if close == open {
            at += 1;
            continue;
        }
        if close > 0 && matches!(sides, (Side::Space, _) | (Side::Sign, Side::Word)) {
            run[at - 1].1.plain();
            at -= 1;
        } else if open > 0 && matches!(sides, (_, Side::Space) | (Side::Word, Side::Sign)) {
            run[at].1.plain();
        } else if close > 0
            && (opened + close + open).is_multiple_of(3)
            && !(opened.is_multiple_of(3) && (close + open).is_multiple_of(3))
        {
            // By CommonMark's rule of three these would not be a pair.
            let style = after.map_or(Style::default(), |(_, style)| style);
            for (_, it) in &mut run[first..at] {
                (it.bold, it.italic) = (style.bold, style.italic);
            }
            at = first;
        } else {
            (first, opened) = (at, close + open);
            at += 1;
        }
    }
}
