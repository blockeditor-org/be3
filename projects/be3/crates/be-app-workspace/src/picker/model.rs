use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockTypes, TemplateCategory, TemplateEntry};
use be_sdk_beui::{
    BlockFilter, BlockParent, BlockPick, ChildId, CreationProgress, Failure, ImportedBlock,
    OpenPicker, PickedBlock, SearchLocation,
};
use be_type_workspace::FolderContent;
use uuid::Uuid;

use super::rows::Kind;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Creating {
    pub(crate) template: TemplateEntry,
    /// The name typed for it, if one was.
    pub(crate) name: Option<String>,
    pub(crate) committed: bool,
    pub(crate) sent: bool,
    pub(crate) child: Option<ChildId>,
    pub(crate) height: Option<f32>,
}

/// What the picker holds while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pick {
    pub(crate) filter: BlockFilter,
    pub(crate) parent: BlockParent,
    /// Where what is made here goes once it is made, which follows the folder gone into; none
    /// where it stays with the block that asked.
    pub(crate) place: Option<BlockParent>,
    /// The folder gone into, none within for the top; none while it shows where it opened.
    pub(crate) at: Option<Option<Uuid>>,
    /// The sections shown whole: all the files of a folder, and every kind of block there is to
    /// make, not only the common ones.
    pub(crate) whole: Vec<Kind>,
    pub(crate) creating: Option<Creating>,
    pub(crate) importing: Option<u64>,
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
    /// Goes into the folder, or out to the top.
    Into(Option<Uuid>),
    /// Shows the section whole.
    Whole(Kind),
    /// Makes a block of the kind, with the name typed for it.
    Make(TemplateEntry, Option<String>),
    /// Answers with a block that is there already.
    Choose(Found),
    Import,
    /// Copies the template, with the name typed for the copy.
    CopyTemplate(Uuid, Option<String>),
    Create,
    CancelCreation,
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
        let place = request.filter.place.and_then(|place| match place {
            BlockParent::Detached => None,
            place => Some(place),
        });
        Self {
            filter: request.filter,
            parent: request.parent,
            place,
            at: None,
            whole: Vec::new(),
            creating: None,
            importing: None,
            error: None,
        }
    }

    pub(crate) fn choosing(&self) -> bool {
        self.creating.is_none() && self.error.is_none()
    }

    /// Whether it shows its list or the dialog of what it makes: one made without a dialog is
    /// made out of sight.
    pub(crate) fn surface_open(&self) -> bool {
        let creating = self.creating.as_ref();
        self.error.is_none() && creating.is_none_or(|creating| creating.template.dialog)
    }

    pub(crate) fn allowed(&self, block_type: Uuid) -> bool {
        self.filter.block_types.is_empty() || self.filter.block_types.contains(&block_type)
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
            PickAction::Into(folder) => {
                if self.choosing() {
                    self.at = Some(folder);
                    self.whole.retain(|kind| *kind == Kind::New);
                    if self.place.is_some() && self.importing.is_none() {
                        self.place = Some(folder.map_or(BlockParent::Unfiled, BlockParent::Block));
                    }
                }
            }
            PickAction::Whole(kind) => self.whole.push(kind),
            PickAction::Make(template, name) => {
                let dialog = template.dialog;
                self.creating = Some(Creating {
                    template,
                    name,
                    committed: false,
                    sent: false,
                    child: None,
                    height: None,
                });
                if !dialog {
                    return self.act(PickAction::Create);
                }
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
            PickAction::Import | PickAction::CopyTemplate(..) => {}
            PickAction::Create => {
                if let Some(creating) = &mut self.creating {
                    creating.committed = true;
                }
            }
            PickAction::CancelCreation => {
                if self.creating.is_some() {
                    return PickOutcome::Answered(Ok(None), None);
                }
            }
            PickAction::Close => {
                if self.choosing() {
                    return PickOutcome::Answered(Ok(None), None);
                }
            }
            PickAction::DismissError => {
                return PickOutcome::Answered(Ok(None), None);
            }
        }
        PickOutcome::Open(Box::new(self))
    }

    pub(crate) fn progressed(mut self, progress: &CreationProgress) -> PickOutcome {
        let Some(creating) = &self.creating else {
            return PickOutcome::Open(Box::new(self));
        };
        match progress {
            CreationProgress::Created(block) => {
                let block_type = creating.template.block_type;
                self.made(*block, block_type, creating.name.clone())
            }
            CreationProgress::Failed(error) => {
                self.creating = None;
                self.error = Some(PickError::failed(error.clone()));
                PickOutcome::Open(Box::new(self))
            }
            CreationProgress::Options | CreationProgress::Working => {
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
            Ok(Some(_)) => {
                self.error = Some(PickError::failed("The imported block can't be used here."));
                PickOutcome::Open(Box::new(self))
            }
            Ok(None) => PickOutcome::Open(Box::new(self)),
            Err(error) => {
                self.error = Some(PickError::failed(error.to_string()));
                PickOutcome::Open(Box::new(self))
            }
        }
    }

    /// Answers the pick with a block made here; with the `name` it has, typed for it or the file's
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
        dialog: false,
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

/// Every kind of block offered to make: the common ones, then the rest by name.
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
