//! The settings a host applies itself, as the block stack holds them (projects/be3/guides/blocks/workspaces.md,
//! "Settings the host applies itself"): the blocks of each layer held and read, layered, and
//! the host's writes kept until the blocks hold them. The host applies what this reads and
//! keeps the last of it on the device (be-host's `SettingsSync`).

use std::collections::HashMap;

use be_block_content::be_block_model::{Document, Edit};
use be_block_content::{BlockContent, Layered, Layers, LiveEdit, SettingsLayer};
use be_host_settings::{Kind, LAYERS, LayerContents, LayerWrite, Landing, made, other};
use uuid::Uuid;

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
/// as, and the host's writes to each until its block holds them.
pub struct HeldSettings<R> {
    /// Where the layers' blocks are read and written.
    stack: Box<dyn LayerBlocks>,
    blocks: Layers,
    /// Whether a layer's block changed since its content was read (`heard`).
    due: bool,
    /// The revision of each layer block's content as last read, which the outboxes send at.
    revisions: HashMap<Uuid, u64>,
    contents: Option<LayerContents<R>>,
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
            outboxes: [Outbox::default(), Outbox::default()],
            unreadable: false,
        }
    }
}

impl<R: Kind> HeldSettings<R> {
    /// Holds the blocks of `layers`, a layer's writes on their way let go of where it had a block
    /// and that changed; they are read at the next `sync`. A layer that had none keeps the
    /// writes made for it, which its new block is sent once read.
    pub fn set_layers(&mut self, layers: Layers) {
        if self.blocks == layers {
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
        self.contents = None;
    }

    /// Each layer's content as last read, with the writes made since.
    pub fn layers(&self) -> LayerContents<R> {
        self.contents.clone().unwrap_or_default()
    }

    /// Each layer's content as last read, with the writes made since: none until every layer's
    /// block is read.
    pub fn read(&self) -> Option<&LayerContents<R>> {
        self.contents.as_ref()
    }

    /// What the next writes land on, which they are made of (`Landing::write`): `applied`, the
    /// settings the host applies, while no layer is read.
    pub fn landing(&self, applied: Option<&R>) -> Landing<R> {
        Landing::new(self.contents.clone(), applied.cloned().unwrap_or_default())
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
                read.push((layer, block, content.revision, document.root()));
            }
            for (_, block, revision, _) in &read {
                self.revisions.insert(*block, *revision);
            }
            self.unreadable = false;
        }
        // A layer with no block keeps no writes: those made before the layers were read land
        // on the other, as `Landing` lands a write once they are.
        for layer in LAYERS {
            let other = other(layer);
            if blocks.block(layer).is_none() && blocks.block(other).is_some() {
                let moved = std::mem::take(&mut self.outboxes[slot(layer)].unwritten);
                self.outboxes[slot(other)].unwritten.extend(moved);
            }
        }
        // What was read is taken in before anything is sent, so the writes go over it.
        let mut decoded = Vec::with_capacity(read.len());
        for (layer, block, revision, content) in read {
            let (_, resend) = self.outboxes[slot(layer)].overlay(revision, content);
            self.write(block, resend);
            decoded.push(layer);
        }
        for layer in LAYERS {
            let Some(block) = blocks.block(layer) else {
                continue;
            };
            let &revision = self.revisions.get(&block)?;
            let sent = self.outboxes[slot(layer)].send(revision);
            self.write(block, sent);
        }
        if decoded.is_empty() {
            return None;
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
        Some(settings)
    }

    /// Writes `writes`, each made of what it lands on (`landing`), to the layers they name:
    /// the settings they leave, over `applied` where no layer is read.
    pub fn commit(&mut self, writes: Vec<(SettingsLayer, LayerWrite<R>)>, applied: Option<R>) -> R {
        let mut contents = self.contents.clone().unwrap_or_default();
        let mut applied = applied.unwrap_or_default();
        let mut written = false;
        for (layer, write) in writes {
            match contents.target(layer) {
                Some(target) => {
                    let mut kept = vec![write];
                    let (content, _) = made(&contents.own(target), &mut kept);
                    contents.set(target, content);
                    if let Some(write) = kept.pop() {
                        self.outboxes[slot(target)].queue(write);
                        written = true;
                    }
                }
                None => {
                    let mut kept = vec![write];
                    (applied, _) = made(&applied, &mut kept);
                    if let Some(write) = kept.pop() {
                        self.outboxes[slot(layer)].queue(write);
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
        for layer in LAYERS {
            if let Some(block) = self.blocks.block(layer)
                && let Some(&revision) = self.revisions.get(&block)
            {
                let sent = self.outboxes[slot(layer)].send(revision);
                self.write(block, sent);
            }
        }
        settings
    }

    /// What `content` becomes once the writes still on their way to `layer` land on it: for
    /// tests of what a host writes, which cannot read its blocks.
    #[doc(hidden)]
    pub fn pending_over(&self, layer: SettingsLayer, content: &R) -> R {
        let outbox = &self.outboxes[slot(layer)];
        let mut pending: Vec<_> = outbox
            .sent
            .iter()
            .chain(&outbox.unwritten)
            .cloned()
            .collect();
        made(content, &mut pending).0
    }

    fn write(&mut self, block: Uuid, edits: Vec<Edit>) {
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

impl<R: Kind> Outbox<R> {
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

#[cfg(test)]
mod tests;
