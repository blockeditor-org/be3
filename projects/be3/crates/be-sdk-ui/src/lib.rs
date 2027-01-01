use be_lib_ui_types::FileFilter;
use be_sdk_descriptors::{ChildOperations, Edits, Press};
use beui_lucide::Glyph;
#[cfg(test)]
mod tests;

use be_lib_stable_hash::HashMap;

use uuid::Uuid;

/// A count of bytes as people read it, in decimal units as storage is sold:
/// `950 bytes`, `12 KB`, `3.4 MB`, `10 GB`. Two significant figures below ten
/// of a unit, whole units above.
pub fn bytes_label(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return match bytes {
            1 => "1 byte".to_owned(),
            bytes => format!("{bytes} bytes"),
        };
    }
    let mut value = bytes as f64;
    let mut unit = UNITS[0];
    for next in UNITS {
        value /= 1000.0;
        unit = next;
        if value < 999.5 {
            break;
        }
    }
    match value < 9.95 {
        true => format!("{value:.1} {unit}"),
        false => format!("{value:.0} {unit}"),
    }
}

pub trait BlockTypes {
    fn display_name(&self, block_type: Uuid) -> Option<&str>;
    fn icon(&self, block_type: Uuid) -> Option<Glyph>;
    fn color(&self, _block_type: Uuid) -> Option<[u8; 3]> {
        None
    }
    fn child_operations(&self, _block_type: Uuid) -> ChildOperations {
        ChildOperations::default()
    }
    fn press(&self, _block_type: Uuid) -> Press {
        Press::Open
    }
}

pub struct BlockTypeEntry {
    pub display_name: String,
    pub color: Option<[u8; 3]>,
    pub icon: Option<Glyph>,
    pub children: ChildOperations,
    pub press: Press,
    pub plain_file: bool,
    pub early: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum TemplateCategory {
    #[default]
    Regular,
    /// One of the ways a block of its type begins: a mockup is a canvas.
    Beginning,
    Game,
    Debug,
    Template,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TemplateEntry {
    pub color: Option<[u8; 3]>,
    pub editor: Uuid,
    pub template: String,
    pub block_type: Uuid,
    pub name: String,
    pub icon: Option<Glyph>,
    pub category: TemplateCategory,
    pub common: Option<u8>,
    /// The files a block of it is made of, which the picker asks for one of.
    pub file: Option<FileFilter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorEntry {
    pub editor: Uuid,
    pub edits: Edits,
    pub name: String,
    pub icon: Option<Glyph>,
    pub extensions: Vec<String>,
    /// What the editor exports its block as, from its manifest.
    pub exporters: Vec<ExporterEntry>,
}

/// An exporter an editor's manifest declares (projects/be3/guides/apps/editor.md, "Exporting").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExporterEntry {
    /// The name its code registers it under.
    pub name: String,
    /// What menus call it.
    pub label: String,
}

impl EditorEntry {
    fn edits_type(&self, block_type: Uuid) -> bool {
        match self.edits {
            Edits::Type(edited) => edited == block_type,
            Edits::Any => true,
            Edits::Nothing => false,
        }
    }

    fn opens_file(&self, file_name: Option<&str>) -> bool {
        let Some((stem, extension)) = file_name.and_then(|name| name.rsplit_once('.')) else {
            return false;
        };
        !stem.is_empty()
            && self
                .extensions
                .iter()
                .any(|listed| listed.eq_ignore_ascii_case(extension))
    }
}

#[derive(Default)]
pub struct BlockCatalog {
    types: HashMap<Uuid, BlockTypeEntry>,
    templates: Vec<TemplateEntry>,
    editors: Vec<EditorEntry>,
}

impl BlockCatalog {
    pub fn new(types: impl IntoIterator<Item = (Uuid, BlockTypeEntry)>) -> Self {
        Self {
            types: types.into_iter().collect(),
            templates: Vec::new(),
            editors: Vec::new(),
        }
    }

    pub fn with_editors(mut self, editors: impl IntoIterator<Item = EditorEntry>) -> Self {
        self.editors = editors.into_iter().collect();
        self
    }

    pub fn editors_for(&self, block_type: Uuid, file_name: Option<&str>) -> Vec<&EditorEntry> {
        let plain = self
            .editors
            .iter()
            .filter(|editor| editor.extensions.is_empty());
        let specific = plain
            .clone()
            .filter(|editor| editor.edits == Edits::Type(block_type));
        let programs = self.programs_for(block_type, file_name);
        let any = plain.filter(|editor| editor.edits == Edits::Any);
        specific.chain(programs).chain(any).collect()
    }

    fn programs_for(
        &self,
        block_type: Uuid,
        file_name: Option<&str>,
    ) -> impl Iterator<Item = &EditorEntry> + Clone {
        let plain_file = self.plain_file(block_type);
        self.editors.iter().filter(move |editor| {
            !editor.extensions.is_empty()
                && plain_file
                && editor.edits_type(block_type)
                && editor.opens_file(file_name)
        })
    }

    pub fn edits(&self, editor: Uuid, block_type: Uuid, file_name: Option<&str>) -> bool {
        self.editors_for(block_type, file_name)
            .iter()
            .any(|entry| entry.editor == editor)
    }

    pub fn plain_file(&self, block_type: Uuid) -> bool {
        self.types
            .get(&block_type)
            .is_some_and(|entry| entry.plain_file)
    }

    /// Whether an update loses the blocks a person has of `block_type` (`BlockTypeDescriptor::early`).
    pub fn early(&self, block_type: Uuid) -> bool {
        self.types.get(&block_type).is_some_and(|entry| entry.early)
    }

    pub fn editor(&self, editor: Uuid) -> Option<&EditorEntry> {
        self.editors.iter().find(|entry| entry.editor == editor)
    }

    /// What a block of `block_type` exports as: the exporters of the type's own editor, which
    /// the host runs them in.
    pub fn exporters(&self, block_type: Uuid) -> &[ExporterEntry] {
        self.editors
            .iter()
            .find(|editor| editor.extensions.is_empty() && editor.edits == Edits::Type(block_type))
            .map_or(&[], |editor| editor.exporters.as_slice())
    }

    pub fn own_editor(&self, block_type: Uuid, file_name: Option<&str>) -> Option<Uuid> {
        self.editors
            .iter()
            .find(|editor| editor.extensions.is_empty() && editor.edits == Edits::Type(block_type))
            .or_else(|| self.programs_for(block_type, file_name).next())
            .map(|editor| editor.editor)
    }

    pub fn with_templates(mut self, templates: impl IntoIterator<Item = TemplateEntry>) -> Self {
        self.templates = templates.into_iter().collect();
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Uuid, &BlockTypeEntry)> {
        self.types.iter()
    }

    /// The types that are only containers, which any block can be put in.
    pub fn containers(&self) -> Vec<Uuid> {
        let holds = |entry: &BlockTypeEntry| entry.press == Press::Zoom && entry.children.add;
        let containers = self.types.iter().filter(|(_, entry)| holds(entry));
        let mut containers: Vec<_> = containers.map(|(kind, _)| *kind).collect();
        containers.sort_unstable();
        containers
    }

    pub fn templates(&self) -> &[TemplateEntry] {
        &self.templates
    }

    /// What `template` is called where it stands for all that make its type: what the type is, if
    /// it is only one of the ways that begins.
    pub fn kind_name<'a>(&'a self, template: &'a TemplateEntry) -> &'a str {
        match template.category {
            TemplateCategory::Beginning => self.display_name(template.block_type),
            _ => None,
        }
        .unwrap_or(&template.name)
    }
}

impl BlockTypes for BlockCatalog {
    fn display_name(&self, block_type: Uuid) -> Option<&str> {
        self.types
            .get(&block_type)
            .map(|entry| entry.display_name.as_str())
    }

    fn icon(&self, block_type: Uuid) -> Option<Glyph> {
        self.types.get(&block_type).and_then(|entry| entry.icon)
    }

    fn color(&self, block_type: Uuid) -> Option<[u8; 3]> {
        self.types.get(&block_type).and_then(|entry| entry.color)
    }

    fn child_operations(&self, block_type: Uuid) -> ChildOperations {
        self.types
            .get(&block_type)
            .map_or_else(ChildOperations::default, |entry| entry.children)
    }

    fn press(&self, block_type: Uuid) -> Press {
        self.types
            .get(&block_type)
            .map_or(Press::Open, |entry| entry.press)
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Reach {
    #[default]
    Open,
    Locked,
    NoAccess,
}

impl Reach {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Open => None,
            Self::Locked => Some("Locked"),
            Self::NoAccess => Some("No access"),
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct BlockLabel {
    pub block_type: Uuid,
    pub icon: Option<Glyph>,
    pub name: String,
    pub automatic: bool,
    pub reach: Reach,
    pub deleted: bool,
}

impl BlockLabel {
    pub fn new(
        types: &dyn BlockTypes,
        block_type: Uuid,
        name: Option<&str>,
        named_by_hand: bool,
    ) -> Self {
        let (name, automatic) = match name.filter(|name| !name.is_empty()) {
            Some(name) => (name.to_owned(), !named_by_hand),
            None => (
                types
                    .display_name(block_type)
                    .map(str::to_owned)
                    .unwrap_or_else(|| "Untitled".to_owned()),
                true,
            ),
        };
        Self {
            block_type,
            icon: types.icon(block_type),
            name,
            automatic,
            reach: Reach::Open,
            deleted: false,
        }
    }

    pub fn reached(mut self, reach: Reach) -> Self {
        if let Some(label) = reach.label() {
            label.clone_into(&mut self.name);
            self.automatic = true;
            self.icon = None;
        }
        self.reach = reach;
        self
    }

    pub fn deleted(mut self, deleted: bool) -> Self {
        self.deleted = deleted;
        self
    }
}
