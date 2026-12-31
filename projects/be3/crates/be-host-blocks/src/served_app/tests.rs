//! An editor the stack's instance serves (`ServedApp` over `InstanceHost`), driven from the
//! app's side of its ops as an app's own calls drive it, on a block stack and server running in
//! the test (be-host-testing's `Harness`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use be_block_content::BlockContent as _;
use be_sdk_api::BlockParent;
use be_sdk_api::blocks::guest::{self as blocks, Replica};
use be_sdk_api::blocks::{BlockSubject, BlockValue};
use be_sdk_api::host_services::guest as services;
use be_sdk_api::ops::guest::{Executor, spawn, with_parent};
use be_sdk_api::ops::{FrameHead, OpError, OpId};
use be_sdk_api::shell::guest as shell;
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use be_wasm_sandbox_api::held::guest::Held;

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

/// Makes a blank block of `content_type`, nowhere in the tree.
fn made(content_type: Uuid) -> Uuid {
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        content_type,
        be_block_graph::BlockParent::Detached,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    block
}

/// A counter block with one saved head: the block and that head.
fn saved_counter() -> (Uuid, [u8; 32]) {
    use be_block_content::LiveEdit;
    use be_type_example_counter::{Counter, CounterContent};
    let block = made(CounterContent::CONTENT_TYPE);
    be_host_stack::hold(block, CounterContent::CONTENT_TYPE);
    be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(1)));
    be_host_stack::flush_and_send();
    let head = be_host_stack::wait_until("saved the block", |shared| {
        shared.graph.get(block).and_then(|node| node.head)
    });
    (block, *head.hash().as_bytes())
}

/// Waits until the stack knows the type `content_type`, which a block it makes needs.
fn knows(content_type: Uuid) {
    be_host_stack::wait_until("connected, knowing the type", |shared| {
        (shared.connected && be_host_stack::is_known(content_type)).then_some(())
    });
}

/// Whether each preview the stack opened of `block` was let go of: it records a preview's first
/// release alone.
fn previews_of(block: Uuid) -> Vec<bool> {
    be_host_stack::read_seen(|shared| {
        shared
            .revision_previews
            .iter()
            .filter(|(id, preview)| preview.source == block && preview.root == **id)
            .map(|(id, _)| shared.released_previews.contains(id))
            .collect()
    })
    .unwrap_or_default()
}

/// Makes a checkout holding a text of the local id `local`, and a text elsewhere: the checkout,
/// the real block of `local`, and the one elsewhere.
fn checked_out(local: Uuid) -> (Uuid, Uuid, Uuid) {
    use be_block_content::BlockMetadata;
    use be_block_graph::BlockParent;
    use be_block_repository::{CheckoutContent, masked, scope_mask};
    use be_type_text::TextContent;
    let (checkout, elsewhere) = (Uuid::new_v4(), Uuid::new_v4());
    let copy = masked(local, scope_mask(checkout));
    let mut metadata = BlockMetadata::default();
    metadata.insert(&be_block_content::LOCAL_ID, &local);
    for (block, content_type, parent, metadata) in [
        (
            checkout,
            CheckoutContent::CONTENT_TYPE,
            BlockParent::Root,
            BlockMetadata::default(),
        ),
        (
            copy,
            TextContent::CONTENT_TYPE,
            BlockParent::Block(checkout),
            metadata,
        ),
        (
            elsewhere,
            TextContent::CONTENT_TYPE,
            BlockParent::Root,
            BlockMetadata::default(),
        ),
    ] {
        be_host_stack::create(block, content_type, parent, metadata, None, false);
    }
    (checkout, copy, elsewhere)
}

/// The accounts of `members`, in order.
fn accounts(members: Vec<be_sdk_api::BlockMember>) -> Vec<Uuid> {
    let mut accounts: Vec<Uuid> = members.into_iter().map(|member| member.account).collect();
    accounts.sort();
    accounts
}

mod a_block_an_app_makes_names_the_app_and_the_app_cannot_say_otherwise;
mod a_block_is_named_after_its_content_until_someone_names_it;
mod a_database_view_given_content_references_its_database;
mod a_failure_an_editor_reports_is_shown_as_a_notice;
mod a_host_component_opens_as_its_blocks_host;
mod a_host_component_reaches_only_its_own_block_and_asks_no_one;
mod a_joined_editor_that_fell_behind_or_came_late_is_sent_the_hosts_state;
mod a_listing_the_host_could_not_load_reaches_the_app_as_failed;
mod a_move_an_editor_in_a_checkout_begins_names_the_real_blocks;
mod a_paste_names_where_a_cut_reference_was_cut_from_once;
mod a_paste_reads_what_its_blocks_were_cut_from;
mod a_paste_takes_a_block_nothing_shows;
mod a_publish_after_a_revoke_lands_on_an_open_block;
mod a_published_value_reaches_an_editor_watching_it_and_an_app_run_again;
mod a_revision_preview_cannot_change_any_block;
mod a_revision_preview_is_let_go_as_its_editor_drops_it_or_closes;
mod a_tentative_gesture_is_written_when_it_commits;
mod after_the_first_snapshot_an_editor_is_sent_operations;
mod an_app_grants_or_reveals_access_only_if_its_manifest_allows;
mod an_app_makes_a_blocks_agent_only_if_its_manifest_allows_and_only_for_its_own_block;
mod an_app_neither_gives_a_block_a_local_id_nor_takes_its_own;
mod an_app_opening_a_block_whose_create_the_server_refused_is_denied;
mod an_app_opens_a_block_it_made_only_once_the_server_took_it;
mod an_app_run_again_is_sent_its_content_and_blocks_again;
mod an_app_takes_nothing_of_a_block_the_account_may_not_view;
mod an_earlier_replica_of_a_block_resumes_from_a_snapshot;
mod an_earlier_replica_of_a_type_the_host_does_not_link_hears_nothing_of_the_later_ones;
mod an_editor_at_view_changes_no_block;
mod an_editor_can_read_and_edit_a_block_it_watches;
mod an_editor_hears_a_member_go_when_their_access_is_revoked_with_a_publish;
mod an_editor_hears_the_author_go_when_they_are_removed_from_the_organization;
mod an_editor_inside_a_checkout_speaks_in_its_local_ids;
mod an_editor_that_asked_for_what_it_might_not_read_is_sent_it_once_it_may;
mod an_editor_watching_a_blocks_head_is_sent_its_stored_bytes;
mod an_editor_watching_a_blocks_history_is_told_when_it_changes;
mod an_editor_watching_its_blocks_members_is_told_their_names;
mod an_editor_whose_access_crosses_join_opens_again_as_the_other_kind;
mod an_owner_only_block_is_made_only_in_the_accounts_own_settings;
mod clearing_a_name_names_the_block_after_its_content_at_once;
mod closing_an_editor_drops_the_tentative_gesture_it_left_open;
mod closing_an_editor_keeps_the_undo_group_it_left_open;
mod editors_that_go_with_their_app_let_go_of_their_blocks;
mod only_a_blocks_host_tells_its_members_and_only_a_member_its_host;
mod only_the_shell_says_how_the_host_lays_out;
mod opening_a_block_sends_its_editor_the_content_once;
mod presence_shown_while_a_block_might_not_be_read_is_told_once_it_may;
mod what_an_editor_drawing_a_picture_is_given_of_other_blocks_is_counted;
mod who_is_there_is_told_no_editor_that_draws_a_picture;

thread_local! {
    /// The editor last opened: each is numbered afresh, as the stack's instance numbers them.
    static LAST: Cell<u64> = const { Cell::new(0) };
}

/// One of the app's editors, as the app holds it.
#[derive(Default)]
struct Holds {
    held: RefCell<Option<Held>>,
    /// Each time the app read what it opens as ("open") and it ended ("close"), in order.
    lifecycle: RefCell<Vec<&'static str>>,
}

/// An app with one editor open, which the stack's instance serves: what the app sends on the
/// editor's ops reaches `served`, and what that answers reaches the app.
struct Editor {
    /// The editor, as the host numbers it.
    instance: EditorInstanceId,
    /// What its editors asked the platform for.
    services: crate::instance_services::Services,
    served: ServedApp<InstanceHost>,
    app: Executor,
    holds: BTreeMap<EditorInstanceId, Rc<Holds>>,
    /// The replicas the editor made, by block, with what each was sent.
    replicas: BTreeMap<Uuid, (Rc<Replica>, Rc<RefCell<Vec<ToEditor>>>)>,
    /// Hears the host woken: by a letter posted to it, or by what the stack handed over.
    woken: std::sync::mpsc::Receiver<()>,
}

impl Editor {
    /// Opens an editor of `block`, of the type `block_type`.
    fn open(block: Uuid, block_type: Uuid) -> Self {
        Self::open_in(&app(), block, block_type)
    }

    /// Opens an editor of `block` as `open` does, in the app `app`: a new run of an app that
    /// restarted, once the one before was let go of, is opened so too.
    fn open_in(app: &AppManifest, block: Uuid, block_type: Uuid) -> Self {
        let block = EditorBlock {
            id: block,
            block_type,
            view_block: None,
        };
        Self::open_as(app, InstanceRole::Editor(Uuid::nil(), block))
    }

    /// Opens an editor in `role` in the app `app`.
    fn open_as(app: &AppManifest, role: InstanceRole) -> Self {
        let services = crate::instance_services::Services::default();
        let served = ServedApp::with_host(
            app,
            InstanceHost::new(
                0,
                Raised::default(),
                Hosting::default(),
                services.clone(),
                Default::default(),
            ),
        );
        let (wake, woken) = std::sync::mpsc::channel();
        be_host_base::host::install_waker(move || {
            let _ = wake.send(());
        });
        let mut editor = Self {
            woken,
            instance: EditorInstanceId(0),
            services,
            served,
            app: Executor::new(Box::new(|_, _| {
                panic!("the stack asks its editors nothing")
            })),
            holds: BTreeMap::new(),
            replicas: BTreeMap::new(),
        };
        editor.instance = editor.open_more(role);
        editor.editor();
        editor
    }

    /// Opens another editor of `block` beside it, in the same app: its instance.
    fn open_another(&mut self, block: Uuid, block_type: Uuid) -> EditorInstanceId {
        let block = EditorBlock {
            id: block,
            block_type,
            view_block: None,
        };
        self.open_more(InstanceRole::Editor(Uuid::nil(), block))
    }

    fn open_more(&mut self, role: InstanceRole) -> EditorInstanceId {
        let instance = EditorInstanceId(LAST.with(|last| {
            last.set(last.get() + 1);
            last.get()
        }));
        self.served.open(instance, role, Device::default());
        let holds = Rc::new(Holds::default());
        self.holds.insert(instance, Rc::clone(&holds));
        self.app.enter(|| spawn(hold(holds)));
        self.step();
        instance
    }

    /// The op the app holds the editor by now, which what it asks is made under.
    fn editor(&self) -> OpId {
        self.held(self.instance)
    }

    fn held(&self, editor: EditorInstanceId) -> OpId {
        let held = self.holds[&editor].held.borrow();
        held.as_ref().expect("the app holds the editor").op()
    }

    /// Each time the editor opened and ended since this was last asked.
    fn lifecycle(&mut self) -> Vec<&'static str> {
        self.step();
        self.holds[&self.instance].lifecycle.take()
    }

    /// Passes what the stack has for the app's editors and what they ask between the two until
    /// none moves, as the stack's own steps do.
    fn step(&mut self) {
        loop {
            let frames = self.served.step();
            let answered = !frames.is_empty();
            let mut sent = Vec::new();
            self.app
                .step(
                    frames.into_iter().flat_map(|(_, frames)| frames).collect(),
                    &mut sent,
                )
                .expect("the host's frames decode");
            if !answered && sent.is_empty() {
                return;
            }
            for frame in sent {
                // One about an editor closed goes nowhere, as its grant does.
                if let Some(editor) = self.editor_of(&frame) {
                    self.served
                        .receive(editor, vec![frame])
                        .expect("the app keeps the protocol");
                }
            }
        }
    }

    /// The editor `frame` is of, as the sandbox tells whose grant a call is under.
    fn editor_of(&self, frame: &[u8]) -> Option<EditorInstanceId> {
        let (op, starts) = match FrameHead::of(frame).expect("the app's frame has a head") {
            FrameHead::Start { op, parent, .. } => (parent.unwrap_or(op), parent.is_none()),
            FrameHead::Cancel { op }
            | FrameHead::Credit { op, .. }
            | FrameHead::Yield { op }
            | FrameHead::Complete { op, .. } => (op, false),
        };
        match starts {
            true => self.holds.iter().find_map(|(editor, holds)| {
                let held = holds.held.borrow();
                (held.as_ref()?.op() == op).then_some(*editor)
            }),
            false => {
                let mut wires = self.served.wires.iter();
                wires.find_map(|(editor, wire)| wire.serves(op).then_some(*editor))
            }
        }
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
            let replica = Rc::new(with_parent(editor, || Replica::new(block, content_type)));
            let mut frames = replica.frames();
            spawn(async move {
                while let Some(frame) = frames.recv().await {
                    into.borrow_mut().extend(ToEditor::decode(&frame.bytes));
                }
            });
            replica
        });
        self.replicas
            .insert(block, (Rc::clone(&replica), Rc::clone(&sent)));
        self.step();
        replica
    }

    /// The editor's replica of `block` sends `message`.
    fn to_replica(&mut self, block: Uuid, content_type: Uuid, message: &FromEditor) {
        let replica = self.replica(block, content_type);
        self.app.enter(|| {
            let sending = replica.send(message.encode().into());
            spawn(async move {
                let _ = sending.await;
            });
        });
        self.step();
    }

    /// The values the editor's watch of `subject` is told, from now on, as it is told them.
    fn watch(&mut self, subject: BlockSubject) -> Rc<RefCell<Vec<BlockValue>>> {
        let told = Rc::new(RefCell::new(Vec::new()));
        let telling = Rc::clone(&told);
        let editor = self.editor();
        self.app.enter(|| {
            let mut watch = with_parent(editor, || blocks::watch(subject));
            spawn(async move {
                while let Some(value) = watch.recv().await {
                    telling.borrow_mut().push(value);
                }
            });
        });
        self.step();
        told
    }

    /// The editor makes `call` of its host: what it is answered, once it is.
    fn ask<F: Future + 'static>(
        &mut self,
        call: impl FnOnce() -> F,
    ) -> Rc<RefCell<Option<F::Output>>> {
        let answer = Rc::new(RefCell::new(None));
        let into = Rc::clone(&answer);
        let editor = self.editor();
        self.app.enter(|| {
            let asked = with_parent(editor, call);
            spawn(async move {
                let told = asked.await;
                into.replace(Some(told));
            });
        });
        self.step();
        answer
    }

    /// The editor pastes `blocks` into `folder`, moving what was cut itself if it `moves`: what
    /// the host answers, once the stack knows them.
    fn paste(
        &mut self,
        blocks: &[Uuid],
        folder: Uuid,
        moves: bool,
    ) -> Vec<be_sdk_api::PastedBlock> {
        let parent = be_sdk_api::BlockParent::Block(folder);
        let pasted = self.ask(|| services::paste_blocks(blocks.to_vec(), parent, moves));
        self.until("the paste is answered", |_| pasted.borrow().is_some());
        let pasted = pasted.take().expect("it was answered");
        pasted
            .expect("the host answers it")
            .expect("the paste is allowed")
    }

    /// Whether the host refuses the editor `call` at once.
    fn denied<T: 'static, F: Future<Output = Result<T, OpError>> + 'static>(
        &mut self,
        call: impl FnOnce() -> F,
    ) -> bool {
        matches!(self.ask(call).take(), Some(Err(OpError::Denied)))
    }

    /// The editor makes a counter, `block`, under `parent`, defining `defined` of it.
    fn create(
        &mut self,
        block: Uuid,
        parent: BlockParent,
        defined: be_sdk_api::MetadataEntries,
    ) -> Option<Result<(), OpError>> {
        let made = self.ask(|| {
            blocks::create_block(
                block,
                be_type_example_counter::CounterContent::CONTENT_TYPE,
                parent,
                defined,
                None,
                false,
            )
        });
        made.take()
    }

    /// The editor opens a preview of `block` as it was at `commit`.
    fn preview(&mut self, block: Uuid, commit: [u8; 32]) -> services::RevisionPreview {
        let editor = self.editor();
        let preview = self
            .app
            .enter(|| with_parent(editor, || services::RevisionPreview::new(block, commit)));
        self.step();
        preview
    }

    /// The block `preview` shows, once it opened.
    fn previewed(&mut self, preview: &services::RevisionPreview) -> Uuid {
        let opened = self.ask(|| preview.opened());
        self.until("the preview opened", |_| opened.borrow().is_some());
        let opened = opened.take().expect("just checked");
        opened.expect("the host answers").expect("it opens")
    }

    /// The editor lets go of `held`, a resource of its host's.
    fn let_go<T>(&mut self, held: T) {
        self.app.enter(|| drop(held));
        self.step();
    }

    /// Steps until `done` holds, waiting between tries for the host to be woken, naming `what`
    /// for a wait that fails.
    fn until(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
        loop {
            // Before the updates are taken, so what comes after is waited for no more.
            while self.woken.try_recv().is_ok() {}
            be_host_stack::take_updates();
            be_host_stack::flush_and_send();
            self.step();
            if done(self) {
                return;
            }
            self.woken
                .recv_timeout(be_host_stack::WAIT_LIMIT)
                .unwrap_or_else(|_| panic!("the host was never woken for {what}"));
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

    /// The root closes the editor, which it no longer shows: the app lets go of it, then the
    /// grant is taken back.
    fn close(&mut self) {
        let held = self.holds[&self.instance].held.take();
        self.app.enter(|| drop(held));
        self.step();
        self.served.close(self.instance);
        self.step();
    }

    /// The editor lets go of its replica of `block`.
    fn drop_replica(&mut self, block: Uuid) {
        if let Some((replica, _)) = self.replicas.remove(&block) {
            self.app.enter(|| drop(replica));
            self.step();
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

/// Holds an editor as an app does (projects/be3/crates/be-sdk-api/PROTOCOL.md): it reads what the
/// editor opens as, and once what it holds ends under it, holds it anew, until it lets go of it.
async fn hold(holds: Rc<Holds>) {
    loop {
        let held = Held::new("editor".to_owned());
        let op = held.op();
        *holds.held.borrow_mut() = Some(held);
        if with_parent(op, shell::opening).await.is_ok() {
            holds.lifecycle.borrow_mut().push("open");
            let mut context = with_parent(op, shell::editor_context);
            while context.recv().await.is_some() {}
            holds.lifecycle.borrow_mut().push("close");
        }
        if holds.held.take().is_none() {
            return;
        }
    }
}

/// The app the tests' editors are of, granted nothing of its own.
pub(crate) fn app() -> AppManifest {
    AppManifest {
        identity: be_sdk_api::AppIdentity {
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
    }
}
