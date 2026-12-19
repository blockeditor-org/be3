//! The settings a host applies itself (projects/be3/guides/blocks/workspaces.md, "Settings the
//! host applies itself"), as the host writes them: each write to a layer and the content it lands
//! on, the layers' contents, and the writes as `be3:stack`'s `write-settings` carries them. The
//! block stack's instance holds the layers' blocks (be-host-core's `HeldSettings`); a host that
//! holds none applies its writes over what it applies (`written`).

use be_block_content::be_block_model::{Document, Edit};
use be_block_content::{BlockContent, Layered, Root, SettingsLayer, layered};

/// A kind of settings the host applies itself, which the stack holds a block of per layer. It
/// holds no nested objects (no list of objects): a write is carried from one copy of the
/// content into another (`LayerWrite::edit_over`), each made afresh, whose nested objects would
/// have ids of their own, so an edit naming one would miss.
pub trait Kind: Root + Clone + Default + PartialEq + Layered {}

impl<R: Root + Clone + Default + PartialEq + Layered> Kind for R {}

/// Writes as `be3:stack`'s `write-settings` carries them: each layer's base and wanted settings
/// as a document's encoding.
pub fn encode_writes<R: Kind>(
    writes: Vec<(SettingsLayer, LayerWrite<R>)>,
) -> Vec<be_wasm_stack_api::SettingsWrite> {
    writes
        .into_iter()
        .map(|(layer, write)| be_wasm_stack_api::SettingsWrite {
            layer: match layer {
                SettingsLayer::EveryDevice => be_wasm_stack_api::SettingsLayer::EveryDevice,
                SettingsLayer::ThisDevice => be_wasm_stack_api::SettingsLayer::ThisDevice,
            },
            base: Document::new(&write.base).encode(),
            wanted: Document::new(&write.wanted).encode(),
        })
        .collect()
}

/// The writes `encode_writes` made, or why not: one whose settings are not `R`'s.
pub fn decode_writes<R: Kind>(
    writes: Vec<be_wasm_stack_api::SettingsWrite>,
) -> Result<Vec<(SettingsLayer, LayerWrite<R>)>, String> {
    let decoded = |bytes: &[u8]| Some(Document::<R>::decode(bytes).ok()?.root());
    writes
        .into_iter()
        .map(|write| {
            let layer = match write.layer {
                be_wasm_stack_api::SettingsLayer::EveryDevice => SettingsLayer::EveryDevice,
                be_wasm_stack_api::SettingsLayer::ThisDevice => SettingsLayer::ThisDevice,
            };
            let base = decoded(&write.base)?;
            let wanted = decoded(&write.wanted)?;
            Some((layer, LayerWrite { base, wanted }))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| format!("a write's settings are not {} settings", R::NAME))
}

/// What the host writes to a layer: the content the write lands on (`base`, as `Landing` gives
/// it), and the content it wants (`wanted`).
/// What changed from the one to the other is carried into whatever the layer holds each time
/// it is applied or sent (`Document::merged_toward`), so a setting written to the layer while
/// the write was on its way stays.
#[derive(Clone)]
pub struct LayerWrite<R> {
    pub base: R,
    pub wanted: R,
}

impl<R: Root + Clone> LayerWrite<R> {
    /// The write that makes `base` into `edit` applied to it.
    pub fn editing(base: &R, edit: &Edit) -> Self {
        let mut document = Document::new(base);
        document.apply(edit);
        Self {
            base: base.clone(),
            wanted: document.root(),
        }
    }

    /// The edit it makes of `live`, what the layer holds now, or why it cannot: it changes
    /// something `live` no longer holds.
    pub fn edit_over(&self, live: &R) -> Result<Edit, String> {
        let live = Document::new(live);
        let merged = Document::merged_toward(
            &Document::new(&self.base),
            &live,
            &Document::new(&self.wanted),
        )?;
        Ok(Edit(live.changes_to(&merged)))
    }
}

/// The content each write the host makes lands on (`HeldSettings::commit`): a layer's content,
/// or the other layer's while only that one is read, or, while neither is, the settings
/// applied; each write made through it lands on what the ones before left.
pub struct Landing<R> {
    contents: Option<LayerContents<R>>,
    applied: R,
}

impl<R: Kind> Landing<R> {
    /// The layer a write asked of `layer` lands on, and the content there.
    pub fn own(&self, layer: SettingsLayer) -> (SettingsLayer, R) {
        match self.contents.as_ref().and_then(|contents| {
            let target = contents.target(layer)?;
            Some((target, contents.own(target)))
        }) {
            Some(landing) => landing,
            None => (layer, self.applied.clone()),
        }
    }

    /// The write of `edit`, made of the content it lands on, asked of `layer`: the layer it
    /// lands on, and the write, which later ones land on top of.
    pub fn write(
        &mut self,
        layer: SettingsLayer,
        edit: impl FnOnce(&R) -> Edit,
    ) -> (SettingsLayer, LayerWrite<R>) {
        let (target, own) = self.own(layer);
        let write = LayerWrite::editing(&own, &edit(&own));
        match self
            .contents
            .as_mut()
            .filter(|contents| contents.target(layer).is_some())
        {
            Some(contents) => contents.set(target, write.wanted.clone()),
            None => self.applied = write.wanted.clone(),
        }
        (target, write)
    }

    /// What writes land on with `contents` read, none while no layer is, and `applied` the
    /// settings the host applies, which they land on then: as `HeldSettings::landing` gives it,
    /// and for tests of what a host writes.
    #[doc(hidden)]
    pub fn new(contents: Option<LayerContents<R>>, applied: R) -> Self {
        Self { contents, applied }
    }

    /// Which layer holds a setting kept on this device, read from this device's layer.
    pub fn this_device(&self) -> R {
        self.contents
            .as_ref()
            .map(|contents| contents.own(SettingsLayer::ThisDevice))
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerContents<R> {
    pub every_device: Option<R>,
    pub this_device: Option<R>,
}

impl<R> Default for LayerContents<R> {
    fn default() -> Self {
        Self {
            every_device: None,
            this_device: None,
        }
    }
}

impl<R: Layered> LayerContents<R> {
    fn get_mut(&mut self, layer: SettingsLayer) -> &mut Option<R> {
        match layer {
            SettingsLayer::EveryDevice => &mut self.every_device,
            SettingsLayer::ThisDevice => &mut self.this_device,
        }
    }

    pub fn own(&self, layer: SettingsLayer) -> R {
        match layer {
            SettingsLayer::EveryDevice => self.every_device.clone(),
            SettingsLayer::ThisDevice => self.this_device.clone(),
        }
        .unwrap_or_default()
    }

    /// Puts `content` in `layer`.
    pub fn set(&mut self, layer: SettingsLayer, content: R) {
        *self.get_mut(layer) = Some(content);
    }

    /// The layer a write asked of `layer` lands on: it, or the other while only that one is
    /// read; none while neither is.
    pub fn target(&self, layer: SettingsLayer) -> Option<SettingsLayer> {
        [layer, other(layer)].into_iter().find(|layer| match layer {
            SettingsLayer::EveryDevice => self.every_device.is_some(),
            SettingsLayer::ThisDevice => self.this_device.is_some(),
        })
    }

    /// The layers' contents layered, this device's over every device's.
    pub fn layered(&self) -> R {
        layered(
            self.every_device
                .iter()
                .chain(self.this_device.iter())
                .cloned(),
        )
    }
}

/// The layer beside `layer`.
pub fn other(layer: SettingsLayer) -> SettingsLayer {
    match layer {
        SettingsLayer::EveryDevice => SettingsLayer::ThisDevice,
        SettingsLayer::ThisDevice => SettingsLayer::EveryDevice,
    }
}

/// Both layers, every device's first.
pub const LAYERS: [SettingsLayer; 2] = [SettingsLayer::EveryDevice, SettingsLayer::ThisDevice];

/// Applies `writes` in turn over `own`, each over what the ones before it left: the content
/// they make, and their edits. One refused (it changes something `own` no longer holds) is
/// reported and left out of `writes`, so it is reported once.
pub fn made<R: Root + Clone + Layered>(own: &R, writes: &mut Vec<LayerWrite<R>>) -> (R, Vec<Edit>) {
    let mut document = Document::new(own);
    let mut made = Vec::with_capacity(writes.len());
    writes.retain(|write| match write.edit_over(&document.root()) {
        Ok(edit) => {
            document.apply(&edit);
            made.push(edit);
            true
        }
        Err(why) => {
            be_host_base::notices::report(format!(
                "A change to the {} settings was not written: {why}",
                <R as Layered>::NAME
            ));
            false
        }
    });
    (document.root(), made)
}

/// What `writes`, each made of what it lands on (`Landing`), leave of `applied` where no layer is
/// read: as a host that holds no layer's block applies them.
pub fn written<R: Kind>(applied: Option<R>, writes: Vec<(SettingsLayer, LayerWrite<R>)>) -> R {
    let mut writes: Vec<_> = writes.into_iter().map(|(_, write)| write).collect();
    made(&applied.unwrap_or_default(), &mut writes).0
}
