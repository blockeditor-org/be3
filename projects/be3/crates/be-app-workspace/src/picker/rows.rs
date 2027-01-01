//! What the picker lists. New: the common kinds, and under More kinds all of them. Search: with
//! nothing typed the blocks shown lately, or the newest of one kind; with something typed the
//! blocks so named, then those that say it, then what may be made.

use be_sdk_beui::be_block::WORKSPACE_TYPE;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::metadata::clip_name;
use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypes, TemplateCategory, TemplateEntry};
use be_sdk_beui::beui::icons::{
    Glyph, ICON_BLOCKS, ICON_ELLIPSIS, ICON_FOLDER, ICON_LAYOUT_TEMPLATE, ICON_LINK, ICON_PLUS,
    ICON_UPLOAD,
};
use be_sdk_beui::{
    BlockInfo, BlockParent, NamedBlock, PickPurpose, Press, Search, SearchHit, SearchLocation,
    SearchResults, label_glyph,
};
use be_type_workspace::FolderContent;
use std::collections::HashSet;
use std::ops::Range;
use uuid::Uuid;

use super::model::{Found, LISTED, Panel, Pick, PickAction};
use super::picking::Picker;

/// What a section of the list holds.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Kind {
    /// The common kinds, as tiles.
    New,
    /// Every kind but those under a heading of their own.
    Kinds,
    /// The ways a block of this type begins, under what that is called.
    Beginnings(Uuid),
    Games,
    Testing,
    /// Opens the page of all the kinds.
    Every,
    /// Opens the search for a block to link.
    Link,
    /// The blocks there are, with nothing typed.
    Blocks,
    Named,
    Content,
    /// What may be made of what is typed.
    Create,
}

impl Kind {
    /// Whether its rows make blocks.
    pub(crate) fn makes(self) -> bool {
        !matches!(self, Self::Blocks | Self::Named | Self::Content)
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Kinds | Self::Beginnings(_) | Self::Games | Self::Testing => "kind",
            Self::Every => "every",
            Self::Link => "link",
            Self::Blocks => "blocks",
            Self::Named => "named",
            Self::Content => "content",
            Self::Create => "create",
        }
    }
}

/// How many kinds Search offers to make of what is typed.
const OFFERED: usize = 3;

/// What the row a file was asked for from says until it is there.
const IMPORTING: &str = "Importing\u{2026}";

/// What the row of the block being made says once that takes a moment.
const MAKING: &str = "Making\u{2026}";

/// The row that asks for a file of any kind.
pub(crate) const IMPORT: &str = "import";

/// The row that lists more blocks.
pub(crate) const MORE: &str = "more";

/// What the kinds that are games are called together, and those there are to test with.
const GAMES: &str = "Games";
const TESTING: &str = "Testing";

/// Said of a kind whose blocks an update loses.
pub(crate) const LOST: &str = "Lost when the app updates";

pub(crate) const UNFILED: &str = "Unfiled";

/// What names a row: its section, and what it is in it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct RowKey(pub(crate) Kind, pub(crate) String);

/// Words shown, and what of them was looked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Words {
    pub(crate) text: String,
    pub(crate) found: Option<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: RowKey,
    pub(crate) name: Words,
    /// Said beneath the name: where the block is, or where one is made.
    pub(crate) place: String,
    /// Said beneath that: its words that were found.
    pub(crate) says: Words,
    /// Said at the end of the row.
    pub(crate) note: &'static str,
    /// Whether an update loses its blocks, which a mark says (`LOST`).
    pub(crate) lost: bool,
    pub(crate) glyph: Option<Glyph>,
    pub(crate) color: Option<[u8; 3]>,
    /// What the account has not read in the block (`BlockInfo::unread`).
    pub(crate) unread: u32,
    pub(crate) does: PickAction,
}

impl Row {
    fn new(kind: Kind, id: impl ToString, name: impl Into<String>, does: PickAction) -> Self {
        Self {
            key: RowKey(kind, id.to_string()),
            name: Words {
                text: name.into(),
                found: None,
            },
            place: String::new(),
            says: Words::default(),
            note: "",
            lost: false,
            glyph: None,
            color: None,
            unread: 0,
            does,
        }
    }

    fn glyph(mut self, glyph: Glyph) -> Self {
        self.glyph = Some(glyph);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    pub(crate) kind: Kind,
    pub(crate) title: String,
    pub(crate) rows: Vec<Row>,
}

impl Section {
    fn new(kind: Kind, title: impl Into<String>, rows: Vec<Row>) -> Self {
        Self {
            kind,
            title: title.into(),
            rows,
        }
    }
}

impl Picker {
    /// The search the page shows, among the blocks this pick takes: none where it finds no blocks.
    pub(crate) fn search(&self, held: &Pick) -> Option<Search> {
        if !matches!(held.page.panel, Panel::Search | Panel::Link) {
            return None;
        }
        let types = match held.page.kind {
            Some(kind) => vec![kind],
            None => held.filter.block_types.clone(),
        };
        let text = self.typed();
        let recent = matches!(held.filter.purpose, PickPurpose::GoTo { .. });
        let [mut except, above] = [held.filter.excluded.clone(), self.above(held)];
        except.extend(above);
        let most = match &text {
            Some(_) => LISTED,
            // What was shown lately is told: only which kinds there are is asked for.
            None if recent && held.page.kind.is_none() => 0,
            None => held.page.most,
        };
        Some(Search {
            text: text.unwrap_or_default(),
            within: None,
            types,
            except,
            outside: held.place.filter(|_| !recent),
            most,
        })
    }

    /// The page's title, but for Search's, whose field says what it is.
    pub(crate) fn title(&self, held: &Pick) -> String {
        match held.page.panel {
            Panel::New | Panel::Kinds => format!("New {}", self.placed(held)),
            Panel::Link => format!("Link {}", self.placed(held)),
            Panel::Search | Panel::Places => String::new(),
        }
    }

    /// Where what is made goes, as it is said of it.
    fn placed(&self, held: &Pick) -> String {
        match self.place(held) {
            Some(BlockParent::Block(place)) => match self.info(place) {
                Some(info) => format!("in {}", info.label(&*self.types()).name),
                None => "here".to_owned(),
            },
            Some(_) => format!("in {UNFILED}"),
            None => "here".to_owned(),
        }
    }

    /// The types to choose one of, to list its blocks alone: those of the blocks there are, the
    /// common ones first. None where there is no choice.
    pub(crate) fn filters(&self, held: &Pick, found: &SearchResults) -> Vec<(Uuid, String)> {
        let types = self.types();
        let common = |kind: Uuid| {
            let mut templates = types.templates().iter();
            let common = templates.find_map(|it| (it.block_type == kind).then_some(it.common)?);
            match kind == FolderContent::CONTENT_TYPE {
                true => 0,
                false => common.unwrap_or(u8::MAX),
            }
        };
        let kinds = found.kinds.iter().filter(|kind| held.allowed(**kind));
        let kinds = kinds.filter(|kind| **kind != WORKSPACE_TYPE);
        let mut kinds: Vec<_> = kinds
            .filter_map(|kind| Some((*kind, types.display_name(*kind)?.to_owned())))
            .collect();
        kinds.sort_by_cached_key(|(kind, name)| (common(*kind), name.to_lowercase()));
        match kinds.len() {
            1 => Vec::new(),
            _ => kinds,
        }
    }

    pub(crate) fn sections(&self, held: &Pick, found: Option<&SearchResults>) -> Vec<Section> {
        let catalog = self.types();
        let listing = Listing {
            picker: self,
            held,
            catalog: &catalog,
        };
        let typed = self.typed();
        let mut sections = match held.page.panel {
            Panel::New => vec![Section::new(Kind::New, "", listing.tiles())],
            Panel::Kinds => listing.kinds(typed.as_deref()),
            Panel::Places => Vec::new(),
            Panel::Search | Panel::Link => match (&typed, found) {
                (Some(typed), Some(found)) => listing.found(typed, found),
                (Some(_), None) => Vec::new(),
                (None, found) => listing.blocks(found),
            },
        };
        sections.retain(|section| !section.rows.is_empty());
        sections
    }

    /// What New opens the page of all the kinds for, if that has more than its tiles.
    pub(crate) fn has_more_kinds(&self, held: &Pick) -> bool {
        let catalog = self.types();
        let listing = Listing {
            picker: self,
            held,
            catalog: &catalog,
        };
        listing.has_more_kinds()
    }
}

/// Whether a block of the type is only a container, which has no document of its own.
pub(crate) fn goes_in(catalog: &BlockCatalog, block_type: Uuid) -> bool {
    catalog.press(block_type) == Press::Zoom
}

pub(crate) fn tile_key(template: &TemplateEntry) -> String {
    format!("{}/{}", template.editor, template.template)
}

/// Whether the picker makes `template`'s block itself, rather than an editor (a folder).
pub(crate) fn made_here(template: &TemplateEntry) -> bool {
    template.editor.is_nil()
}

/// The one template to make a block of `block_type` from: the common one where there are several.
pub(crate) fn template_of(catalog: &BlockCatalog, block_type: Uuid) -> Option<TemplateEntry> {
    let templates = catalog.templates().iter().cloned().chain(folder(catalog));
    templates
        .filter(|template| template.block_type == block_type)
        .min_by_key(|template| (template.common.is_none(), template.common))
}

/// A folder, which no editor makes: it is only a container (projects/be3/guides/blocks/workspaces.md), so the
/// picker makes it itself, empty (`made_here`), and nothing opens it.
fn folder(catalog: &BlockCatalog) -> Option<TemplateEntry> {
    let block_type = FolderContent::CONTENT_TYPE;
    Some(TemplateEntry {
        color: catalog.color(block_type),
        editor: Uuid::nil(),
        template: "folder".to_owned(),
        block_type,
        name: catalog.display_name(block_type)?.to_owned(),
        icon: catalog.icon(block_type),
        category: TemplateCategory::Regular,
        common: Some(0),
        file: None,
    })
}

/// Where a word of `name` starts with a word of `typed`.
fn named_so(name: &str, typed: &str) -> Option<Range<usize>> {
    let words = |text: &str| -> Vec<Range<usize>> {
        let mut words: Vec<Range<usize>> = Vec::new();
        for (at, letter) in text.char_indices().filter(|(_, it)| it.is_alphanumeric()) {
            let end = at + letter.len_utf8();
            match words.last_mut() {
                Some(word) if word.end == at => word.end = end,
                _ => words.push(at..end),
            }
        }
        words
    };
    let typed: Vec<String> = words(typed)
        .into_iter()
        .map(|word| typed[word].to_lowercase())
        .collect();
    words(name).into_iter().find_map(|word| {
        let starts = |typed: &&String| name[word.clone()].to_lowercase().starts_with(&***typed);
        let typed = typed
            .iter()
            .filter(starts)
            .max_by_key(|typed| typed.len())?;
        // As many letters as were typed, which may be of another case and length.
        let mut letters = name[word.clone()].char_indices();
        let end = letters
            .nth(typed.chars().count())
            .map_or(word.end, |(at, _)| word.start + at);
        Some(word.start..end)
    })
}

struct Listing<'a> {
    picker: &'a Picker,
    held: &'a Pick,
    catalog: &'a BlockCatalog,
}

impl Listing<'_> {
    /// Whether `block`, which no search found, answers the pick as those one finds do.
    fn answers(&self, block: &BlockInfo) -> bool {
        let search = self.picker.search(self.held).unwrap_or_default();
        !block.deleted
            && block.access.can_view()
            && self.catalog.display_name(block.block_type).is_some()
            && block.parent != Some(BlockParent::Detached)
            && (search.types.is_empty() || search.types.contains(&block.block_type))
            && !search.except.contains(&block.id)
            && !(search.outside.is_some() && block.parent == search.outside)
    }

    /// The row of a block, as it looks in its folder.
    fn row(&self, kind: Kind, block: &BlockInfo) -> Row {
        let label = block.label(self.catalog);
        let found = Found {
            id: block.id,
            block_type: block.block_type,
            name: label.name.clone(),
            at: None,
        };
        let container = goes_in(self.catalog, block.block_type).then_some(ICON_FOLDER);
        Row {
            place: self.picker.path(block).join(" / "),
            glyph: label_glyph(&label).or(container),
            color: self.catalog.color(block.block_type),
            unread: block.unread,
            ..Row::new(kind, block.id, label.name, PickAction::Choose(found))
        }
    }

    /// The row of a block found by its name or listed, which may be known by that alone.
    fn named(&self, kind: Kind, block: &NamedBlock) -> Row {
        let does = PickAction::Choose(Found {
            id: block.block_id,
            block_type: block.block_type,
            name: block.name.clone(),
            at: None,
        });
        let known = self.picker.info(block.block_id);
        let known = known.map(|block| self.row(kind, &block));
        let container = goes_in(self.catalog, block.block_type).then_some(ICON_FOLDER);
        Row {
            place: block.folders.join(" / "),
            glyph: match &known {
                Some(known) => known.glyph,
                None => self.catalog.icon(block.block_type).or(container),
            },
            color: self.catalog.color(block.block_type),
            unread: known.map_or(0, |known| known.unread),
            ..Row::new(kind, block.block_id, block.name.clone(), does)
        }
    }

    /// The blocks there are, where nothing is typed: those shown lately, or the newest.
    fn blocks(&self, found: Option<&SearchResults>) -> Vec<Section> {
        let mut sections = Vec::new();
        let everything = self.held.page.kind.is_none();
        if everything
            && self.held.filter.purpose == PickPurpose::Put
            && self.picker.makes(self.held)
        {
            let title = format!("New {}", self.picker.placed(self.held));
            sections.push(Section::new(Kind::New, title, self.tiles()));
            if self.has_more_kinds() {
                let does = PickAction::Open(Panel::Kinds, String::new());
                let every = Row::new(Kind::Every, "", "More kinds", does).glyph(ICON_BLOCKS);
                sections.push(Section::new(Kind::Every, "", vec![every]));
            }
        }
        let rows = match &self.held.filter.purpose {
            PickPurpose::GoTo { recent, .. } if everything => {
                let recent = recent.iter().filter_map(|id| self.picker.info(*id));
                let recent = recent.filter(|block| self.answers(block));
                recent.map(|block| self.row(Kind::Blocks, &block)).collect()
            }
            _ => found.map_or_else(Vec::new, |found| {
                let named = found.names.iter();
                let named = named.map(|block| self.named(Kind::Blocks, block));
                let more = Row::new(Kind::Blocks, MORE, "Show more", PickAction::More)
                    .glyph(ICON_ELLIPSIS);
                named.chain(found.more.then_some(more)).collect()
            }),
        };
        let any = everything && self.held.filter.block_types.is_empty();
        let title = if any { "Recent" } else { "Newest first" };
        sections.push(Section::new(Kind::Blocks, title, rows));
        sections
    }

    /// Whether a found block was given just the name typed: one without a name is called what its
    /// kind is.
    fn names_one(&self, typed: &str, found: &SearchResults) -> bool {
        let typed = typed.to_lowercase();
        found.names.iter().any(|block| {
            block.name.to_lowercase() == typed
                && self.catalog.display_name(block.block_type) != Some(&*block.name)
        })
    }

    /// What was found for what is typed: the blocks so named, then those that say it, then what may
    /// be made. A pick to put something in the block that asked mostly makes it, so the kinds so
    /// called come before all there is but one of just that name.
    fn found(&self, typed: &str, found: &SearchResults) -> Vec<Section> {
        let named = found.names.iter();
        let mut named: Vec<Row> = named
            .map(|block| {
                let mut row = self.named(Kind::Named, block);
                row.name.found = named_so(&row.name.text, typed);
                row
            })
            .collect();
        // A block is asked for by its id too, which no search finds it by.
        let by_id = typed.parse().ok().and_then(|id| self.picker.info(id));
        let by_id = by_id.filter(|block| self.answers(block));
        named.extend(by_id.map(|block| self.row(Kind::Named, &block)));
        let mut sections = vec![
            Section::new(Kind::Named, "Names", named),
            Section::new(Kind::Content, "Contents", self.content(found)),
        ];
        if self.picker.makes(self.held) {
            let kinds = self.called(typed);
            let first = self.held.filter.purpose == PickPurpose::Put
                && !kinds.is_empty()
                && !self.names_one(typed, found);
            let at = if first { 0 } else { sections.len() };
            sections.insert(at, self.create(typed, kinds));
        }
        sections
    }

    /// The blocks that say what is typed, and are not named so.
    fn content(&self, found: &SearchResults) -> Vec<Row> {
        let names: HashSet<Uuid> = found.names.iter().map(|named| named.block_id).collect();
        let hits = found.hits.iter();
        let hits: Vec<_> = hits.filter(|hit| !names.contains(&hit.block_id)).collect();
        // They come together, once what each is in is known.
        if !self.picker.knows_hits(found) {
            return Vec::new();
        }
        let says = |hit: &SearchHit| {
            let block = self.picker.info(hit.block_id)?;
            self.catalog.display_name(block.block_type)?;
            Some(self.says(hit, &block))
        };
        hits.into_iter().filter_map(says).collect()
    }

    fn says(&self, hit: &SearchHit, block: &BlockInfo) -> Row {
        let mut row = self.row(Kind::Content, block);
        row.key.1 = format!("{}{}", hit.block_id, hit.key);
        row.says = Words {
            text: hit.snippet.clone(),
            found: hit.matched().next(),
        };
        if let (PickAction::Choose(found), Some(words)) = (&mut row.does, &row.says.found) {
            found.at = Some(SearchLocation {
                key: hit.key.clone(),
                text: hit.snippet[words.clone()].to_owned(),
            });
        }
        row
    }

    fn offered(&self) -> impl Iterator<Item = TemplateEntry> {
        let templates = self.catalog.templates().iter().cloned();
        let templates = templates.chain(folder(self.catalog));
        templates.filter(|template| self.held.allowed(template.block_type))
    }

    /// The kinds offered at once: the asking editor's own templates, else the common ones, or
    /// all where none is.
    fn common(&self) -> Vec<TemplateEntry> {
        let asking = self.held.parent.block().and_then(|it| self.picker.info(it));
        if self.held.filter.purpose == PickPurpose::Put
            && let Some(asking) = asking
        {
            let editor = self.catalog.own_editor(asking.block_type, None);
            let own = |entry: &TemplateEntry| {
                entry.category == TemplateCategory::Template && Some(entry.editor) == editor
            };
            let own: Vec<_> = self.offered().filter(own).collect();
            if !own.is_empty() {
                return own;
            }
        }
        let mut common: Vec<_> = self.offered().filter(|it| it.common.is_some()).collect();
        common.sort_by_key(|entry| entry.common);
        match common.is_empty() {
            true => by_name(self.offered()),
            false => common,
        }
    }

    /// The common kinds, and a file to import. In a folder a folder and a file come first; what is
    /// put in a document, where Enter takes the first, is mostly another document.
    fn tiles(&self) -> Vec<Row> {
        let import = self.under_way(IMPORT).unwrap_or("Import a file");
        let import = Row::new(Kind::New, IMPORT, import, PickAction::Import).glyph(ICON_UPLOAD);
        let (folders, documents): (Vec<_>, Vec<_>) = self.common().into_iter().partition(made_here);
        let [folders, documents] =
            [folders, documents].map(|kinds| kinds.into_iter().map(|it| self.make(Kind::New, &it)));
        match self.held.filter.purpose {
            PickPurpose::Put => documents.chain(folders).chain([import]).collect(),
            _ => folders.chain([import]).chain(documents).collect(),
        }
    }

    fn has_more_kinds(&self) -> bool {
        let shown = self.common().len();
        self.offered().count() > shown || !self.templates().is_empty() || self.links()
    }

    /// What the row that something was asked for from says while that is on its way.
    fn under_way(&self, row: &str) -> Option<&'static str> {
        let late = self.held.late;
        if let Some(asked) = &self.held.importing
            && asked.row == row
        {
            return match asked.file {
                true => Some(IMPORTING),
                false => late.then_some(MAKING),
            };
        }
        let made = self.held.creating.as_ref().filter(|_| late)?;
        (tile_key(&made.template) == row).then_some(MAKING)
    }

    fn make(&self, kind: Kind, entry: &TemplateEntry) -> Row {
        let key = tile_key(entry);
        let name = match (self.under_way(&key), kind) {
            (Some(says), _) => says,
            (None, Kind::New) => self.catalog.kind_name(entry),
            (None, _) => &entry.name,
        };
        Row {
            glyph: entry.icon,
            color: entry.color,
            lost: self.catalog.early(entry.block_type),
            ..Row::new(kind, key, name, PickAction::Make(entry.clone()))
        }
    }

    /// The templates of the workspace, which a copy is made of.
    fn templates(&self) -> Vec<BlockInfo> {
        let place = self.picker.place(self.held).unwrap_or(self.held.parent);
        let templates = self.picker.templates_for(place);
        let templates = templates.into_iter().filter_map(|id| self.picker.info(id));
        templates
            .filter(|template| self.held.allowed(template.block_type))
            .collect()
    }

    /// Whether what is there already can be linked where New adds: in a block that holds others.
    fn links(&self) -> bool {
        matches!(
            self.held.filter.purpose,
            PickPurpose::New(BlockParent::Block(_))
        )
    }

    /// All the kinds by name, each before the workspace's templates of it, or those called what is
    /// `typed`; then, under headings of their own, the ways one of a type begins, the games and those
    /// to test with.
    fn kinds(&self, typed: Option<&str>) -> Vec<Section> {
        let called = |name: &str| match typed {
            Some(typed) => named_so(name, typed).is_some(),
            None => true,
        };
        let mut sections = vec![
            Section::new(Kind::Kinds, "", Vec::new()),
            Section::new(Kind::Games, GAMES, Vec::new()),
            Section::new(Kind::Testing, TESTING, Vec::new()),
        ];
        let mut templates = self.templates();
        let copy = |kind: Kind, template: BlockInfo| {
            let label = template.label(self.catalog);
            called(&label.name).then(|| {
                let key = template.id.to_string();
                let name = self.under_way(&key).map_or(label.name, str::to_owned);
                Row {
                    color: self.catalog.color(template.block_type),
                    lost: self.catalog.early(template.block_type),
                    note: "Template",
                    ..Row::new(kind, key, name, PickAction::CopyTemplate(template.id))
                        .glyph(ICON_LAYOUT_TEMPLATE)
                }
            })
        };
        let mut copies = |kind: Kind, block_type: Uuid| {
            let of_it = templates.extract_if(.., |it| it.block_type == block_type);
            let rows: Vec<Row> = of_it.filter_map(|it| copy(kind, it)).collect();
            rows
        };
        for entry in by_name(self.offered()) {
            let kind = match entry.category {
                TemplateCategory::Regular | TemplateCategory::Template => Kind::Kinds,
                TemplateCategory::Beginning => Kind::Beginnings(entry.block_type),
                TemplateCategory::Game => Kind::Games,
                TemplateCategory::Debug => Kind::Testing,
            };
            let at = sections.iter().position(|section| section.kind == kind);
            let at = at.unwrap_or_else(|| {
                let title = self.catalog.kind_name(&entry);
                sections.push(Section::new(kind, title, Vec::new()));
                sections.len() - 1
            });
            let Section { title, rows, .. } = &mut sections[at];
            // Typed, what they are called together finds them all.
            if called(&entry.name) || (typed.is_some() && called(title)) {
                rows.push(Row {
                    note: match entry.file {
                        Some(_) => "From a file",
                        None => "",
                    },
                    ..self.make(kind, &entry)
                });
            }
            if !matches!(
                entry.category,
                TemplateCategory::Beginning | TemplateCategory::Template
            ) {
                rows.extend(copies(kind, entry.block_type));
            }
        }
        for section in &mut sections {
            if let Kind::Beginnings(block_type) = section.kind {
                section.rows.extend(copies(section.kind, block_type));
            }
        }
        // Those of kinds nothing else makes here.
        let rest = templates.into_iter();
        let rest = rest.filter_map(|template| copy(Kind::Kinds, template));
        sections[0].rows.extend(rest);
        sections.sort_by_cached_key(|section| match section.kind {
            Kind::Kinds => (0, String::new()),
            Kind::Beginnings(_) => (1, section.title.to_lowercase()),
            Kind::Games => (2, String::new()),
            _ => (3, String::new()),
        });
        const LINK: &str = "Link something you have\u{2026}";
        if self.links() && called(LINK) {
            let does = PickAction::Open(Panel::Link, String::new());
            let link = Row::new(Kind::Link, "", LINK, does).glyph(ICON_LINK);
            sections.push(Section::new(Kind::Link, "", vec![link]));
        }
        sections
    }

    /// The first kinds called what is typed.
    fn called(&self, typed: &str) -> Vec<Row> {
        let place = self.picker.placed(self.held);
        let mut kinds: Vec<_> = self.offered().collect();
        for entry in &mut kinds {
            let kind = self.catalog.kind_name(entry);
            // Called what it makes, it is the common one.
            if entry.common.is_some() && named_so(&entry.name, typed).is_none() {
                entry.name = kind.to_owned();
            }
        }
        let kinds = by_name(kinds.into_iter()).into_iter().filter_map(|entry| {
            let found = named_so(&entry.name, typed)?;
            let mut row = self.make(Kind::Create, &entry);
            row.name.found = (row.name.text == entry.name).then_some(found);
            row.place.clone_from(&place);
            Some(row)
        });
        kinds.take(OFFERED).collect()
    }

    /// The `kinds` so called, and New with the name typed.
    fn create(&self, typed: &str, mut kinds: Vec<Row>) -> Section {
        let does = PickAction::Open(Panel::New, typed.to_owned());
        let name = format!("New \u{201c}{}\u{201d}", clip_name(typed));
        kinds.push(Row {
            place: self.picker.placed(self.held),
            ..Row::new(Kind::Create, "named", name, does).glyph(ICON_PLUS)
        });
        Section::new(Kind::Create, "Create", kinds)
    }
}

fn by_name(kinds: impl Iterator<Item = TemplateEntry>) -> Vec<TemplateEntry> {
    let mut kinds: Vec<_> = kinds.collect();
    kinds.sort_by_cached_key(|entry| entry.name.to_lowercase());
    kinds
}
