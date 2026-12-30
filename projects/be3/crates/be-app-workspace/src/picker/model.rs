use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::metadata::clip_name;
use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypes, TemplateCategory, TemplateEntry};
use be_sdk_beui::{
    BlockFilter, BlockParent, BlockPick, CreationProgress, Failure, ImportedBlock, OpenPicker,
    PickedBlock, Search, SearchLocation, SearchResults,
};
use be_type_workspace::FolderContent;
use uuid::Uuid;

use super::rows::Kind;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Creating {
    pub(crate) template: TemplateEntry,
    /// The name typed for it, if one was.
    pub(crate) name: Option<String>,
    pub(crate) sent: bool,
    /// Its app took it on: the block is made whether or not the pick goes on.
    pub(crate) working: bool,
}

/// A page of the picker: what it shows, which back returns to as it was left.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Page {
    /// Which of the pages opened it is, counted from the first.
    pub(crate) nth: usize,
    /// The folder gone into, none within for the top; none while it shows where it opened.
    pub(crate) at: Option<Option<Uuid>>,
    /// Where what is made here goes once it is made, which follows the folder gone into; none
    /// where it stays with the block that asked.
    pub(crate) place: Option<BlockParent>,
    /// What was typed as it was left.
    pub(crate) query: String,
    /// What was found for that, which shows until it is found again.
    pub(crate) found: Option<(Search, SearchResults)>,
    /// The sections asked to show more, once for each time.
    pub(crate) more: Vec<Kind>,
}

/// An import or a copy under way, and where what it makes goes, whatever is shown since.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Importing {
    pub(crate) ask: u64,
    /// The row it was asked with, by what that is in its section (`RowKey`).
    pub(crate) row: String,
    pub(crate) place: Option<BlockParent>,
    /// A file is asked for, which the pick lets go of as it ends: a copy is finished.
    pub(crate) file: bool,
}

/// What the picker holds while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pick {
    pub(crate) filter: BlockFilter,
    pub(crate) parent: BlockParent,
    pub(crate) page: Page,
    /// The pages it was opened over, which back leads through.
    pub(crate) before: Vec<Page>,
    /// How many pages were opened over the first, gone back from or not.
    opened: usize,
    pub(crate) creating: Option<Creating>,
    pub(crate) importing: Option<Importing>,
    /// What it makes takes longer than what comes at once, so its row says so.
    pub(crate) late: bool,
    /// Asked to close while it makes a block: it is out of sight and answers once that is there.
    closing: bool,
    pub(crate) error: Option<PickError>,
}

/// Why the picker made nothing: a failure, or a refusal the person can act on, which reads as
/// plain text under its own title.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PickError {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) failed: bool,
}

impl PickError {
    pub(crate) fn failed(message: impl Into<String>) -> Self {
        Self {
            title: "Block picker error".to_owned(),
            message: message.into(),
            failed: true,
        }
    }

    pub(crate) fn refused(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            failed: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PickAction {
    /// Opens a page of the folder, or of the top.
    Into(Option<Uuid>),
    /// Goes out of the folder shown, to the one that lies in, else to the top.
    Out,
    /// Shows the page before.
    Back,
    /// Shows more of the section.
    More(Kind),
    /// Makes a block of the kind, with the name typed for it.
    Make(TemplateEntry, Option<String>),
    /// Answers with a block that is there already.
    Choose(Found),
    Import,
    /// Copies the template, with the name typed for the copy.
    CopyTemplate(Uuid, Option<String>),
    Close,
    DismissError,
}

impl PickAction {
    /// The action of a row of the text before, chosen with `typed` in the field: what it makes has
    /// that name.
    pub(crate) fn named(mut self, typed: Option<String>) -> Self {
        if let Self::Make(_, Some(name)) | Self::CopyTemplate(_, Some(name)) = &mut self
            && let Some(typed) = typed
        {
            *name = clip_name(&typed).to_owned();
        }
        self
    }
}

/// A block that is there already, by the name it shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) id: Uuid,
    pub(crate) block_type: Uuid,
    pub(crate) name: String,
    pub(crate) at: Option<SearchLocation>,
}

pub(crate) enum PickOutcome {
    Open(Box<Pick>),
    Answered(BlockPick, Option<(Uuid, Uuid, Uuid)>),
}

impl Pick {
    pub(crate) fn new(request: OpenPicker) -> Self {
        let place = request.filter.place.and_then(|place| match place {
            BlockParent::Detached => None,
            place => Some(place),
        });
        Self {
            filter: request.filter,
            parent: request.parent,
            page: Page {
                nth: 0,
                at: None,
                place,
                query: String::new(),
                found: None,
                more: Vec::new(),
            },
            before: Vec::new(),
            opened: 0,
            creating: None,
            importing: None,
            late: false,
            closing: false,
            error: None,
        }
    }

    /// Whether it shows its list, which stays until the block it makes is there: the screen goes from
    /// the one to the other at once.
    pub(crate) fn choosing(&self) -> bool {
        self.error.is_none() && !self.closing
    }

    /// Whether a block was asked for, which takes no other press.
    pub(crate) fn busy(&self) -> bool {
        self.creating.is_some() || self.copying()
    }

    /// Whether a block is being made that is there whether or not the pick goes on: closed before,
    /// the pick is over and nothing is made.
    pub(crate) fn making(&self) -> bool {
        self.creating.as_ref().is_some_and(|it| it.working) || self.copying()
    }

    fn copying(&self) -> bool {
        self.importing.as_ref().is_some_and(|asked| !asked.file)
    }

    /// The pick as making failed: it says why, or answers so once it was asked to close.
    fn failed(mut self, error: String) -> PickOutcome {
        if self.closing {
            return PickOutcome::Answered(Err(Failure::Failed(error)), None);
        }
        self.error = Some(PickError::failed(error));
        PickOutcome::Open(Box::new(self))
    }

    pub(crate) fn allowed(&self, block_type: Uuid) -> bool {
        self.filter.block_types.is_empty() || self.filter.block_types.contains(&block_type)
    }

    /// The pick as the page before shows it.
    pub(crate) fn back(&self) -> Option<Self> {
        let mut back = self.clone();
        back.page = back.before.pop()?;
        Some(back)
    }

    pub(crate) fn created_parent(&self) -> BlockParent {
        match self.page.place {
            Some(BlockParent::Root) => BlockParent::Root,
            Some(BlockParent::Unfiled) => BlockParent::Unfiled,
            Some(BlockParent::Block(_) | BlockParent::Detached) | None => self.parent,
        }
    }

    pub(crate) fn import_parent(&self) -> BlockParent {
        match self.page.place {
            Some(BlockParent::Block(container)) => BlockParent::Block(container),
            _ => self.created_parent(),
        }
    }

    pub(crate) fn act(mut self, action: PickAction) -> PickOutcome {
        match action {
            PickAction::Into(folder) => {
                if self.choosing() {
                    self.opened += 1;
                    let place = folder.map_or(BlockParent::Unfiled, BlockParent::Block);
                    let page = Page {
                        nth: self.opened,
                        at: Some(folder),
                        place: self.page.place.map(|_| place),
                        query: String::new(),
                        found: None,
                        more: Vec::new(),
                    };
                    self.before.push(std::mem::replace(&mut self.page, page));
                }
            }
            PickAction::Back => {
                if let Some(back) = self.back().filter(|_| self.choosing()) {
                    self = back;
                }
            }
            PickAction::More(kind) => self.page.more.push(kind),
            PickAction::Make(template, name) => {
                self.creating = Some(Creating {
                    template,
                    name,
                    sent: false,
                    working: false,
                });
            }
            PickAction::Choose(found) => {
                return PickOutcome::Answered(
                    Ok(Some(PickedBlock {
                        block_id: found.id,
                        block_type: found.block_type,
                        linked: true,
                        name: Some(found.name),
                        placed: None,
                        at: found.at,
                    })),
                    None,
                );
            }
            PickAction::Import | PickAction::CopyTemplate(..) | PickAction::Out => {}
            PickAction::Close if self.making() => self.closing = true,
            PickAction::Close => {
                if self.choosing() {
                    return PickOutcome::Answered(Ok(None), None);
                }
            }
            PickAction::DismissError => {
                self.error = None;
            }
        }
        PickOutcome::Open(Box::new(self))
    }

    pub(crate) fn progressed(mut self, progress: &CreationProgress) -> PickOutcome {
        let Some(creating) = &mut self.creating else {
            return PickOutcome::Open(Box::new(self));
        };
        match progress {
            CreationProgress::Created(block) => {
                let block_type = creating.template.block_type;
                let name = creating.name.clone();
                self.made(*block, block_type, name, self.page.place)
            }
            CreationProgress::Failed(error) => {
                self.creating = None;
                self.failed(error.clone())
            }
            CreationProgress::Uncommitted => PickOutcome::Open(Box::new(self)),
            CreationProgress::Working => {
                creating.working = true;
                PickOutcome::Open(Box::new(self))
            }
        }
    }

    pub(crate) fn imported(
        mut self,
        imported: Result<Option<ImportedBlock>, Failure>,
    ) -> PickOutcome {
        let importing = self.importing.take();
        let place = importing.map_or(self.page.place, |importing| importing.place);
        match imported {
            Ok(Some(imported)) if self.allowed(imported.block_type) => {
                let block = imported.block_id;
                let block_type = imported.block_type;
                self.made(block, block_type, imported.name, place)
            }
            Ok(Some(_)) => self.failed("The imported block can't be used here.".to_owned()),
            Ok(None) if self.closing => PickOutcome::Answered(Ok(None), None),
            Ok(None) => PickOutcome::Open(Box::new(self)),
            Err(error) => self.failed(error.to_string()),
        }
    }

    /// Answers the pick with a block made here to go in `place`; with the `name` it has, typed for it or the file's
    /// it was imported from.
    fn made(
        &self,
        block: Uuid,
        block_type: Uuid,
        name: Option<String>,
        place: Option<BlockParent>,
    ) -> PickOutcome {
        let into = match place {
            Some(BlockParent::Block(container)) => Some((block, block_type, container)),
            Some(BlockParent::Root | BlockParent::Detached | BlockParent::Unfiled) | None => None,
        };
        PickOutcome::Answered(
            Ok(Some(PickedBlock {
                block_id: block,
                block_type,
                linked: false,
                name,
                placed: place,
                at: None,
            })),
            into,
        )
    }
}

pub(crate) fn tile_key(template: &TemplateEntry) -> String {
    format!("{}/{}", template.editor, template.template)
}

fn offered<'a>(catalog: &'a BlockCatalog, pick: &'a Pick) -> impl Iterator<Item = TemplateEntry> {
    catalog
        .templates()
        .iter()
        .cloned()
        .chain(folder(catalog))
        .filter(move |template| pick.allowed(template.block_type))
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
        category: TemplateCategory::Important,
        file: None,
    })
}

/// Whether the picker makes `template`'s block itself, rather than an editor (a folder).
pub(crate) fn made_here(template: &TemplateEntry) -> bool {
    template.editor.is_nil()
}

fn sorted(mut templates: Vec<TemplateEntry>) -> Vec<TemplateEntry> {
    templates.sort_by(|a, b| a.name.cmp(&b.name));
    templates
}

/// The kinds offered to make first: the asking editor's own templates, else the common ones.
pub(crate) fn common(catalog: &BlockCatalog, pick: &Pick) -> Vec<TemplateEntry> {
    let of = |category| offered(catalog, pick).filter(move |entry| entry.category == category);
    match pick.filter.templates {
        true => of(TemplateCategory::Template).collect(),
        false => sorted(of(TemplateCategory::Important).collect()),
    }
}

/// The kinds that are games.
pub(crate) fn games(catalog: &BlockCatalog, pick: &Pick) -> Vec<TemplateEntry> {
    let games = |entry: &TemplateEntry| entry.category == TemplateCategory::Game;
    sorted(offered(catalog, pick).filter(games).collect())
}

/// Every other kind of block offered to make: the common ones, then the rest by name.
pub(crate) fn every(catalog: &BlockCatalog, pick: &Pick) -> Vec<TemplateEntry> {
    [
        TemplateCategory::Important,
        TemplateCategory::Regular,
        TemplateCategory::Template,
        TemplateCategory::Debug,
    ]
    .into_iter()
    .flat_map(|category| {
        let templates = offered(catalog, pick).filter(|template| template.category == category);
        sorted(templates.collect())
    })
    .collect()
}
