use be_block_content::be_block_model::{Document, Edit};
use be_block_content::{BlockContent, Layered, Layers, LiveEdit, Root, SettingsLayer, layered};
use uuid::Uuid;

use be_host_base::host_state::{HostStateError, HostStateStore};

pub(crate) trait LocalSettings: Root + Clone + Default + PartialEq {
    fn load(store: &HostStateStore) -> Result<Option<Vec<u8>>, HostStateError>;

    fn save(store: &HostStateStore, content: &[u8]) -> Result<(), HostStateError>;

    fn apply(&self) -> bool;
}

/// Where the layers' blocks are read and written: the host's block stack (`Stack`), or a
/// test's blocks.
pub(crate) trait LayerBlocks {
    /// Holds `block`, of `content_type`, so the stack reads it.
    fn hold(&mut self, block: Uuid, content_type: Uuid);
    /// `block`'s content as the stack last read it: none until it is loaded.
    fn content(&self, block: Uuid) -> Option<be_host_stack::Content>;
    /// Sends `block` `operation`, an operation of its type.
    fn operate(&mut self, block: Uuid, operation: Vec<u8>);
}

/// The host's block stack.
pub(crate) struct Stack;

impl LayerBlocks for Stack {
    fn hold(&mut self, block: Uuid, content_type: Uuid) {
        be_host_stack::hold(block, content_type);
    }

    fn content(&self, block: Uuid) -> Option<be_host_stack::Content> {
        be_host_stack::content(block)
    }

    fn operate(&mut self, block: Uuid, operation: Vec<u8>) {
        be_host_stack::operate(block, operation);
    }
}

pub(crate) struct SettingsSync<R> {
    /// Where the layers' blocks are read and written.
    stack: Box<dyn LayerBlocks>,
    blocks: Layers,
    /// Whether a layer's block changed since its content was read (`heard`).
    due: bool,
    /// The revision of each layer block's content as last read, which the outboxes send at.
    revisions: std::collections::HashMap<Uuid, u64>,
    contents: Option<LayerContents<R>>,
    applied: Option<R>,
    outboxes: [Outbox<R>; 2],
}

/// What the host writes to a layer: the content the write lands on (`base`, as `Landing` gives
/// it), and the content it wants (`wanted`).
/// What changed from the one to the other is carried into whatever the layer holds each time
/// it is applied or sent (`Document::merged_toward`), so a setting written to the layer while
/// the write was on its way stays.
#[derive(Clone)]
pub(crate) struct LayerWrite<R> {
    pub(crate) base: R,
    pub(crate) wanted: R,
}

impl<R: Root + Clone> LayerWrite<R> {
    /// The write that makes `base` into `edit` applied to it.
    pub(crate) fn editing(base: &R, edit: &Edit) -> Self {
        let mut document = Document::new(base);
        document.apply(edit);
        Self {
            base: base.clone(),
            wanted: document.root(),
        }
    }

    /// The edit it makes of `live`, what the layer holds now, or why it cannot: it changes
    /// something `live` no longer holds.
    pub(crate) fn edit_over(&self, live: &R) -> Result<Edit, String> {
        let live = Document::new(live);
        let merged = Document::merged_toward(
            &Document::new(&self.base),
            &live,
            &Document::new(&self.wanted),
        )?;
        Ok(Edit(live.changes_to(&merged)))
    }
}

/// The content each write the host makes lands on (`SettingsSync::commit`): a layer's content,
/// or the other layer's while only that one is read, or, while neither is, the settings
/// applied; each write made through it lands on what the ones before left.
pub(crate) struct Landing<R> {
    contents: Option<LayerContents<R>>,
    applied: R,
}

impl<R: Root + Clone + Default + Layered> Landing<R> {
    /// The layer a write asked of `layer` lands on, and the content there.
    pub(crate) fn own(&self, layer: SettingsLayer) -> (SettingsLayer, R) {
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
    pub(crate) fn write(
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

    /// What writes land on with `contents` read, as `SettingsSync::landing` gives it.
    #[cfg(test)]
    pub(crate) fn of(contents: LayerContents<R>) -> Self {
        Self {
            contents: Some(contents),
            applied: R::default(),
        }
    }

    /// Which layer holds a setting kept on this device, read from this device's layer.
    pub(crate) fn this_device(&self) -> R {
        self.contents
            .as_ref()
            .map(|contents| contents.own(SettingsLayer::ThisDevice))
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LayerContents<R> {
    pub(crate) every_device: Option<R>,
    pub(crate) this_device: Option<R>,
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

    pub(crate) fn own(&self, layer: SettingsLayer) -> R {
        match layer {
            SettingsLayer::EveryDevice => self.every_device.clone(),
            SettingsLayer::ThisDevice => self.this_device.clone(),
        }
        .unwrap_or_default()
    }

    pub(crate) fn set(&mut self, layer: SettingsLayer, content: R) {
        *self.get_mut(layer) = Some(content);
    }

    fn target(&self, layer: SettingsLayer) -> Option<SettingsLayer> {
        let other = match layer {
            SettingsLayer::EveryDevice => SettingsLayer::ThisDevice,
            SettingsLayer::ThisDevice => SettingsLayer::EveryDevice,
        };
        [layer, other].into_iter().find(|layer| match layer {
            SettingsLayer::EveryDevice => self.every_device.is_some(),
            SettingsLayer::ThisDevice => self.this_device.is_some(),
        })
    }

    fn layered(&self) -> R {
        layered(
            self.every_device
                .iter()
                .chain(self.this_device.iter())
                .cloned(),
        )
    }
}

fn slot(layer: SettingsLayer) -> usize {
    match layer {
        SettingsLayer::EveryDevice => 0,
        SettingsLayer::ThisDevice => 1,
    }
}

const LAYERS: [SettingsLayer; 2] = [SettingsLayer::EveryDevice, SettingsLayer::ThisDevice];

/// A layer's writes on their way to its block.
struct Outbox<R> {
    /// Written by the host and not yet sent, until its block is read.
    unwritten: Vec<LayerWrite<R>>,
    /// Sent, until the block is read holding them.
    sent: Vec<LayerWrite<R>>,
    /// The revision of the block's content they were sent at.
    sent_at: Option<u64>,
    /// What the block holds as last read, with what was sent since: what the next writes are
    /// sent over, so each sends what it changes of it. None until the block is read.
    held: Option<R>,
}

impl<R> Default for Outbox<R> {
    fn default() -> Self {
        Self {
            unwritten: Vec::new(),
            sent: Vec::new(),
            sent_at: None,
            held: None,
        }
    }
}

impl<R: LocalSettings + Layered> Outbox<R> {
    fn queue(&mut self, edit: LayerWrite<R>) {
        self.unwritten.push(edit);
    }

    /// Sends the writes not sent yet over what the block holds, at its content's `revision`:
    /// the edits they make of it. Nothing until the block is read.
    fn send(&mut self, revision: u64) -> Vec<Edit> {
        let Some(held) = &self.held else {
            return Vec::new();
        };
        if self.unwritten.is_empty() {
            return Vec::new();
        }
        let mut edits = std::mem::take(&mut self.unwritten);
        let (held, made) = made(held, &mut edits);
        self.held = Some(held);
        self.sent.extend(edits);
        self.sent_at = Some(revision);
        made
    }

    /// Takes in the block's `content` read at `revision`: it with what was sent and is not held
    /// yet, and what is sent again for that, which a new revision that does not hold it needs.
    fn overlay(&mut self, revision: u64, content: R) -> (R, Vec<Edit>) {
        if self.sent.is_empty() {
            self.held = Some(content.clone());
            return (content, Vec::new());
        }
        let (overlaid, made) = made(&content, &mut self.sent);
        if overlaid == content {
            self.sent.clear();
            self.sent_at = None;
            self.held = Some(content.clone());
            return (content, Vec::new());
        }
        let resend = match self.sent_at == Some(revision) {
            true => Vec::new(),
            false => {
                self.sent_at = Some(revision);
                made
            }
        };
        self.held = Some(overlaid.clone());
        (overlaid, resend)
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Applies `writes` in turn over `own`, each over what the ones before it left: the content
/// they make, and their edits. One refused (it changes something `own` no longer holds) is
/// reported and left out of `writes`, so it is reported once.
fn made<R: Root + Clone + Layered>(own: &R, writes: &mut Vec<LayerWrite<R>>) -> (R, Vec<Edit>) {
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

impl<R> Default for SettingsSync<R> {
    fn default() -> Self {
        Self {
            stack: Box::new(Stack),
            blocks: Layers::default(),
            due: true,
            revisions: std::collections::HashMap::new(),
            contents: None,
            applied: None,
            outboxes: [Outbox::default(), Outbox::default()],
        }
    }
}

impl<R: LocalSettings + Layered> SettingsSync<R> {
    pub(crate) fn boot(&mut self, store: &HostStateStore) {
        let name = <R as Layered>::NAME;
        match R::load(store) {
            Ok(Some(content)) => match Document::<R>::decode(&content) {
                Ok(content) => {
                    let settings = content.root();
                    settings.apply();
                    self.applied = Some(settings);
                }
                Err(error) => {
                    eprintln!("be-host: the saved {name} settings are unreadable: {error}")
                }
            },
            Ok(None) => {}
            Err(error) => eprintln!("be-host: the saved {name} settings were not read: {error}"),
        }
    }

    pub(crate) fn applied(&self) -> Option<&R> {
        self.applied.as_ref()
    }

    pub(crate) fn set_layers(&mut self, layers: Layers) {
        if self.blocks == layers {
            return;
        }
        for layer in LAYERS {
            if self.blocks.block(layer) != layers.block(layer) {
                self.outboxes[slot(layer)].clear();
            }
        }
        self.blocks = layers;
        self.due = true;
        self.revisions.clear();
        self.contents = None;
    }

    #[cfg(test)]
    pub(crate) fn layers(&self) -> LayerContents<R> {
        self.contents.clone().unwrap_or_default()
    }

    /// What the next writes land on, which they are made of (`Landing::write`).
    pub(crate) fn landing(&self) -> Landing<R> {
        Landing {
            contents: self.contents.clone(),
            applied: self.applied.clone().unwrap_or_default(),
        }
    }

    /// Notes what the host stack changed: a layer block that changed is read again at the next
    /// `sync`.
    pub(crate) fn heard(&mut self, changes: &be_host_stack::Changes) {
        if changes.every_block {
            // The stack started or stopped: revisions count again from one, so what was sent
            // is sent again unless the content the stack opens holds it.
            for outbox in &mut self.outboxes {
                outbox.sent_at = None;
            }
            self.revisions.clear();
        }
        if LAYERS
            .into_iter()
            .filter_map(|layer| self.blocks.block(layer))
            .any(|block| changes.block(block))
        {
            self.due = true;
        }
    }

    pub(crate) fn sync(&mut self, store: &HostStateStore) {
        let blocks = self.blocks;
        if blocks.top().is_none() {
            return;
        }
        let mut read = Vec::with_capacity(2);
        if std::mem::take(&mut self.due) {
            for layer in LAYERS {
                let Some(block) = blocks.block(layer) else {
                    continue;
                };
                self.stack.hold(block, R::CONTENT_TYPE);
                // One not loaded yet, or let go (the stack stopped), is read when it arrives,
                // which the stack tells of. Its revisions count again from one then, so nothing
                // is sent at the one read before.
                let Some(content) = self.stack.content(block) else {
                    self.revisions.remove(&block);
                    return;
                };
                read.push((layer, block, content));
            }
            for (_, block, content) in &read {
                self.revisions.insert(*block, content.revision);
            }
        }
        // What was read is taken in before anything is sent, so the writes go over it.
        let mut decoded = Vec::with_capacity(read.len());
        for (layer, block, content) in &read {
            let Ok(document) = Document::<R>::decode(content.bytes()) else {
                return;
            };
            let (_, resend) = self.outboxes[slot(*layer)].overlay(content.revision, document.root());
            self.write(*block, resend);
            decoded.push(*layer);
        }
        for layer in LAYERS {
            let Some(block) = blocks.block(layer) else {
                continue;
            };
            let Some(&revision) = self.revisions.get(&block) else {
                return;
            };
            let sent = self.outboxes[slot(layer)].send(revision);
            self.write(block, sent);
        }
        if decoded.is_empty() {
            return;
        }
        // Each layer read anew as its block will hold it, with every write sent.
        let mut contents = LayerContents::default();
        for layer in decoded {
            contents.set(
                layer,
                self.outboxes[slot(layer)].held.clone().unwrap_or_default(),
            );
        }
        let settings = contents.layered();
        self.contents = Some(contents);
        self.receive(store, settings);
    }

    fn receive(&mut self, store: &HostStateStore, settings: R) {
        if self.applied.as_ref() == Some(&settings) {
            return;
        }
        if settings.apply() {
            self.save(store, &settings);
        }
        self.applied = Some(settings);
    }

    pub(crate) fn commit(
        &mut self,
        store: &HostStateStore,
        edits: Vec<(SettingsLayer, LayerWrite<R>)>,
    ) {
        let mut contents = self.contents.clone().unwrap_or_default();
        let mut applied = self.applied.clone().unwrap_or_default();
        let mut written = false;
        for (layer, edit) in edits {
            match contents.target(layer) {
                Some(target) => {
                    let mut kept = vec![edit];
                    let (content, _) = made(&contents.own(target), &mut kept);
                    contents.set(target, content);
                    if let Some(edit) = kept.pop() {
                        self.outboxes[slot(target)].queue(edit);
                        written = true;
                    }
                }
                None => {
                    let mut kept = vec![edit];
                    (applied, _) = made(&applied, &mut kept);
                    if let Some(edit) = kept.pop() {
                        self.outboxes[slot(layer)].queue(edit);
                    }
                }
            }
        }
        let settings = match written {
            true => contents.layered(),
            false => applied,
        };
        if self.contents.is_some() {
            self.contents = Some(contents);
        }
        self.save(store, &settings);
        self.applied = Some(settings);
        for layer in LAYERS {
            if let Some(block) = self.blocks.block(layer)
                && let Some(&revision) = self.revisions.get(&block)
            {
                let sent = self.outboxes[slot(layer)].send(revision);
                self.write(block, sent);
            }
        }
    }

    fn write(&mut self, block: Uuid, edits: Vec<Edit>) {
        for edit in edits {
            self.stack
                .operate(block, Document::<R>::encode_operation(&edit));
        }
    }

    fn save(&self, store: &HostStateStore, settings: &R) {
        if let Err(error) = R::save(store, &Document::new(settings).encode()) {
            eprintln!(
                "be-host: the {} settings were not saved on this device: {error}",
                <R as Layered>::NAME
            );
        }
    }
}

#[cfg(test)]
mod tests;
