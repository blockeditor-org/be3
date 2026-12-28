use std::ops::Range;
use std::sync::{Arc, Mutex};

use tree_sitter::{InputEdit, Parser, Point, Tree};

use crate::document::{Document, DocumentView, TextLanguage};
use crate::rich::Formats;
use crate::schema::{LineLook, Plain, Schema};
use crate::{TextChange, TextChanges};

mod lexed;
mod markdown;
mod rust;
mod toml;
mod zig;

use lexed::LexedSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Markdown,
    Rust,
    Toml,
    Zig,
    RichText,
}

impl Language {
    pub const fn for_document(language: TextLanguage) -> Option<Self> {
        match language {
            TextLanguage::PlainText => None,
            TextLanguage::Markdown => Some(Self::Markdown),
            TextLanguage::Rust => Some(Self::Rust),
            TextLanguage::Toml => Some(Self::Toml),
            TextLanguage::Zig => Some(Self::Zig),
            TextLanguage::RichText => Some(Self::RichText),
        }
    }

    /// The highlighter a code block's language name (a Markdown fence's info string, a rich
    /// text code block's language) asks for, by its name or a common alias, in any case.
    pub fn for_code_block(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "rust" | "rs" => Some(Self::Rust),
            "toml" => Some(Self::Toml),
            "zig" => Some(Self::Zig),
            _ => None,
        }
    }

    fn grammar(self) -> Option<tree_sitter::Language> {
        match self {
            Self::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
            Self::Zig => Some(tree_sitter_zig::LANGUAGE.into()),
            Self::Markdown | Self::Toml | Self::RichText => None,
        }
    }

    fn chain_start_offset(self, kind: &str, source: &[u8]) -> usize {
        match self {
            Self::Markdown | Self::Toml | Self::RichText => 0,
            Self::Rust => rust::chain_start_offset(kind, source),
            Self::Zig => zig::chain_start_offset(kind, source),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SynHlColorScope {
    Invalid,
    PunctuationImportant,
    Punctuation,
    VariableFunction,
    VariableParameter,
    VariableConstant,
    VariableMutable,
    Variable,
    LiteralString,
    Literal,
    KeywordStorage,
    KeywordPrimitiveType,
    Keyword,
    Comment,
    MarkdownPlainText,
    MarkdownSymbol,
    MarkdownLink,
    MarkdownCode,
    Unstyled,
    Invisible,
}

impl SynHlColorScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::PunctuationImportant => "punctuation_important",
            Self::Punctuation => "punctuation",
            Self::VariableFunction => "variable_function",
            Self::VariableParameter => "variable_parameter",
            Self::VariableConstant => "variable_constant",
            Self::VariableMutable => "variable_mutable",
            Self::Variable => "variable",
            Self::LiteralString => "literal_string",
            Self::Literal => "literal",
            Self::KeywordStorage => "keyword_storage",
            Self::KeywordPrimitiveType => "keyword_primitive_type",
            Self::Keyword => "keyword",
            Self::Comment => "comment",
            Self::MarkdownPlainText => "markdown_plain_text",
            Self::MarkdownSymbol => "markdown_symbol",
            Self::MarkdownLink => "markdown_link",
            Self::MarkdownCode => "markdown_code",
            Self::Unstyled => "unstyled",
            Self::Invisible => "invisible",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SynHlFontFamily {
    #[default]
    Proportional,
    Monospace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SynHlTextSize {
    #[default]
    Body,
    Heading(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SynHlStyle {
    pub color: SynHlColorScope,
    pub family: SynHlFontFamily,
    pub size: SynHlTextSize,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub code: bool,
}

impl SynHlStyle {
    pub const fn plain(color: SynHlColorScope) -> Self {
        Self {
            color,
            family: SynHlFontFamily::Proportional,
            size: SynHlTextSize::Body,
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            code: false,
        }
    }
}

pub struct SyntaxHighlight {
    styles: Styles,
}

#[derive(Clone)]
enum Styles {
    Uniform { style: SynHlStyle, len: usize },
    Lexed(Arc<LexedSource>),
    Rich(Arc<RichSource>),
    Markdown(Arc<MarkdownSource>),
}

struct RichSource {
    formats: Arc<Formats>,
    bytes: Arc<[u8]>,
    schema: Arc<dyn Schema>,
    decorated: Mutex<Vec<(usize, Arc<[SynHlStyle]>)>>,
    looks: std::sync::OnceLock<Vec<LineLook>>,
}

impl RichSource {
    fn style_at(&self, index: usize) -> Option<SynHlStyle> {
        let marks = self.formats.marks_at(index)?;
        let blocks = &self.formats.blocks;
        let at = blocks.partition_point(|block| block.end < index);
        let block = blocks.get(at)?;
        let decoration = self.schema.decorate(&block.props).and_then(|language| {
            let mut first = at;
            while first > 0 && self.schema.decorate(&blocks[first - 1].props) == Some(language) {
                first -= 1;
            }
            let start = blocks[first].start;
            let styles = self.decorations(start, || {
                let mut last = at;
                while last + 1 < blocks.len()
                    && self.schema.decorate(&blocks[last + 1].props) == Some(language)
                {
                    last += 1;
                }
                let end = blocks[last].end.min(self.bytes.len());
                decorations(language, &self.bytes[start..end]).into()
            });
            styles.get(index - start).copied()
        });
        Some(self.schema.leaf_style(marks, &block.props, decoration))
    }

    fn line_look(&self, start: usize) -> Option<LineLook> {
        let blocks = &self.formats.blocks;
        let at = blocks.partition_point(|block| block.end < start);
        let looks = self
            .looks
            .get_or_init(|| self.schema.line_looks(&self.formats));
        looks.get(at).cloned()
    }

    fn decorations(
        &self,
        start: usize,
        lex: impl FnOnce() -> Arc<[SynHlStyle]>,
    ) -> Arc<[SynHlStyle]> {
        let mut decorated = self
            .decorated
            .lock()
            .expect("the decorations were poisoned");
        if let Some((_, styles)) = decorated.iter().find(|(held, _)| *held == start) {
            return Arc::clone(styles);
        }
        let styles = lex();
        decorated.push((start, Arc::clone(&styles)));
        styles
    }
}

struct MarkdownSource {
    bytes: Arc<[u8]>,
    fences: Vec<Range<usize>>,
    windows: Mutex<Windows>,
}

#[derive(Default)]
struct Windows {
    held: Vec<HeldWindow>,
    clock: u64,
}

struct HeldWindow {
    start: usize,
    window: Arc<markdown::MarkdownWindow>,
    used: u64,
}

const MARKDOWN_WINDOWS_KEPT: usize = 128;

impl MarkdownSource {
    fn new(bytes: Arc<[u8]>) -> Self {
        Self {
            fences: markdown::fences(&bytes),
            bytes,
            windows: Mutex::default(),
        }
    }

    fn window(&self, index: usize) -> (usize, Arc<markdown::MarkdownWindow>) {
        let mut windows = self
            .windows
            .lock()
            .expect("the markdown windows were poisoned");
        windows.clock += 1;
        let clock = windows.clock;
        let after = windows.held.partition_point(|held| held.start <= index);
        if let Some(held) = after
            .checked_sub(1)
            .and_then(|found| windows.held.get_mut(found))
            .filter(|held| index < held.start + held.window.len)
        {
            held.used = clock;
            return (held.start, Arc::clone(&held.window));
        }
        let mut range = markdown::window_range(&self.bytes, &self.fences, index..index + 1);
        if let Some(before) = after.checked_sub(1).map(|found| &windows.held[found]) {
            range.start = range.start.max(before.start + before.window.len);
        }
        if let Some(next) = windows.held.get(after) {
            range.end = range.end.min(next.start);
        }
        let window = Arc::new(markdown::parse_window(&self.bytes[range.clone()]));
        if windows.held.len() >= MARKDOWN_WINDOWS_KEPT
            && let Some(oldest) = (0..windows.held.len()).min_by_key(|at| windows.held[*at].used)
        {
            windows.held.remove(oldest);
        }
        let at = windows
            .held
            .partition_point(|held| held.start < range.start);
        windows.held.insert(
            at,
            HeldWindow {
                start: range.start,
                window: Arc::clone(&window),
                used: clock,
            },
        );
        (range.start, window)
    }

    fn successor(&self, bytes: Arc<[u8]>, changes: &TextChanges) -> Self {
        let fences = markdown::shifted_fences(&self.bytes, &self.fences, &bytes, changes);
        let fences_kept = fences.len() == self.fences.len()
            && self.fences.iter().zip(&fences).all(|(old, new)| {
                changes.moved(old.start) == Some(new.start)
                    && changes.moved(old.end) == Some(new.end)
            });
        let touched: Vec<Range<usize>> = changes
            .iter()
            .map(|change| markdown::touched_lines(&self.bytes, &change.old))
            .collect();
        let held = match fences_kept {
            false => Vec::new(),
            true => self
                .windows
                .lock()
                .expect("the markdown windows were poisoned")
                .held
                .iter()
                .filter_map(|held| {
                    let end = held.start + held.window.len;
                    let kept = touched
                        .iter()
                        .all(|lines| end < lines.start || held.start >= lines.end);
                    kept.then_some(HeldWindow {
                        start: changes.moved(held.start)?,
                        window: Arc::clone(&held.window),
                        used: held.used,
                    })
                })
                .collect(),
        };
        let clock = self
            .windows
            .lock()
            .expect("the markdown windows were poisoned")
            .clock;
        Self {
            bytes,
            fences,
            windows: Mutex::new(Windows { held, clock }),
        }
    }
}

impl SyntaxHighlight {
    pub(crate) fn plaintext(len: usize) -> Self {
        Self {
            styles: Styles::Uniform {
                style: SynHlStyle::plain(SynHlColorScope::Unstyled),
                len,
            },
        }
    }

    fn rich(formats: Arc<Formats>, bytes: Arc<[u8]>, schema: Arc<dyn Schema>) -> Self {
        Self {
            styles: Styles::Rich(Arc::new(RichSource {
                formats,
                bytes,
                schema,
                decorated: Mutex::default(),
                looks: std::sync::OnceLock::new(),
            })),
        }
    }

    fn markdown(source: Arc<MarkdownSource>) -> Self {
        Self {
            styles: Styles::Markdown(source),
        }
    }

    pub fn advance_and_read(&self, byte_index: usize) -> SynHlColorScope {
        self.style_at(byte_index).color
    }

    pub fn style_at(&self, byte_index: usize) -> SynHlStyle {
        let invalid = SynHlStyle::plain(SynHlColorScope::Invalid);
        match &self.styles {
            Styles::Uniform { style, len } => match byte_index < *len {
                true => *style,
                false => invalid,
            },
            Styles::Lexed(source) => {
                let scopes = source.scopes_in(byte_index..byte_index + 1);
                scopes
                    .first()
                    .map_or(invalid, |scope| SynHlStyle::plain(*scope))
            }
            Styles::Rich(source) => source.style_at(byte_index).unwrap_or(invalid),
            Styles::Markdown(source) => {
                if byte_index >= source.bytes.len() {
                    return invalid;
                }
                let (start, window) = source.window(byte_index);
                window
                    .styles
                    .get(byte_index - start)
                    .copied()
                    .unwrap_or(invalid)
            }
        }
    }

    pub fn styles_in(&self, range: Range<usize>) -> Vec<SynHlStyle> {
        let source = match &self.styles {
            Styles::Markdown(source) => source,
            Styles::Lexed(source) => {
                let scopes = source.scopes_in(range).into_iter();
                return scopes.map(SynHlStyle::plain).collect();
            }
            _ => return range.map(|index| self.style_at(index)).collect(),
        };
        let end = range.end.min(source.bytes.len());
        let mut styles = Vec::with_capacity(end.saturating_sub(range.start));
        let mut at = range.start;
        while at < end {
            let (start, window) = source.window(at);
            let until = end.min(start + window.len);
            styles.extend_from_slice(&window.styles[at - start..until - start]);
            at = until;
        }
        styles
    }

    pub fn bytes(&self) -> Option<Arc<[u8]>> {
        match &self.styles {
            Styles::Markdown(source) => Some(Arc::clone(&source.bytes)),
            Styles::Lexed(source) => Some(Arc::clone(&source.bytes)),
            Styles::Rich(source) => Some(Arc::clone(&source.bytes)),
            _ => None,
        }
    }

    pub fn line_look(&self, start: usize) -> LineLook {
        let look = match &self.styles {
            Styles::Rich(source) => source.line_look(start),
            Styles::Markdown(source) if start < source.bytes.len() => {
                let (window_start, window) = source.window(start);
                let relative = start - window_start;
                window
                    .looks
                    .binary_search_by_key(&relative, |(at, _)| *at)
                    .ok()
                    .map(|found| window.looks[found].1.shifted(window_start as isize))
            }
            _ => None,
        };
        look.unwrap_or_else(|| LineLook::at(start))
    }
}

pub struct Highlighter {
    /// What the revision it is of was coloured with, which the next goes on from.
    held: Option<(u64, Styles)>,
    document: Arc<dyn Document>,
    tree: Option<SyntaxTree>,
    language: Language,
    schema: Arc<dyn Schema>,
}

/// The syntax tree of a text in a programming language, made once a selection grows by it.
struct SyntaxTree {
    parser: Parser,
    tree: Option<Tree>,
    revision: u64,
    bytes: Vec<u8>,
}

pub(crate) fn decorations(language: Language, bytes: &[u8]) -> Vec<SynHlStyle> {
    match language {
        Language::Rust | Language::Zig | Language::Toml => {
            let scopes = language.scopes(bytes).into_iter();
            scopes.map(SynHlStyle::plain).collect()
        }
        Language::Markdown => {
            let source = MarkdownSource::new(bytes.into());
            SyntaxHighlight::markdown(Arc::new(source)).styles_in(0..bytes.len())
        }
        Language::RichText => {
            vec![SynHlStyle::plain(SynHlColorScope::Unstyled); bytes.len()]
        }
    }
}

impl Highlighter {
    pub fn new(document: Arc<dyn Document>, language: Language) -> Self {
        Self {
            held: None,
            document,
            tree: None,
            language,
            schema: Arc::new(Plain),
        }
    }

    pub fn with_schema(mut self, schema: Arc<dyn Schema>) -> Self {
        self.schema = schema;
        self
    }

    /// The syntax tree of the text as it is now, and the text, if its language has one.
    fn parsed(&mut self) -> Option<(&Tree, &[u8])> {
        let grammar = self.language.grammar()?;
        let revision = self.document.revision();
        let changes = self
            .tree
            .as_ref()
            .and_then(|held| self.document.changes_since(held.revision));
        let read = self.document.read()?;
        let document = DocumentView::new(&*read);
        let bytes = document.bytes();
        let held = self.tree.get_or_insert_with(|| {
            let mut parser = Parser::new();
            parser
                .set_language(&grammar)
                .expect("tree-sitter language is incompatible");
            SyntaxTree {
                parser,
                tree: None,
                revision,
                bytes: Vec::new(),
            }
        });
        if let Some(tree) = held.tree.as_mut()
            && held.revision != revision
        {
            let changes = changes.unwrap_or_else(|| TextChanges::between(&held.bytes, bytes));
            // From the last, so each is still where it was.
            for change in changes.iter().rev() {
                tree.edit(&input_edit(change, &held.bytes, bytes));
            }
        }
        if held.tree.is_none() || held.revision != revision {
            held.tree = held.parser.parse(bytes, held.tree.as_ref());
            held.bytes = bytes.to_vec();
            held.revision = revision;
        }
        Some((held.tree.as_ref()?, &held.bytes))
    }

    pub fn highlight(&mut self) -> SyntaxHighlight {
        let revision = self.document.revision();
        if let Some((held, styles)) = &self.held
            && *held == revision
        {
            return SyntaxHighlight {
                styles: styles.clone(),
            };
        }
        let changes = self
            .held
            .as_ref()
            .and_then(|(held, _)| self.document.changes_since(*held));
        let Some(read) = self.document.read() else {
            return SyntaxHighlight::plaintext(0);
        };
        let bytes: Arc<[u8]> = read.slice(0..read.len()).into();
        if self.language == Language::RichText {
            return match read.formats() {
                Some(formats) => SyntaxHighlight::rich(formats, bytes, Arc::clone(&self.schema)),
                None => SyntaxHighlight::plaintext(bytes.len()),
            };
        }
        drop(read);
        let held = self.held.take().map(|(_, styles)| styles);
        let styles = match (self.language, held, changes) {
            (Language::Markdown, Some(Styles::Markdown(held)), Some(changes)) => {
                Styles::Markdown(Arc::new(held.successor(bytes, &changes)))
            }
            (Language::Markdown, ..) => Styles::Markdown(Arc::new(MarkdownSource::new(bytes))),
            (_, Some(Styles::Lexed(held)), Some(changes)) => {
                Styles::Lexed(Arc::new(held.after(bytes, &changes)))
            }
            (language, ..) => Styles::Lexed(Arc::new(LexedSource::new(language, bytes))),
        };
        self.held = Some((revision, styles.clone()));
        SyntaxHighlight { styles }
    }

    pub(crate) fn node_chain(&mut self, start: usize, end: usize) -> Vec<(usize, usize)> {
        if self.language == Language::Markdown {
            let Some(read) = self.document.read() else {
                return Vec::new();
            };
            let bytes = read.slice(0..read.len());
            let fences = markdown::fences(&bytes);
            return markdown::chain(
                &bytes,
                &fences,
                start.min(bytes.len()),
                end.min(bytes.len()),
            );
        }
        let language = self.language;
        let Some((tree, bytes)) = self.parsed() else {
            return Vec::new();
        };
        let root = tree.root_node();
        let document_len = root.end_byte();
        let query_end = if start == end {
            start.saturating_add(1).min(document_len)
        } else {
            end
        };
        let mut node =
            root.descendant_for_byte_range(start.min(document_len), query_end.min(document_len));
        let mut result = Vec::new();
        while let Some(current) = node {
            let mut range = (current.start_byte(), current.end_byte());
            let source = &bytes[range.0.min(bytes.len())..range.1.min(bytes.len())];
            range.0 += language.chain_start_offset(current.kind(), source);
            if result.last().copied() != Some(range) {
                result.push(range);
            }
            node = current.parent();
        }
        result
    }
}

fn input_edit(change: &TextChange, old: &[u8], new: &[u8]) -> InputEdit {
    let start = byte_point(old, change.old.start);
    let inserted = &new[change.new.clone()];
    let within = byte_point(inserted, inserted.len());
    InputEdit {
        start_byte: change.old.start,
        old_end_byte: change.old.end,
        new_end_byte: change.old.start + inserted.len(),
        start_position: start,
        old_end_position: byte_point(old, change.old.end),
        new_end_position: Point {
            row: start.row + within.row,
            column: match within.row {
                0 => start.column + within.column,
                _ => within.column,
            },
        },
    }
}

fn byte_point(bytes: &[u8], index: usize) -> Point {
    let index = index.min(bytes.len());
    let row = bytes[..index].iter().filter(|byte| **byte == b'\n').count();
    let column = bytes[..index]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(index, |newline| index - newline - 1);
    Point { row, column }
}

fn identifier_end(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_') {
        index += 1;
    }
    index
}
