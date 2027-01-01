use be_sdk_beui::be_block_content::metadata::clip_name;
use be_sdk_beui::be_sdk_ui::TemplateEntry;
use be_sdk_beui::{
    BlockFilter, BlockParent, BlockPick, CreationProgress, Failure, ImportedBlock, OpenPicker,
    PickPurpose, PickedBlock, Search, SearchLocation, SearchResults,
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Creating {
    pub(crate) template: TemplateEntry,
    /// The name typed for it, if one was.
    pub(crate) name: Option<String>,
    pub(crate) sent: bool,
    /// Its app took it on: the block is made whether or not the pick goes on.
    pub(crate) working: bool,
}

/// What a page of the picker is.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Panel {
    /// Makes a block: its name, and the common kinds.
    New,
    /// All the kinds there are to make.
    Kinds,
    /// Finds a block, and makes what is not there.
    Search,
    /// Finds a block to link where New adds.
    Link,
    /// Finds a place to move blocks to.
    Places,
}

/// A page of the picker, which back returns to as it was left.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Page {
    /// Which of the pages opened it is, counted from the first.
    pub(crate) nth: usize,
    pub(crate) panel: Panel,
    /// What was typed as it was left: of New the name.
    pub(crate) query: String,
    /// The type picked in the row of filters; none for everything.
    pub(crate) kind: Option<Uuid>,
    /// The most blocks listed where nothing is typed.
    pub(crate) most: u32,
    /// What was found last, which shows until it is found again.
    pub(crate) found: Option<(Search, SearchResults)>,
}

impl Page {
    fn new(nth: usize, panel: Panel, query: String) -> Self {
        Self {
            nth,
            panel,
            query,
            kind: None,
            most: LISTED,
            found: None,
        }
    }
}

/// How many blocks a search lists at first, and how many more each time it is asked to.
pub(crate) const LISTED: u32 = 50;
const MORE: u32 = 200;

/// An import or a copy under way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Importing {
    pub(crate) ask: u64,
    /// The row it was asked with, by what that is in its section (`RowKey`).
    pub(crate) row: String,
    /// A file is asked for, which the pick lets go of as it ends: a copy is finished.
    pub(crate) file: bool,
}

/// What the picker holds while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pick {
    pub(crate) filter: BlockFilter,
    pub(crate) parent: BlockParent,
    /// Where what is made goes once it is made; none where it stays with the block that asked.
    pub(crate) place: Option<BlockParent>,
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
            title: "Couldn't add it".to_owned(),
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
    /// Opens a page over the one shown, with this typed.
    Open(Panel, String),
    /// Shows the page before.
    Back,
    /// Lists the blocks of this type alone, or of any.
    Only(Option<Uuid>),
    /// Lists more blocks.
    More,
    Make(TemplateEntry),
    /// Answers with a block that is there already.
    Choose(Found),
    Import,
    CopyTemplate(Uuid),
    Close,
    DismissError,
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
        let (panel, place) = match &request.filter.purpose {
            PickPurpose::Put => (Panel::Search, None),
            PickPurpose::New(place) => (Panel::New, Some(*place)),
            // It is where `place` lies, which is looked up as it is asked for.
            PickPurpose::GoTo { .. } => (Panel::Search, None),
            PickPurpose::Move(_) => (Panel::Places, None),
        };
        Self {
            filter: request.filter,
            parent: request.parent,
            place,
            page: Page::new(0, panel, String::new()),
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

    /// The name typed in the New shown, or that it was opened from.
    pub(crate) fn name(&self) -> Option<String> {
        let mut pages = std::iter::once(&self.page).chain(self.before.iter().rev());
        let named = pages.find(|page| page.panel == Panel::New)?.query.trim();
        (!named.is_empty()).then(|| clip_name(named).to_owned())
    }

    pub(crate) fn created_parent(&self) -> BlockParent {
        match self.place {
            Some(BlockParent::Root) => BlockParent::Root,
            Some(BlockParent::Unfiled) => BlockParent::Unfiled,
            Some(BlockParent::Block(_) | BlockParent::Detached) | None => self.parent,
        }
    }

    pub(crate) fn import_parent(&self) -> BlockParent {
        match self.place {
            Some(BlockParent::Block(container)) => BlockParent::Block(container),
            _ => self.created_parent(),
        }
    }

    pub(crate) fn act(mut self, action: PickAction) -> PickOutcome {
        match action {
            PickAction::Open(panel, query) => {
                if self.choosing() {
                    self.opened += 1;
                    let page = Page::new(self.opened, panel, query);
                    self.before.push(std::mem::replace(&mut self.page, page));
                }
            }
            PickAction::Back => {
                if let Some(back) = self.back().filter(|_| self.choosing()) {
                    self = back;
                }
            }
            PickAction::Only(kind) => {
                self.page.kind = kind;
                self.page.most = LISTED;
            }
            PickAction::More => self.page.most += MORE,
            PickAction::Make(template) => {
                self.creating = Some(Creating {
                    name: self.name(),
                    template,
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
            PickAction::Import | PickAction::CopyTemplate(_) => {}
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
                self.made(*block, block_type, name)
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
        self.importing = None;
        match imported {
            Ok(Some(imported)) if self.allowed(imported.block_type) => {
                let block = imported.block_id;
                let block_type = imported.block_type;
                self.made(block, block_type, imported.name)
            }
            Ok(Some(_)) => self.failed("The imported block can't be used here.".to_owned()),
            Ok(None) if self.closing => PickOutcome::Answered(Ok(None), None),
            Ok(None) => PickOutcome::Open(Box::new(self)),
            Err(error) => self.failed(error.to_string()),
        }
    }

    /// Answers the pick with a block made here, with the `name` it has, typed for it or the file's
    /// it was imported from.
    fn made(&self, block: Uuid, block_type: Uuid, name: Option<String>) -> PickOutcome {
        let into = match self.place {
            Some(BlockParent::Block(container)) => Some((block, block_type, container)),
            Some(BlockParent::Root | BlockParent::Detached | BlockParent::Unfiled) | None => None,
        };
        PickOutcome::Answered(
            Ok(Some(PickedBlock {
                block_id: block,
                block_type,
                linked: false,
                name,
                placed: self.place,
                at: None,
            })),
            into,
        )
    }
}
