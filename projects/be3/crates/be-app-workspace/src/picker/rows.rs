//! What the picker lists, in its order: with nothing typed what was shown lately, the folder it
//! is in and every folder there is, and what may be made there; with something typed the blocks so
//! named, those that say it, and what may be made with that name. A pick for an editor, which
//! mostly makes something, lists that first.

use be_sdk_beui::be_block::WORKSPACE_TYPE;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::metadata::clip_name;
use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypes, TemplateEntry};
use be_sdk_beui::beui::icons::{
    Glyph, ICON_BLOCKS, ICON_ELLIPSIS, ICON_FILE_UP, ICON_FOLDER, ICON_LAYOUT_TEMPLATE,
};
use be_sdk_beui::beui::reactive::Pending;
use be_sdk_beui::sections::{shared_with_me, workspaces};
use be_sdk_beui::{
    BlockInfo, BlockParent, NamedBlock, Press, Search, SearchLocation, SearchResults, label_glyph,
};
use be_type_workspace::FolderContent;
use std::collections::HashSet;
use uuid::Uuid;

use super::model::{Found, Pick, PickAction, common, every, games, tile_key};
use super::picking::Picker;

/// What a section of the list holds.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Kind {
    Recent,
    Folder,
    Folders,
    Shared,
    /// The kinds of block called what is typed, where they come before the files.
    Kinds,
    Named,
    Content,
    New,
    /// The games there are to make, beneath the other kinds.
    Games,
    /// The kinds whose blocks an update loses (`BlockCatalog::early`), beneath all others.
    Lost,
}

impl Kind {
    /// How many rows it shows until it is asked for more, so what lies beneath is near and a
    /// large folder opens as fast as a small one.
    fn first(self) -> usize {
        match self {
            Self::Recent => 5,
            _ => 30,
        }
    }

    /// Whether its rows make blocks.
    pub(crate) fn makes(self) -> bool {
        matches!(self, Self::Kinds | Self::New | Self::Games | Self::Lost)
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Folder => "folder",
            Self::Folders => "folders",
            Self::Shared => "shared",
            Self::Kinds => "kinds",
            Self::Named => "named",
            Self::Content => "content",
            Self::New => "new",
            Self::Games => "games",
            Self::Lost => "lost",
        }
    }
}

/// How many more rows a section shows each time it is asked to: one file among more is found by
/// its name.
const MORE: usize = 200;

/// What the row a file was asked for from says until it is there.
const IMPORTING: &str = "Importing\u{2026}";

/// What the row of the block being made says once that takes a moment.
const MAKING: &str = "Making\u{2026}";

/// The row that asks for a file of any kind.
pub(crate) const IMPORT: &str = "import";

/// What the kinds that are games are called together.
const GAMES: &str = "Games";

/// What the kinds are called whose blocks an update loses, and said of each where no heading does.
pub(crate) const LOST: &str = "Lost when the app updates";

/// What names a row: its section, and what it is in it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct RowKey(pub(crate) Kind, pub(crate) String);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: RowKey,
    pub(crate) name: String,
    /// Said beneath the name: where the block is, or its words that were found.
    pub(crate) detail: String,
    /// Said beneath that, in full, of what an update loses where no heading says it (`LOST`).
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
            name: name.into(),
            detail: String::new(),
            lost: false,
            glyph: None,
            color: None,
            unread: 0,
            does,
        }
    }

    fn glyph(mut self, glyph: Option<Glyph>, color: Option<[u8; 3]>) -> Self {
        (self.glyph, self.color) = (glyph, color);
        self
    }

    /// Whether it makes a block with the name typed.
    fn makes_named(&self) -> bool {
        matches!(
            self.does,
            PickAction::Make(_, Some(_)) | PickAction::CopyTemplate(_, Some(_))
        )
    }

    pub(crate) fn goes_in(&self) -> bool {
        matches!(self.does, PickAction::Into(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    pub(crate) kind: Kind,
    pub(crate) title: String,
    pub(crate) rows: Vec<Row>,
    /// Said in place of the rows of a folder that has none to show; none while it is not listed.
    pub(crate) empty: Option<&'static str>,
}

impl Picker {
    /// The search for what is typed, among the blocks this pick takes and the folders.
    pub(crate) fn search(&self, held: &Pick) -> Option<Search> {
        let mut types = held.filter.block_types.clone();
        if !types.is_empty() {
            types.extend([FolderContent::CONTENT_TYPE, WORKSPACE_TYPE]);
        }
        Some(Search {
            text: self.typed()?,
            within: None,
            types,
        })
    }

    pub(crate) fn sections(&self, held: &Pick, found: Option<&SearchResults>) -> Vec<Section> {
        let catalog = self.types();
        let listing = Listing {
            picker: self,
            held,
            catalog: &catalog,
            above: self.above(held.parent),
        };
        let folder = self.folder(held);
        let mut sections = match (self.typed(), found) {
            (Some(typed), Some(found)) => listing.found(&typed, found),
            _ => listing.browsed(folder),
        };
        // A pick to put something in the block that asked mostly makes it, so that comes first: with
        // something typed the kinds so called, before all files but one of just that name.
        let new = listing.new(folder);
        match (&held.filter.recent, self.typed()) {
            (Some(_), _) => sections.extend(new),
            (None, None) => drop(sections.splice(0..0, new)),
            (None, Some(typed)) => {
                for mut new in new {
                    let (named, mut kinds): (Vec<_>, Vec<_>) =
                        new.rows.into_iter().partition(Row::makes_named);
                    new.rows = named;
                    for row in &mut kinds {
                        row.key.0 = Kind::Kinds;
                    }
                    let named = found.is_some_and(|found| listing.names_one(&typed, found));
                    let kinds = Section {
                        kind: Kind::Kinds,
                        title: new.title.clone(),
                        rows: kinds,
                        empty: Some(""),
                    };
                    // Two headings that are alike would not say which is which.
                    if !kinds.rows.is_empty() {
                        new.title =
                            format!("{}, named \u{201c}{}\u{201d}", new.title, clip_name(&typed));
                    }
                    sections.insert(usize::from(named), kinds);
                    sections.push(new);
                }
            }
        }
        sections.retain(|section| !section.rows.is_empty() || section.kind == Kind::Folder);
        sections
    }
}

/// Whether a block of the type holds others for the picker to go into, rather than being chosen.
pub(crate) fn goes_in(catalog: &BlockCatalog, block_type: Uuid) -> bool {
    catalog.press(block_type) == Press::Zoom
}

fn starts_a_word(name: &str, typed: &str) -> bool {
    let starts = |at: usize| !name[..at].ends_with(char::is_alphanumeric);
    name.match_indices(typed).any(|(at, _)| starts(at))
}

struct Listing<'a> {
    picker: &'a Picker,
    held: &'a Pick,
    catalog: &'a BlockCatalog,
    /// The block that asked and those it lies in, none of which may go into it.
    above: Vec<Uuid>,
}

impl Listing<'_> {
    /// Whether `block` answers the pick: to go to, any the account may see; to put in the block
    /// that asked, none that is there or holds it.
    fn answers(&self, block: &BlockInfo) -> bool {
        !block.deleted
            && block.access.can_view()
            && self.takes(block.id, block.block_type, block.parent)
    }

    fn takes(&self, block: Uuid, block_type: Uuid, parent: Option<BlockParent>) -> bool {
        self.held.filter.recent.is_some()
            || (self.held.allowed(block_type)
                && !self.held.filter.excluded.contains(&block)
                && !self.above.contains(&block)
                && parent.is_some_and(|parent| {
                    parent != BlockParent::Detached && Some(parent) != self.held.filter.place
                }))
    }

    fn chosen(&self, kind: Kind, id: impl ToString, block: &BlockInfo) -> Row {
        let label = block.label(self.catalog);
        let found = Found {
            id: block.id,
            block_type: block.block_type,
            name: label.name.clone(),
            at: None,
        };
        Row {
            unread: block.unread,
            ..Row::new(kind, id, label.name.clone(), PickAction::Choose(found))
                .glyph(label_glyph(&label), self.catalog.color(block.block_type))
        }
    }

    /// Whether a block has a row: a folder the account may see, another that answers the pick.
    fn shows(&self, block: &BlockInfo) -> bool {
        self.catalog.display_name(block.block_type).is_some()
            && match goes_in(self.catalog, block.block_type) {
                true => !block.deleted && block.access.can_view(),
                false => self.answers(block),
            }
    }

    /// The row of a block: a folder's goes into it, another's answers the pick.
    fn row(&self, kind: Kind, block: &BlockInfo) -> Row {
        let row = self.chosen(kind, block.id, block);
        match goes_in(self.catalog, block.block_type) {
            true => Row {
                glyph: row.glyph.or(Some(ICON_FOLDER)),
                does: PickAction::Into(Some(block.id)),
                ..row
            },
            false => row,
        }
    }

    fn section(
        &self,
        kind: Kind,
        title: impl Into<String>,
        blocks: impl IntoIterator<Item = BlockInfo>,
    ) -> Section {
        let blocks = blocks.into_iter().filter(|block| self.shows(block));
        Section {
            kind,
            title: title.into(),
            rows: self.first(kind, blocks, |block| self.row(kind, &block)),
            empty: Some(""),
        }
    }

    /// The rows of the first of `items`, and one that shows more. No row is made of the others.
    fn first<T>(
        &self,
        kind: Kind,
        items: impl IntoIterator<Item = T>,
        row: impl Fn(T) -> Row,
    ) -> Vec<Row> {
        let asked = self.held.page.more.iter().filter(|more| **more == kind);
        let first = kind.first() + MORE * asked.count();
        let mut items = items.into_iter();
        let mut rows: Vec<Row> = items.by_ref().take(first).map(row).collect();
        let more = items.count();
        if more > 0 {
            let says = format!("{more} more\u{2026}");
            let asks = PickAction::More(kind);
            rows.push(Row::new(kind, "more", says, asks).glyph(Some(ICON_ELLIPSIS), None));
        }
        rows
    }

    /// What there is with nothing typed: a folder gone into alone, else also what was shown
    /// lately and every folder. The folder it opens in joins them once it is known.
    fn browsed(&self, folder: Option<Option<Uuid>>) -> Vec<Section> {
        let mut sections = Vec::new();
        let opened = self.held.page.at.is_none();
        if let Some(recent) = self.held.filter.recent.as_ref().filter(|_| opened) {
            let blocks = recent.iter().filter_map(|id| self.picker.info(*id));
            sections.push(self.section(Kind::Recent, "Recent", blocks));
        }
        if let Some(folder) = folder.flatten() {
            let children = self.picker.children(folder);
            let empty = match &children {
                Ok(_) => Some("Nothing here yet"),
                Err(Pending::Loading) => None,
                Err(Pending::Failed(_)) => Some("What is in this folder can't be read."),
            };
            let children = children.unwrap_or_default();
            let mut shown = Section {
                empty,
                ..self.section(Kind::Folder, self.name(folder), children)
            };
            // Where a folder itself may answer, it is the first of what is in it.
            if let Some(info) = self.picker.info(folder)
                && self.held.filter.recent.is_none()
                && self.answers(&info)
            {
                shown.rows.insert(
                    0,
                    Row {
                        detail: "This folder".to_owned(),
                        ..self.chosen(Kind::Folder, folder, &info)
                    },
                );
            }
            sections.push(shown);
            // Read as it shows, so that going out of it leads there at once.
            self.picker.above_shown(self.held);
        }
        if opened || folder == Some(None) {
            let editor = self.picker.editor();
            let (roots, shared) = self.picker.top();
            let (organization, account) = (editor.organization_id(), editor.account_id());
            let folders = workspaces(roots, organization, account, self.catalog);
            sections.push(self.section(Kind::Folders, "All folders", folders));
            sections.push(self.section(Kind::Shared, "Shared with me", shared_with_me(shared)));
        }
        sections
    }

    /// Whether a found block was given just the name typed: one without a name is called what its
    /// kind is.
    fn names_one(&self, typed: &str, found: &SearchResults) -> bool {
        let typed = typed.to_lowercase();
        let mut names = found.names.iter().filter(|block| self.finds(block));
        names.any(|block| {
            block.name.to_lowercase() == typed
                && self.catalog.display_name(block.block_type) != Some(&*block.name)
        })
    }

    fn finds(&self, block: &NamedBlock) -> bool {
        goes_in(self.catalog, block.block_type)
            || self.takes(block.block_id, block.block_type, block.parent)
    }

    /// What was found for what is typed: the blocks so named, then those that say it.
    fn found(&self, typed: &str, found: &SearchResults) -> Vec<Section> {
        let named = found.names.iter().filter(|block| self.finds(block));
        let named = self.first(Kind::Named, named, |block| {
            let does = match goes_in(self.catalog, block.block_type) {
                true => PickAction::Into(Some(block.block_id)),
                false => PickAction::Choose(Found {
                    id: block.block_id,
                    block_type: block.block_type,
                    name: block.name.clone(),
                    at: None,
                }),
            };
            let row = Row::new(Kind::Named, block.block_id, block.name.clone(), does).glyph(
                self.catalog.icon(block.block_type),
                self.catalog.color(block.block_type),
            );
            // As it looks in its folder, once more than its name is known.
            let known = self.picker.info(block.block_id);
            let known = known.map(|block| self.row(Kind::Named, &block));
            let (glyph, unread) = known.map_or((row.glyph, 0), |known| (known.glyph, known.unread));
            Row {
                detail: block.folders.join(" / "),
                lost: self.catalog.early(block.block_type),
                glyph,
                unread,
                ..row
            }
        });
        // A block asked for by its id is named by no other row.
        let by_id = typed.parse().ok().and_then(|id| self.picker.info(id));
        let by_id = by_id.filter(|block| self.shows(block));
        let by_id = by_id.map(|block| Row {
            lost: self.catalog.early(block.block_type),
            ..self.row(Kind::Named, &block)
        });
        let names: HashSet<Uuid> = found.names.iter().map(|named| named.block_id).collect();
        let hits = found.hits.iter();
        let hits: Vec<_> = hits.filter(|hit| !names.contains(&hit.block_id)).collect();
        // They come together, once what each is in is known.
        let known = hits.iter().filter(|hit| self.picker.known(hit.block_id));
        let hits = match known.count() == hits.len() {
            true => hits,
            false => Vec::new(),
        };
        let hits = hits.into_iter().filter_map(|hit| {
            let block = self.picker.info(hit.block_id)?;
            self.shows(&block).then_some((hit, block))
        });
        let hits = self.first(Kind::Content, hits, |(hit, block)| {
            let id = format!("{}{}", hit.block_id, hit.key);
            let mut row = self.row(Kind::Content, &block);
            row.key = RowKey(Kind::Content, id);
            row.detail = hit.snippet.clone();
            row.lost = self.catalog.early(block.block_type);
            if let (PickAction::Choose(found), Some(words)) = (&mut row.does, hit.matched().next())
            {
                found.at = Some(SearchLocation {
                    key: hit.key.clone(),
                    text: hit.snippet[words].to_owned(),
                });
            }
            row
        });
        vec![
            Section {
                kind: Kind::Named,
                title: "Named".to_owned(),
                rows: by_id.into_iter().chain(named).collect(),
                empty: Some(""),
            },
            Section {
                kind: Kind::Content,
                title: "In content".to_owned(),
                rows: hits,
                empty: Some(""),
            },
        ]
    }

    fn name(&self, block: Uuid) -> String {
        let info = self.picker.info(block);
        info.map_or_else(
            || "Untitled".to_owned(),
            |info| info.label(self.catalog).name,
        )
    }

    /// What may be made here, by the kinds of block there are: with something typed those so
    /// called, and the common ones named so, else the games beneath them, and beneath those the
    /// kinds an update loses, unless no other is offered. Nothing while the folder they would go in is not known.
    fn new(&self, folder: Option<Option<Uuid>>) -> Vec<Section> {
        let held = self.held;
        let into = match (held.filter.recent.is_some(), folder) {
            (true, None) => return Vec::new(),
            (true, Some(folder)) => folder,
            (false, _) => held.page.place.unwrap_or(held.parent).block(),
        };
        let title = match into {
            Some(into) if self.picker.info(into).is_none() => "New here".to_owned(),
            Some(into) => format!("New in {}", self.name(into)),
            None => "New in Unfiled".to_owned(),
        };
        let takes = into.and_then(|into| self.picker.info(into));
        if held.page.place.is_some() && takes.is_some_and(|folder| !folder.access.can_edit()) {
            return Vec::new();
        }
        let typed = self.picker.typed();
        let named = typed.as_deref().map(|typed| clip_name(typed).to_owned());
        let called = |name: &str| match &named {
            Some(named) => format!("{name} \u{201c}{named}\u{201d}"),
            None => name.to_owned(),
        };
        let asked = held
            .importing
            .as_ref()
            .filter(|asked| asked.file || held.late);
        let asked = asked.map(|asked| (&*asked.row, asked.file));
        let made = held.creating.as_ref().filter(|_| held.late);
        let made = made.map(|creating| tile_key(&creating.template));
        let under_way = asked.or(made.as_deref().map(|row| (row, false)));
        let labelled = |row: &str, label: String| match under_way {
            Some((asked, true)) if asked == row => IMPORTING.to_owned(),
            Some((made, false)) if made == row => MAKING.to_owned(),
            _ => label,
        };
        let make = |kind: Kind, entry: &TemplateEntry, name: Option<String>| {
            let label = match &name {
                Some(_) => called(&entry.name),
                None => entry.name.clone(),
            };
            let label = labelled(&tile_key(entry), label);
            let id = match &name {
                Some(_) => format!("named.{}", tile_key(entry)),
                None => tile_key(entry),
            };
            Row::new(kind, id, label, PickAction::Make(entry.clone(), name))
                .glyph(entry.icon, entry.color)
        };
        let every = every(self.catalog, held);
        let games = games(self.catalog, held);
        let first = common(self.catalog, held);
        // With few kinds, or once asked for, they are all there.
        let all =
            held.page.more.contains(&Kind::New) || first.is_empty() || first.len() == every.len();
        let mut rows: Vec<Row> = Vec::new();
        if let Some(typed) = &typed {
            let typed = typed.to_lowercase();
            let called_so = |name: &str| starts_a_word(&name.to_lowercase(), &typed);
            let all_games = called_so(GAMES);
            let kinds = every.iter().filter(|entry| called_so(&entry.name));
            let games = games
                .iter()
                .filter(|entry| all_games || called_so(&entry.name));
            rows.extend(kinds.chain(games).map(|entry| make(Kind::New, entry, None)));
        }
        let rest = every.iter().filter(|_| all && typed.is_none());
        let rest =
            rest.filter(|entry| !first.iter().any(|first| tile_key(first) == tile_key(entry)));
        let shown = first.iter().chain(rest);
        rows.extend(shown.map(|entry| make(Kind::New, entry, named.clone())));
        if !all && typed.is_none() {
            rows.push(
                Row::new(
                    Kind::New,
                    "every",
                    "More kinds\u{2026}",
                    PickAction::More(Kind::New),
                )
                .glyph(Some(ICON_BLOCKS), None),
            );
        }
        let templates = self.picker.templates_for(held.import_parent());
        rows.extend(templates.into_iter().map(|template| {
            let does = PickAction::CopyTemplate(template, named.clone());
            let label = labelled(&template.to_string(), called(&self.name(template)));
            Row::new(Kind::New, template, label, does).glyph(Some(ICON_LAYOUT_TEMPLATE), None)
        }));
        if typed.is_none() {
            let import = labelled(IMPORT, "Import a file\u{2026}".to_owned());
            rows.push(
                Row::new(Kind::New, IMPORT, import, PickAction::Import)
                    .glyph(Some(ICON_FILE_UP), None),
            );
        }
        let is_lost = |row: &Row| match &row.does {
            PickAction::Make(entry, _) => self.catalog.early(entry.block_type),
            PickAction::CopyTemplate(template, _) => {
                let info = self.picker.info(*template);
                info.is_some_and(|info| self.catalog.early(info.block_type))
            }
            _ => false,
        };
        let section = |kind: Kind, title: String, rows: Vec<Row>| Section {
            kind,
            title,
            rows,
            empty: Some(""),
        };
        let games = games.iter().filter(|_| all && typed.is_none());
        let mut games: Vec<Row> = games.map(|entry| make(Kind::Games, entry, None)).collect();
        // Where all the kinds offered first are lost, every row keeps its place: Enter makes the first.
        let offered = if first.is_empty() { &every } else { &first };
        let keeps = |entry: &TemplateEntry| !self.catalog.early(entry.block_type);
        if typed.is_some() || !offered.iter().any(keeps) {
            for row in rows.iter_mut().chain(&mut games) {
                row.lost = is_lost(row);
            }
            return vec![
                section(Kind::New, title, rows),
                section(Kind::Games, GAMES.to_owned(), games),
            ];
        }
        let (lost, rows): (Vec<_>, Vec<_>) = rows.into_iter().partition(is_lost);
        let (lost_games, games): (Vec<_>, Vec<_>) = games.into_iter().partition(is_lost);
        let mut lost: Vec<Row> = lost.into_iter().chain(lost_games).collect();
        for row in &mut lost {
            row.key.0 = Kind::Lost;
        }
        vec![
            section(Kind::New, title, rows),
            section(Kind::Games, GAMES.to_owned(), games),
            section(Kind::Lost, LOST.to_owned(), lost),
        ]
    }
}
