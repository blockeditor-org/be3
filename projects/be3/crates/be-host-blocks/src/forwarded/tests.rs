//! An editor the stack's instance serves (`Forwarded` over `InstanceHost`), driven from the
//! app's side of its ops as an app's own calls drive it, on a block stack and server running in
//! the test (be-host-testing's `Harness`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use be_block_content::BlockContent as _;
use be_sdk_api::blocks::guest::{BlockWatch, Replica};
use be_sdk_api::blocks::{BlockSubject, BlockValue};
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::guest::{Executor, Serve, spawn, with_parent};
use be_sdk_type_guest::editor::{FromEditor, ToEditor};

use super::*;
use crate::instance_host::{Hosting, InstanceHost, Raised};
use crate::serving::EditorBlock;

/// Waits until the stack holds `block` counting `expected`.
fn counted(block: Uuid, expected: i64) {
    be_host_stack::wait_until(&format!("counted {expected}"), |shared| {
        let held = shared.blocks.get(&block)?;
        let counter = be_type_example_counter::CounterContent::decode(held.bytes()).ok()?;
        (counter.root().value() == expected).then_some(())
    });
}

/// A counter block with one saved head: the block and that head.
fn saved_counter() -> (Uuid, [u8; 32]) {
    use be_block_content::LiveEdit;
    use be_type_example_counter::{Counter, CounterContent};
    let block = Uuid::new_v4();
    be_host_stack::hold(block, CounterContent::CONTENT_TYPE);
    be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(1)));
    be_host_stack::flush_and_send();
    let head = be_host_stack::wait_until("saved the block", |shared| {
        shared.graph.get(block).and_then(|node| node.head)
    });
    (block, *head.hash().as_bytes())
}

/// The accounts of `members`, in order.
fn accounts(members: Vec<be_sdk_api::BlockMember>) -> Vec<Uuid> {
    let mut accounts: Vec<Uuid> = members
        .into_iter()
        .map(|member| Uuid::from_bytes(member.account))
        .collect();
    accounts.sort();
    accounts
}

mod a_block_is_named_after_its_content_until_someone_names_it;
mod a_listing_the_host_could_not_load_reaches_the_app_as_failed;
mod a_publish_after_a_revoke_lands_on_an_open_block;
mod a_published_value_reaches_an_editor_watching_it_and_an_app_run_again;
mod a_tentative_gesture_is_written_when_it_commits;
mod after_the_first_snapshot_an_editor_is_sent_operations;
mod an_app_run_again_is_sent_its_content_and_blocks_again;
mod an_earlier_replica_of_a_block_resumes_from_a_snapshot;
mod an_editor_can_read_and_edit_a_block_it_watches;
mod an_editor_hears_a_member_go_when_their_access_is_revoked_with_a_publish;
mod an_editor_hears_the_author_go_when_they_are_removed_from_the_organization;
mod an_editor_watching_a_blocks_head_is_sent_its_stored_bytes;
mod an_editor_watching_a_blocks_history_is_told_when_it_changes;
mod an_editor_watching_its_blocks_members_is_told_their_names;
mod an_editor_whose_access_crosses_join_opens_again_as_the_other_kind;
mod closing_an_editor_drops_the_tentative_gesture_it_left_open;
mod closing_an_editor_keeps_the_undo_group_it_left_open;
mod editors_that_go_with_their_app_let_go_of_their_blocks;

thread_local! {
    /// The editor last opened: each is numbered afresh, as the stack's instance numbers them.
    static LAST: Cell<u64> = const { Cell::new(0) };
}

/// An app with one editor open, which the stack's instance serves: what the app sends on the
/// editor's ops reaches `forwarded`, and what that answers reaches the app.
struct Editor {
    /// The editor, as the host numbers it.
    instance: EditorInstanceId,
    forwarded: Forwarded<InstanceHost>,
    app: Executor,
    /// The op the editor was last opened as, which what it asks is made under.
    opened: Rc<Cell<Option<OpId>>>,
    /// Each time the host opened the editor ("open") and closed it ("close"), in order.
    lifecycle: Rc<RefCell<Vec<&'static str>>>,
    /// The replicas the editor made, by block, with what each was sent.
    replicas: BTreeMap<Uuid, (Rc<Replica>, Rc<RefCell<Vec<ToEditor>>>)>,
}

impl Editor {
    /// Opens an editor of `block`, of the type `block_type`.
    fn open(block: Uuid, block_type: Uuid) -> Self {
        Self::open_in(&app(), block, block_type)
    }

    /// Opens an editor of `block` as `open` does, in the app `app`: a new run of an app that
    /// restarted, once the one before was let go of, is opened so too.
    fn open_in(app: &AppManifest, block: Uuid, block_type: Uuid) -> Self {
        let mut forwarded = Forwarded::with_host(
            app,
            InstanceHost::new(
                0,
                Raised::default(),
                Hosting::default(),
                Default::default(),
                Default::default(),
            ),
        );
        let opened = Rc::new(Cell::new(None));
        let lifecycle = Rc::new(RefCell::new(Vec::new()));
        let (started, told) = (Rc::clone(&opened), Rc::clone(&lifecycle));
        // The app: the editor, which the host opens under nothing.
        let app = Executor::new(Box::new(move |_, op| {
            let closed = Rc::clone(&told);
            if op.parent.is_none() {
                started.set(Some(op.op));
                told.borrow_mut().push("open");
            }
            Serve::Resource {
                instance: Rc::new(()),
                on_drop: Box::new(move || {
                    if op.parent.is_none() {
                        closed.borrow_mut().push("close");
                    }
                    Box::pin(async {})
                }),
            }
        }));
        let instance = EditorInstanceId(LAST.with(|last| {
            last.set(last.get() + 1);
            last.get()
        }));
        let frames = forwarded.open(
            instance,
            InstanceRole::Editor(
                Uuid::nil(),
                EditorBlock {
                    id: block,
                    block_type,
                    view_block: None,
                },
            ),
            Uuid::nil(),
            &Arc::new(AppCatalog::default()),
        );
        let mut editor = Self {
            instance,
            forwarded,
            app,
            opened,
            lifecycle,
            replicas: BTreeMap::new(),
        };
        editor.exchange(frames);
        editor.editor();
        editor
    }

    /// Opens another editor of `block` beside it, in the same app: its instance.
    fn open_another(&mut self, block: Uuid, block_type: Uuid) -> EditorInstanceId {
        let instance = EditorInstanceId(LAST.with(|last| {
            last.set(last.get() + 1);
            last.get()
        }));
        let frames = self.forwarded.open(
            instance,
            InstanceRole::Editor(
                Uuid::nil(),
                EditorBlock {
                    id: block,
                    block_type,
                    view_block: None,
                },
            ),
            Uuid::nil(),
            &Arc::new(AppCatalog::default()),
        );
        self.exchange(frames);
        instance
    }

    /// The op the editor was last opened as.
    fn editor(&self) -> OpId {
        self.opened.get().expect("the app was sent the editor")
    }

    /// Each time the host opened and closed the editor since this was last asked.
    fn lifecycle(&mut self) -> Vec<&'static str> {
        self.step();
        std::mem::take(&mut *self.lifecycle.borrow_mut())
    }

    /// Passes frames between the app and the host until none moves, starting with `frames` for
    /// the app.
    fn exchange(&mut self, mut frames: Vec<Vec<u8>>) {
        loop {
            let mut sent = Vec::new();
            self.app
                .step(frames, &mut sent)
                .expect("the host's frames decode");
            let moved = !sent.is_empty();
            frames = self
                .forwarded
                .receive(sent)
                .expect("the app keeps the protocol");
            if !moved && frames.is_empty() {
                return;
            }
        }
    }

    /// Has the host send the app what changed for its editor since, and passes it on.
    fn step(&mut self) {
        let frames = self.forwarded.step();
        self.exchange(frames);
    }

    /// The editor's replica of `block`, made the first time it is asked for.
    fn replica(&mut self, block: Uuid, content_type: Uuid) -> Rc<Replica> {
        if let Some((replica, _)) = self.replicas.get(&block) {
            return Rc::clone(replica);
        }
        let sent = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&sent);
        let editor = self.editor();
        let replica = self.app.enter(|| {
            let replica = Rc::new(with_parent(editor, || {
                Replica::new(block.into_bytes(), content_type.into_bytes())
            }));
            let mut frames = replica.frames();
            spawn(async move {
                while let Some(frame) = frames.recv().await {
                    into.borrow_mut().extend(
                        be_host_stack::unframe(&frame).and_then(|bytes| ToEditor::decode(&bytes)),
                    );
                }
            });
            replica
        });
        self.replicas
            .insert(block, (Rc::clone(&replica), Rc::clone(&sent)));
        self.exchange(Vec::new());
        replica
    }

    /// The editor's replica of `block` sends `message`.
    fn to_replica(&mut self, block: Uuid, content_type: Uuid, message: &FromEditor) {
        let replica = self.replica(block, content_type);
        self.app.enter(|| {
            let sending = replica.send(be_sdk_type_api::encode_frame(message));
            spawn(async move {
                let _ = sending.await;
            });
        });
        self.exchange(Vec::new());
    }

    /// The values the editor's watch of `subject` is told, from now on, as it is told them.
    fn watch(&mut self, subject: BlockSubject) -> Rc<RefCell<Vec<BlockValue>>> {
        let told = Rc::new(RefCell::new(Vec::new()));
        let telling = Rc::clone(&told);
        let editor = self.editor();
        self.app.enter(|| {
            let watch = with_parent(editor, || BlockWatch::new(subject));
            spawn(async move {
                while let Ok(value) = watch.next().await {
                    telling.borrow_mut().push(value);
                }
            });
        });
        self.exchange(Vec::new());
        told
    }

    /// Steps until `done` holds, waiting between tries for the stack to post the host
    /// something (`letters_posted`), naming `what` for a wait that fails.
    fn until(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
        loop {
            let seen = be_host_base::host::letters_posted();
            be_host_stack::flush_and_send();
            self.step();
            if done(self) {
                return;
            }
            be_host_stack::take_updates_or_wait(what, || {
                be_host_base::host::letters_posted() > seen
            });
        }
    }

    /// The members a watch of them (`watch`) is told next, waiting for the server to name them.
    fn next_members(
        &mut self,
        told: &Rc<RefCell<Vec<BlockValue>>>,
    ) -> Result<Vec<be_sdk_api::BlockMember>, be_sdk_api::Failure> {
        self.until("the members the server named", |_| {
            !told.borrow().is_empty()
        });
        match told.borrow_mut().remove(0) {
            BlockValue::Members(members) => members,
            other => panic!("not members: {other:?}"),
        }
    }

    /// The editor makes another replica of `block`, beside the one it holds: the replica and
    /// what it is sent.
    fn replica_again(
        &mut self,
        block: Uuid,
        content_type: Uuid,
    ) -> (Rc<Replica>, Rc<RefCell<Vec<ToEditor>>>) {
        let earlier = self.replicas.remove(&block);
        let later = self.replica(block, content_type);
        let sent = self.replicas.remove(&block).map(|(_, sent)| sent);
        if let Some(earlier) = earlier {
            self.replicas.insert(block, earlier);
        }
        (later, sent.expect("the later replica is made"))
    }

    /// The host closes the editor, as the root does once it no longer shows it.
    fn close(&mut self) {
        self.forwarded.close(self.instance);
        self.step();
    }

    /// The editor lets go of its replica of `block`.
    fn drop_replica(&mut self, block: Uuid) {
        if let Some((replica, _)) = self.replicas.remove(&block) {
            self.app.enter(|| drop(replica));
            self.exchange(Vec::new());
        }
    }

    /// What the editor's replica of `block` was sent since this was last asked.
    fn from_replica(&mut self, block: Uuid) -> Vec<ToEditor> {
        self.step();
        self.replicas
            .get(&block)
            .map(|(_, sent)| std::mem::take(&mut *sent.borrow_mut()))
            .unwrap_or_default()
    }

    /// What the editor's replica of `block` was sent until `done` holds of it all, waiting on
    /// the stack between tries.
    fn from_replica_until(
        &mut self,
        block: Uuid,
        done: impl Fn(&[ToEditor]) -> bool,
    ) -> Vec<ToEditor> {
        let mut sent = Vec::new();
        loop {
            sent.extend(self.from_replica(block));
            if done(&sent) {
                return sent;
            }
            be_host_stack::wait_for_frames("another frame for the editor", self.instance.0);
        }
    }
}

/// The app the tests' editors are of, granted nothing of its own.
fn app() -> AppManifest {
    AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: "be3.test".to_owned(),
            name: "Test".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "test.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    }
}
