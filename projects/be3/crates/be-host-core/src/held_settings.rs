//! The settings the device itself takes, as the block stack holds them
//! (projects/be3/guides/blocks/workspaces.md, "Settings for the device itself"): the blocks of
//! each layer held and read, layered, and the device's writes kept until the blocks hold them.

use std::collections::HashMap;

use be_block_content::be_block_model::{Document, Edit, ObjectId};
use be_block_content::{BlockContent, Layered, Layers, LiveEdit, Root, SettingsLayer, layered};
use uuid::Uuid;

/// A kind of settings the device itself takes, which the stack holds a block of per layer. It
/// holds no nested objects (no list of objects): a write is carried from one copy of the
/// content into another (`LayerWrite::edit_over`), each made afresh, whose nested objects would
/// have ids of their own, so an edit naming one would miss.
pub trait Kind: Root + Clone + Default + PartialEq + Layered {}

impl<R: Root + Clone + Default + PartialEq + Layered> Kind for R {}

/// Where the layers' blocks are read and written: the host's block stack (`Stack`), or a
/// test's blocks.
pub trait LayerBlocks {
    /// Holds `block`, of `content_type`, so the stack reads it.
    fn hold(&mut self, block: Uuid, content_type: Uuid);
    /// `block`'s content as the stack last read it: none until it is loaded.
    fn content(&self, block: Uuid) -> Option<be_host_stack::Content>;
    /// Sends `block` `operation`, an operation of its type.
    fn operate(&mut self, block: Uuid, operation: Vec<u8>);
}

/// The host's block stack.
pub struct Stack;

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

/// A kind of settings as the stack holds it: the blocks of its layers, what they were last read
/// as, and the writes to each until its block holds them.
pub struct HeldSettings<R> {
    /// Where the layers' blocks are read and written.
    stack: Box<dyn LayerBlocks>,
    blocks: Layers,
    /// Whether a layer's block changed since its content was read (`heard`).
    due: bool,
    /// The revision of each layer block's content as last read, which the outboxes send at.
    revisions: HashMap<Uuid, u64>,
    contents: Option<LayerContents<R>>,
    /// Whether `contents` changed since `take_changed`.
    changed: bool,
    outboxes: [Outbox<R>; 2],
    /// Whether a layer's block was found not to decode, which was said once (`sync`).
    unreadable: bool,
}

impl<R> Default for HeldSettings<R> {
    /// Held in the host's block stack.
    fn default() -> Self {
        Self::over(Stack)
    }
}

impl<R> HeldSettings<R> {
    /// Held in `blocks`: the host's block stack (`default`), or a test's.
    pub fn over(blocks: impl LayerBlocks + 'static) -> Self {
        Self {
            stack: Box::new(blocks),
            blocks: Layers::default(),
            due: true,
            revisions: HashMap::new(),
            contents: None,
            changed: true,
            outboxes: [Outbox::default(), Outbox::default()],
            unreadable: false,
        }
    }
}

impl<R: Kind> HeldSettings<R> {
    /// Holds the blocks of `layers`, a layer's writes on their way let go of where it had a block
    /// and that changed; they are read at the next `sync`. A layer that had none keeps the
    /// writes made for it, which its new block is sent once read. With no layer's block there
    /// is none to read: the settings are the defaults, with what is written since.
    pub fn set_layers(&mut self, layers: Layers) {
        let none = layers.top().is_none();
        if self.blocks == layers && (!none || self.contents.is_some()) {
            return;
        }
        for layer in LAYERS {
            if self.blocks.block(layer).is_some() && self.blocks.block(layer) != layers.block(layer)
            {
                self.outboxes[slot(layer)].clear();
            }
        }
        self.blocks = layers;
        self.due = true;
        self.revisions.clear();
        self.contents = none.then(LayerContents::default);
        self.changed = true;
    }

    /// Whether what `read` answers changed since this was last asked.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Whether a write waits for a block of this device's layer, which the settings name none
    /// of: it is this device's own, so it lands on no other.
    pub fn lacks_this_device(&self) -> bool {
        self.blocks.this_device.is_none()
            && self.blocks.top().is_some()
            && !self.outboxes[slot(SettingsLayer::ThisDevice)]
                .unwritten
                .is_empty()
    }

    /// Each layer's content as last read, with the writes made since: none until every layer's
    /// block is read.
    pub fn read(&self) -> Option<&LayerContents<R>> {
        self.contents.as_ref()
    }

    /// Notes what the host stack changed: a layer block that changed is read again at the next
    /// `sync`.
    pub fn heard(&mut self, changes: &be_host_stack::Changes) {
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

    /// Reads the layers' blocks where they changed and sends each layer the writes its block
    /// does not hold yet: the layered settings, once read anew.
    pub fn sync(&mut self) -> Option<R> {
        let blocks = self.blocks;
        blocks.top()?;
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
                    return None;
                };
                // A block of another type, named by mistake, is never read, so it is sent
                // nothing of this kind's.
                if content.content_type != R::CONTENT_TYPE {
                    self.revisions.remove(&block);
                    return None;
                }
                // One that does not decode leaves every layer unread, to be read again, and says
                // why once.
                let document = match Document::<R>::decode(content.bytes()) {
                    Ok(document) => document,
                    Err(error) => {
                        self.due = true;
                        if !std::mem::replace(&mut self.unreadable, true) {
                            be_host_base::notices::report(format!(
                                "The {} settings stay unread: a layer's block does not decode: {error}",
                                <R as Layered>::NAME
                            ));
                        }
                        return None;
                    }
                };
                self.outboxes[slot(layer)].locked = document.is_locked(ObjectId::ROOT);
                read.push((layer, block, content.revision, document));
            }
            for (_, block, revision, _) in &read {
                self.revisions.insert(*block, *revision);
            }
            self.unreadable = false;
        }
        // Writes for every device made before the layers were read land on this device's where it
        // alone has a block, as later ones do (`LayerContents::target`). This device's own wait
        // for its block (`lacks_this_device`).
        if blocks.every_device.is_none() {
            let every_device = slot(SettingsLayer::EveryDevice);
            let moved = std::mem::take(&mut self.outboxes[every_device].unwritten);
            self.outboxes[slot(SettingsLayer::ThisDevice)]
                .unwritten
                .extend(moved);
        }
        for outbox in &mut self.outboxes {
            outbox.drop_refused();
        }
        // What was read is taken in before anything is sent, so the writes go over it.
        let mut decoded = Vec::with_capacity(read.len());
        for (layer, block, revision, content) in read {
            let (_, resend) = self.outboxes[slot(layer)].overlay(revision, content);
            self.send(block, resend);
            decoded.push(layer);
        }
        for layer in LAYERS {
            let Some(block) = blocks.block(layer) else {
                continue;
            };
            let &revision = self.revisions.get(&block)?;
            let sent = self.outboxes[slot(layer)].send(revision);
            self.send(block, sent);
        }
        if decoded.is_empty() {
            return None;
        }
        // Each layer read anew as its block will hold it, with every write sent.
        let mut contents = LayerContents::default();
        for layer in decoded {
            contents.set(
                layer,
                self.outboxes[slot(layer)]
                    .held
                    .as_ref()
                    .map(Document::root)
                    .unwrap_or_default(),
            );
        }
        if self.lacks_this_device()
            && let Some(write) = self.outboxes[slot(SettingsLayer::ThisDevice)]
                .unwritten
                .last()
        {
            contents.set(SettingsLayer::ThisDevice, write.wanted.clone());
        }
        let settings = contents.layered();
        self.contents = Some(contents);
        self.changed = true;
        Some(settings)
    }

    /// Writes `edit`, made of what it lands on, to `layer`: one for every device lands on this
    /// device's while only that one has a block, and one for a layer whose block is not read yet
    /// waits for it. Refused where that layer is `locked`, which the person is told of.
    pub fn write(&mut self, layer: SettingsLayer, edit: impl FnOnce(&R) -> Edit) {
        self.put(layer, edit, true);
    }

    /// `write` of what the host itself keeps, not asked for by the person, who is not told if it
    /// is refused.
    pub fn keep(&mut self, layer: SettingsLayer, edit: impl FnOnce(&R) -> Edit) {
        self.put(layer, edit, false);
    }

    fn put(&mut self, layer: SettingsLayer, edit: impl FnOnce(&R) -> Edit, asked: bool) {
        self.changed = true;
        let read = self
            .contents
            .as_mut()
            .and_then(|contents| Some((contents.target(layer)?, contents)));
        let layer = match read {
            Some((target, _)) if self.outboxes[slot(target)].locked => {
                if asked {
                    refuse::<R>();
                }
                return;
            }
            Some((target, contents)) => {
                let own = contents.own(target);
                let write = LayerWrite::editing(&own, edit(&own), asked);
                contents.set(target, write.wanted.clone());
                self.outboxes[slot(target)].queue(write);
                target
            }
            None => {
                let outbox = &mut self.outboxes[slot(layer)];
                let own = outbox
                    .unwritten
                    .last()
                    .map(|write| write.wanted.clone())
                    .unwrap_or_default();
                let write = LayerWrite::editing(&own, edit(&own), asked);
                if let Some(contents) = &mut self.contents {
                    contents.set(layer, write.wanted.clone());
                }
                outbox.queue(write);
                layer
            }
        };
        if let Some(block) = self.blocks.block(layer)
            && let Some(&revision) = self.revisions.get(&block)
        {
            let sent = self.outboxes[slot(layer)].send(revision);
            self.send(block, sent);
        }
    }

    /// What this device's layer holds, which says which layer a setting is kept in
    /// (`Setting::layer`).
    pub fn this_device(&self) -> R {
        self.contents
            .as_ref()
            .map(|contents| contents.own(SettingsLayer::ThisDevice))
            .unwrap_or_default()
    }

    fn send(&mut self, block: Uuid, edits: Vec<Edit>) {
        for edit in edits {
            self.stack
                .operate(block, Document::<R>::encode_operation(&edit));
        }
    }
}

fn slot(layer: SettingsLayer) -> usize {
    match layer {
        SettingsLayer::EveryDevice => 0,
        SettingsLayer::ThisDevice => 1,
    }
}

/// Says that a write was not made, as its layer is `Outbox::locked`.
fn refuse<R: Layered>() {
    be_host_base::notices::refuse(be_block_content::settings_changed_by_newer::<R>());
}

/// What is written to a layer: the content the write lands on (`base`), and the content it wants
/// (`wanted`).
/// What changed from the one to the other is carried into whatever the layer holds each time
/// it is applied or sent (`Document::merged_toward`), so a setting written to the layer while
/// the write was on its way stays.
#[derive(Clone)]
struct LayerWrite<R> {
    base: R,
    wanted: R,
    /// What makes the one into the other.
    edit: Edit,
    /// Whether the person asked for it (`HeldSettings::write`).
    asked: bool,
}

impl<R: Root + Clone> LayerWrite<R> {
    /// The write that makes `base` into `edit` applied to it.
    fn editing(base: &R, edit: Edit, asked: bool) -> Self {
        let mut document = Document::new(base);
        document.apply(&edit);
        Self {
            base: base.clone(),
            wanted: document.root(),
            edit,
            asked,
        }
    }

    /// The edit it makes of `live`, what the layer holds now, or why it cannot: it changes
    /// something `live` no longer holds.
    fn edit_over(&self, live: &Document<R>) -> Result<Edit, String> {
        let merged = Document::merged_toward(
            &Document::new(&self.base),
            live,
            &Document::new(&self.wanted),
        )?;
        let mut edit = Edit(live.changes_to(&merged));
        let mut made = live.clone();
        made.apply(&edit);
        // A damaged setting reads as its default, so one set to that differs in nothing.
        let left = self.edit.0.iter().filter(|change| made.writes_over(change));
        edit.0.extend(left.cloned());
        Ok(edit)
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
    fn set(&mut self, layer: SettingsLayer, content: R) {
        *self.get_mut(layer) = Some(content);
    }

    /// The layer a write asked of `layer` lands on: it, or this device's for every device's while
    /// only that one is read; none while neither is. This device's own never lands on every
    /// device's.
    fn target(&self, layer: SettingsLayer) -> Option<SettingsLayer> {
        match (layer, &self.every_device, &self.this_device) {
            (_, None, None) => None,
            (SettingsLayer::EveryDevice, Some(_), _) => Some(SettingsLayer::EveryDevice),
            _ => Some(SettingsLayer::ThisDevice),
        }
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

/// Both layers, every device's first.
const LAYERS: [SettingsLayer; 2] = [SettingsLayer::EveryDevice, SettingsLayer::ThisDevice];

/// Applies `writes` in turn over `own`, each over what the ones before it left: the content
/// they make, and their edits. One refused (it changes something `own` no longer holds) is
/// reported and left out of `writes`, so it is reported once.
fn made<R: Root + Clone + Layered>(
    own: &Document<R>,
    writes: &mut Vec<LayerWrite<R>>,
) -> (Document<R>, Vec<Edit>) {
    let mut document = own.clone();
    let mut made = Vec::with_capacity(writes.len());
    writes.retain(|write| match write.edit_over(&document) {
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
    (document, made)
}

/// A layer's writes on their way to its block.
struct Outbox<R> {
    /// Written and not yet sent, until its block is read.
    unwritten: Vec<LayerWrite<R>>,
    /// Sent, until the block is read holding them.
    sent: Vec<LayerWrite<R>>,
    /// The revision of the block's content they were sent at.
    sent_at: Option<u64>,
    /// What the block holds as last read, with what was sent since: what the next writes are
    /// sent over, so each sends what it changes of it. None until the block is read.
    held: Option<Document<R>>,
    /// Whether the block, as last read, holds at its root what only a newer build reads, so that
    /// no write to it is made.
    locked: bool,
}

impl<R> Default for Outbox<R> {
    fn default() -> Self {
        Self {
            unwritten: Vec::new(),
            sent: Vec::new(),
            sent_at: None,
            held: None,
            locked: false,
        }
    }
}

impl<R: Kind> Outbox<R> {
    /// Drops what waits for a `locked` block, which would never hold it, and says so of what the
    /// person asked for.
    fn drop_refused(&mut self) {
        if self.locked {
            let dropped = self.unwritten.drain(..).chain(self.sent.drain(..));
            if dropped.fold(false, |any, write| any | write.asked) {
                refuse::<R>();
            }
            self.sent_at = None;
        }
    }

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
    fn overlay(&mut self, revision: u64, content: Document<R>) -> (Document<R>, Vec<Edit>) {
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

#[cfg(test)]
mod tests;
