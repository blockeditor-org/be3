use be_lib_stable_hash::HashMap;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use be_sdk_api::BlockCommand;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::guest as blocks;
use be_sdk_api::blocks::{BlockSubject, BlockValue};
use be_sdk_api::ops::Window;
use be_sdk_api::ops::guest::{Stream, spawn};
use be_sdk_api::{HoldsSecrets, ReplicaFrame};
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use uuid::Uuid;

use crate::host::Host;
use crate::state::Subscription;
use crate::{ShellRequest, graph::GraphCommand};

struct Held {
    content_type: Uuid,
    replica: blocks::Replica,
    /// Whether what it holds may be a secret, as its last frame said, and so what it is sent.
    secrets: Rc<Cell<HoldsSecrets>>,
    window: Rc<Cell<Window>>,
}

#[derive(Default)]
pub(crate) struct Link {
    instance: Option<EditorInstanceId>,
    own: Option<(Uuid, Uuid)>,
    replicas: HashMap<Uuid, Held>,
    watches: BTreeMap<BlockSubject, Subscription>,
    searches: BTreeMap<crate::Search, Subscription>,
    shows: Option<Subscription>,
    /// Whether its editor closes, so what is left goes now, however far past the window.
    closing: bool,
}

/// Hands `value`, what a watch of `subject` answered, to the editor's host.
fn deliver(host: &Host, subject: BlockSubject, value: BlockValue) {
    match (subject, value) {
        (BlockSubject::Blocks(query), BlockValue::Blocks(Ok(listed))) => {
            let listed = listed.into_iter().map(crate::BlockInfo::decode);
            host.set_blocks(query, listed.collect());
        }
        (BlockSubject::Blocks(query), BlockValue::Blocks(Err(error))) => {
            host.fail_blocks(query, error.to_string());
        }
        (BlockSubject::Blocks(query), BlockValue::Waiting) => host.await_blocks(query),
        (BlockSubject::Sizes(query), BlockValue::Sizes(sizes)) => {
            host.set_sizes(query, sizes.unwrap_or_default());
        }
        (
            BlockSubject::History(_)
            | BlockSubject::Head(_)
            | BlockSubject::Artifact(_)
            | BlockSubject::Version
            | BlockSubject::Members,
            value,
        ) => host.answer(subject, value),
        (subject, value) => {
            if cfg!(debug_assertions) {
                panic!("the host answered a watch of {subject:?} with {value:?}");
            }
        }
    }
}

/// Hands every item of `stream` to `deliver` and wakes the editor, until dropped.
fn follow<T: for<'any> be_wasm_schema::Decode<'any> + 'static>(
    host: &Host,
    stream: Stream<T>,
    mut deliver: impl FnMut(&Host, T) + 'static,
) -> Subscription {
    let host = host.clone();
    let task = crate::asked::follow(stream, move |item| {
        deliver(&host, item);
        host.waker.wake();
    });
    Subscription::new(move || task.cancel())
}

/// Closes the watches of what is no longer `wanted` and opens one for each new subject.
fn reconcile<K: Ord + Clone>(
    held: &mut BTreeMap<K, Subscription>,
    wanted: impl IntoIterator<Item = K>,
    open: impl Fn(K) -> Subscription,
) {
    let wanted: BTreeSet<K> = wanted.into_iter().collect();
    held.retain(|key, _| wanted.contains(key));
    for key in wanted {
        held.entry(key.clone()).or_insert_with(|| open(key));
    }
}

impl Link {
    pub(crate) fn connect(&mut self, block: Uuid, block_type: Uuid) {
        self.own = Some((block, block_type));
    }

    fn under<R>(&self, run: impl FnOnce() -> R) -> R {
        under(self.instance, run)
    }

    /// Its editor closes: `exchange` holds nothing back for a window that opens again.
    pub(crate) fn close(&mut self) {
        self.closing = true;
    }

    pub(crate) fn exchange(&mut self, instance: EditorInstanceId, host: &Host) {
        self.instance = Some(instance);
        send_graph(self.instance, host);
        self.watch(host);
        self.send_frames(host);
        for replaced in host.take_replaced_content() {
            self.under(|| {
                blocks::write_content(replaced.block, replaced.content_type, replaced.content)
                    .detach()
            });
        }
        for open in host.take_opens() {
            self.under(|| blocks::open_block(open).detach());
        }
    }

    fn watch(&mut self, host: &Host) {
        if let Some(watched) = host.take_content_watch() {
            let own = self.own.map(|(block, _)| block);
            self.replicas.retain(|block, held| {
                Some(*block) == own
                    || watched.iter().any(|(kept, content_type)| {
                        kept == block && *content_type == held.content_type
                    })
            });
            for (block, content_type) in watched {
                self.hold(host, block, content_type);
            }
        }
        if let Some(wanted) = host.take_block_subjects() {
            let parent = self.instance;
            reconcile(&mut self.watches, wanted, |subject| {
                let values = under(parent, || blocks::watch(subject));
                follow(host, values, move |host, value| {
                    deliver(host, subject, value)
                })
            });
        }
        if let Some(wanted) = host.take_search_watch() {
            let parent = self.instance;
            reconcile(&mut self.searches, wanted, |search| {
                let found = under(parent, || {
                    blocks::search(
                        search.text.clone(),
                        search.within,
                        search.types.clone(),
                        search.most,
                    )
                });
                follow(host, found, move |host, results| {
                    host.set_search(search.clone(), results);
                })
            });
        }
        if self.shows.is_none() && host.wants_shows() {
            let requests = self.under(blocks::show_requests);
            self.shows = Some(follow(host, requests, |host, requests: Vec<_>| {
                for request in requests {
                    host.request(ShellRequest::Show(request));
                }
            }));
        }
    }

    fn hold(&mut self, host: &Host, block: Uuid, content_type: Uuid) {
        if self
            .replicas
            .get(&block)
            .is_some_and(|held| held.content_type == content_type)
        {
            return;
        }
        let parent = self.instance;
        let replica = under(parent, || blocks::Replica::new(block, content_type));
        let mut frames = replica.frames();
        let secrets = Rc::new(Cell::new(HoldsSecrets(false)));
        let heard = Rc::clone(&secrets);
        let host = host.clone();
        let shown = (self.own.map(|(own, _)| own) != Some(block)).then_some(block);
        spawn(async move {
            while let Some(frame) = frames.recv().await {
                heard.set(frame.secrets);
                if let Some(message) = ToEditor::decode(&frame.bytes)
                    && host.receive_from_replica(shown, message)
                {
                    host.waker.wake();
                }
            }
        });
        self.replicas.insert(
            block,
            Held {
                content_type,
                replica,
                secrets,
                window: Rc::default(),
            },
        );
    }

    fn send(
        &mut self,
        host: &Host,
        block: Option<Uuid>,
        message: FromEditor,
    ) -> Option<FromEditor> {
        let target = match (block, self.own) {
            (Some(block), _) => block,
            (None, Some((own, _))) => own,
            (None, None) => return None,
        };
        if let Some((own, block_type)) = self.own
            && own == target
        {
            self.hold(host, own, block_type);
        }
        let held = self.replicas.get(&target)?;
        if !self.closing && !held.window.get().open() {
            return Some(message);
        }
        let frame = message.encode();
        let bytes = frame.len();
        let mut window = held.window.get();
        window.take(bytes);
        held.window.set(window);
        let accepted = held.replica.send(ReplicaFrame {
            bytes: frame.into(),
            secrets: held.secrets.get(),
        });
        let room = Rc::downgrade(&held.window);
        let waker = host.waker.clone();
        spawn(async move {
            let _ = accepted.await;
            let Some(room) = room.upgrade() else {
                return;
            };
            let mut window = room.get();
            let was_open = window.open();
            window.grant(1, bytes as u64);
            room.set(window);
            if !was_open && window.open() {
                waker.wake();
            }
        });
        None
    }

    fn send_frames(&mut self, host: &Host) {
        host.take_outgoing(|block, message| self.send(host, block, message));
    }
}

/// Sends the graph changes `host` holds, before any later call: a host call sends them first
/// (`Host::ask`), so the host hears of a block made before a call about it.
pub(crate) fn send_graph(instance: Option<EditorInstanceId>, host: &Host) {
    for command in host.take_graph_commands() {
        let made = match command {
            GraphCommand::Create {
                id,
                block_type,
                parent,
                defined,
                content,
                owner_only,
            } => under(instance, || {
                blocks::create_block(id, block_type, parent, defined, content, owner_only)
            }),
            GraphCommand::CreateOfFile {
                id,
                parent,
                name,
                stored,
            } => under(instance, || {
                blocks::create_block_of_file(id, parent, name, stored)
            }),
            GraphCommand::SetParent { id, parent } => {
                act(instance, id, BlockCommand::SetParent(parent));
                continue;
            }
            GraphCommand::Define {
                id,
                change,
                key,
                value,
            } => {
                let defined = under(instance, || {
                    blocks::act(id, BlockCommand::Define { change, key, value })
                });
                let host = host.clone();
                spawn(async move {
                    if defined.await.is_err() {
                        host.definition_refused(id);
                        host.waker.wake();
                    }
                });
                continue;
            }
            GraphCommand::Act { id, command } => {
                act(instance, id, command);
                continue;
            }
        };
        if let Some(instance) = instance {
            crate::asked::made(instance, made.op());
        }
        made.detach();
    }
}

fn act(instance: Option<EditorInstanceId>, block: Uuid, command: BlockCommand) {
    under(instance, || blocks::act(block, command).detach());
}

fn under<R>(instance: Option<EditorInstanceId>, run: impl FnOnce() -> R) -> R {
    crate::asked::asking(instance, run)
}

#[cfg(test)]
mod tests;
