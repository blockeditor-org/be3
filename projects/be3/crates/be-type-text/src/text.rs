use std::ops::{Range, RangeInclusive};

use be_block_model::{Document, Edit, Model, ObjectId, Sequence, Text};
use be_wasm_schema::Schema;
use uuid::Uuid;

use be_block_content::plain::extension;
use be_block_content::{ChildChange, Root, SearchDocument};
use be_sdk_type_guest::DocumentFile;

/// What a text is written in, by the extension of a file of it: up to 16 lower-case letters,
/// digits, `-`, `+` and `_`, and none for Markdown, for good, as a text that never named one holds
/// none. Any such name may be held: a build that knows no such language edits the text as plain,
/// and keeps the name for the file it exports and for a build that does. It is the extension the
/// file had, so two may name one language (`yml` and `yaml`): whoever asks which it is maps them,
/// and never compares names for it.
#[derive(Clone, Debug, Default, Schema)]
#[schema(unfrozen)]
pub struct TextLanguage(String);

/// Another device wrote the name, so what it reads as counts, and not its bytes.
impl PartialEq for TextLanguage {
    fn eq(&self, other: &Self) -> bool {
        self.extension() == other.extension()
    }
}

impl Eq for TextLanguage {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum TextIndentation {
    Tabs,
    Spaces {
        #[schema(default = 2)]
        width: u8,
    },
}

impl Default for TextIndentation {
    fn default() -> Self {
        Self::Spaces { width: 2 }
    }
}

impl TextIndentation {
    /// How wide spaces may be: a width beyond reads as the nearest of these.
    pub const WIDTHS: RangeInclusive<u8> = 1..=8;

    fn within(self) -> Self {
        match self {
            Self::Tabs => Self::Tabs,
            Self::Spaces { width } => Self::Spaces {
                width: width.clamp(*Self::WIDTHS.start(), *Self::WIDTHS.end()),
            },
        }
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct TextBlock {
    pub language: TextLanguage,
    /// How the person had it indented, and none while no one chose: as the app does then.
    pub indentation: Option<TextIndentation>,
    pub body: Text,
}

pub type TextContent = Document<TextBlock>;

impl TextLanguage {
    /// The language of a file ending in `extension`: plain text for one that names none.
    pub fn of(extension: &str) -> Self {
        let held = Self(match extension {
            "" => "txt".to_owned(),
            extension => extension.to_ascii_lowercase(),
        });
        match held.extension() {
            "md" => Self::default(),
            named => Self(named.to_owned()),
        }
    }

    pub fn extension(&self) -> &str {
        let named = |byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'+' | b'_');
        match self.0.as_str() {
            "" => "md",
            name if name.len() <= 16 && name.bytes().all(named) => name,
            _ => "txt",
        }
    }

    fn media_type(&self) -> &'static str {
        match self.extension() {
            "md" | "markdown" => "text/markdown",
            "rs" => "text/x-rust",
            "zig" => "text/x-zig",
            "toml" => "application/toml",
            _ => "text/plain",
        }
    }
}

impl TextBlock {
    pub fn new(text: impl Into<Vec<u8>>) -> Self {
        Self {
            body: Text::new(text),
            ..Self::default()
        }
    }

    pub fn with_language(mut self, language: TextLanguage) -> Self {
        self.language = language;
        self
    }

    pub fn content(&self) -> TextContent {
        Document::new(self)
    }

    pub fn of(text: &str) -> TextContent {
        Self::new(text).content()
    }

    pub fn body(content: &TextContent) -> Option<&Sequence<u8>> {
        content.text(ObjectId::ROOT, Self::BODY)
    }

    pub fn text(content: &TextContent) -> String {
        Self::body(content).map_or_else(String::new, |body| {
            String::from_utf8_lossy(&body.items()).into_owned()
        })
    }

    pub fn insert(content: &TextContent, client: u64, at: usize, bytes: &[u8]) -> Option<Edit> {
        let op = Self::body(content)?.insert(client, at, bytes.to_vec())?;
        Some(Self::BODY.edit(ObjectId::ROOT, op).into())
    }

    pub fn delete(content: &TextContent, range: Range<usize>) -> Option<Edit> {
        let op = Self::body(content)?.delete(range)?;
        Some(Self::BODY.edit(ObjectId::ROOT, op).into())
    }

    pub fn replace(
        content: &TextContent,
        client: u64,
        range: Range<usize>,
        bytes: &[u8],
    ) -> Option<Edit> {
        let op = Self::body(content)?.replace(client, range, bytes.to_vec())?;
        Some(Self::BODY.edit(ObjectId::ROOT, op).into())
    }

    pub fn rewrite(content: &TextContent, client: u64, bytes: &[u8]) -> Option<Edit> {
        let now = Self::body(content)?.items();
        if now == bytes {
            return None;
        }
        let boundary = |text: &[u8], at: usize| text.get(at).is_none_or(|byte| byte & 0xc0 != 0x80);
        let mut start = now.iter().zip(bytes).take_while(|(a, b)| a == b).count();
        while start > 0 && !(boundary(&now, start) && boundary(bytes, start)) {
            start -= 1;
        }
        let mut tail = now[start..]
            .iter()
            .rev()
            .zip(bytes[start..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while tail > 0 && !(boundary(&now, now.len() - tail) && boundary(bytes, bytes.len() - tail))
        {
            tail -= 1;
        }
        Self::replace(
            content,
            client,
            start..now.len() - tail,
            &bytes[start..bytes.len() - tail],
        )
    }

    pub fn set_language(language: TextLanguage) -> Edit {
        Self::LANGUAGE.set(ObjectId::ROOT, &language).into()
    }

    /// How the text is indented, which another device may have written out of bounds.
    pub fn indentation(content: &TextContent) -> TextIndentation {
        let chosen = content.field(ObjectId::ROOT, Self::INDENTATION);
        chosen.unwrap_or_default().within()
    }

    pub fn set_indentation(indentation: TextIndentation) -> Edit {
        Self::INDENTATION
            .set(ObjectId::ROOT, &Some(indentation.within()))
            .into()
    }

    pub fn linked_blocks(content: &TextContent, organization: Option<Uuid>) -> Vec<Uuid> {
        let mut seen = std::collections::HashSet::new();
        Self::body(content)
            .map_or_else(Vec::new, be_block_content::block_url::block_urls_in)
            .into_iter()
            .filter(|url| {
                organization.is_none_or(|organization| url.organization_id == organization)
            })
            .map(|url| url.block)
            .filter(|id| seen.insert(*id))
            .collect()
    }
}

/// How many bytes either side of a seam between two parts of a long text its search document
/// holds (`search_text_in`): a phrase up to this long across the two is found.
const SEAM: usize = 256;

impl Root for TextBlock {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6f4d_8f85_7991_4cdf_ae41_b526_30df_014b);

    fn name(document: &Document<Self>) -> Option<String> {
        let line = Self::body(document)?.iter().copied();
        let line: Vec<u8> = line.take_while(|byte| *byte != b'\n').collect();
        let line = String::from_utf8_lossy(&line);
        let name = line.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    fn references(document: &Document<Self>, organization: Option<Uuid>) -> Vec<Uuid> {
        Self::linked_blocks(document, organization)
    }

    /// A replaced child repoints every block URL naming it, so unlinking a reference works
    /// whether the text is open in an editor or not. Text keeps the URL of a deleted child.
    fn child_edit(document: &Document<Self>, change: ChildChange, client: u64) -> Option<Edit> {
        let ChildChange::Replace { old, new } = change else {
            return None;
        };
        let ranges = be_block_content::block_url::block_id_ranges(Self::body(document)?, old);
        if ranges.is_empty() {
            return None;
        }
        let new = new.to_string();
        let mut text = document.clone();
        let mut edit = Edit::default();
        for range in ranges.into_iter().rev() {
            let replaced = Self::replace(&text, client, range, new.as_bytes())?;
            text.apply(&replaced);
            edit.0.extend(replaced.0);
        }
        Some(edit)
    }

    /// The text, Markdown as written: one document of the whole text, or for a text saved in
    /// parts one per part, keyed by its hash with that part as its source, and one per seam
    /// between two parts holding `SEAM` bytes either side of it, keyed by both parts' hashes
    /// with the later as its source, so a phrase across two parts is found in the seam. A
    /// document leaves out its body when the index holds it already: a part's when the part is
    /// in `indexed`, a seam's when both its parts are (its key is then one the index holds). So
    /// reindexing a long text after an edit reads the part it changed and the seams beside it.
    fn search_text_in(
        document: &Document<Self>,
        indexed: &std::collections::HashSet<be_block_content::PartRef>,
    ) -> Vec<SearchDocument> {
        let parts = document.text_parts(ObjectId::ROOT, Self::BODY);
        if parts.is_empty() {
            return vec![SearchDocument::whole(Self::text(document))];
        }
        let body = Self::body(document)
            .map(|body| body.items())
            .unwrap_or_default();
        let held = |source: Option<be_block_content::PartRef>| {
            source.is_some_and(|source| indexed.contains(&source))
        };
        let text =
            |range: std::ops::Range<usize>| String::from_utf8_lossy(&body[range]).into_owned();
        let mut documents = Vec::with_capacity(parts.len() * 2);
        for (at, (range, hash, source)) in parts.iter().enumerate() {
            documents.push(SearchDocument {
                key: format!("part.{}", hash.to_hex()),
                source: *source,
                name: None,
                body: (!held(*source)).then(|| text(range.clone())),
            });
            let Some((next, next_hash, next_source)) = parts.get(at + 1) else {
                continue;
            };
            // On characters, which a part's edge may split.
            let continues = |at: usize| body.get(at).is_some_and(|byte| byte & 0xc0 == 0x80);
            let mut from = range.end.saturating_sub(SEAM).max(range.start);
            while from < range.end && continues(from) {
                from += 1;
            }
            let mut to = (next.start + SEAM).min(next.end);
            while to > next.start && continues(to) {
                to -= 1;
            }
            documents.push(SearchDocument {
                key: format!("seam.{}.{}", hash.to_hex(), next_hash.to_hex()),
                source: *next_source,
                name: None,
                body: (!(held(*source) && held(*next_source))).then(|| text(from..to)),
            });
        }
        documents
    }
}

impl DocumentFile for TextBlock {
    fn to_file(content: &Document<Self>) -> Vec<u8> {
        Self::body(content)
            .map(|body| body.items())
            .unwrap_or_default()
    }

    fn file_type(content: &Document<Self>) -> (String, &'static str) {
        let language = content.field(ObjectId::ROOT, Self::LANGUAGE);
        (language.extension().to_owned(), language.media_type())
    }

    fn from_file(
        current: Option<&Document<Self>>,
        name: &str,
        bytes: Vec<u8>,
        client: u64,
    ) -> Option<Document<Self>> {
        // A new block starts as loaded text, which needs no client: the host has none to give
        // a block that does not exist yet.
        let Some(current) = current else {
            return Some(
                Self::new(bytes)
                    .with_language(TextLanguage::of(&extension(name)))
                    .content(),
            );
        };
        let mut text = current.clone();
        if let Some(edit) = Self::rewrite(&text, client, &bytes) {
            text.apply(&edit);
        }
        Some(text)
    }

    fn claims(_: &str, first: &[u8]) -> bool {
        !first.contains(&0)
            && std::str::from_utf8(first).map_or_else(|error| error.error_len().is_none(), |_| true)
    }
}
