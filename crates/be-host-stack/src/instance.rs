//! The block stack's instance (plans/host_as_platform_adapter.md, step 5d3): `be3:stack` served
//! from a guest the root spawns, its stack's objects in the directory its spawner granted it
//! (`/data`) and its type modules spawned through the sandbox it was granted. crates/be-host-stack-instance is
//! its module, which `Entry` alone makes; a guest that does more serves `Stack` itself.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use be_host_base::host_state::{HostStateStore, SavedAccount, ServerLocation};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_stack_api::{
    CoreCommand, CoreView, EditorApp, NewAccount, OpenedEditor, RelayedFrames, SavingState, Shown,
    ShownChild, StartConfig, SyncState, ViewSize, guest::exports::stack,
};
use uuid::Uuid;

use crate::accounts::{Answered, Book, LoginEvent};

/// Where the instance keeps what the device keeps beside its blocks: the accounts.
const HOST_STATE: &str = "/data/host.sqlite3";

/// `be3:stack`'s calls, answered from the stack this guest runs.
#[derive(Clone, Default)]
pub struct Stack(Rc<Served>);

#[derive(Default)]
struct Served {
    /// Whether the person's changes are saved (`saving`).
    saving: Watch<SavingState>,
    /// What the stack shows the person (`core`).
    core: Watch<CoreView>,
    /// The accounts this device keeps, once a call needed them.
    accounts: RefCell<Option<Accounts>>,
    /// Why they could not be read, while they cannot, which `core` shows.
    unread: RefCell<Option<String>>,
    /// The account the stack was started for, which the accounts show as open.
    current: RefCell<Option<SavedAccount>>,
    /// What the sign-in in flight said, for the next step to take in.
    heard: Rc<RefCell<VecDeque<LoginEvent>>>,
}

struct Accounts {
    store: HostStateStore,
    book: Book,
}

/// A value its spawner watches: answered once a step counted it, then each time it changes.
struct Watch<T> {
    value: RefCell<Option<T>>,
    /// The calls waiting for it to change from what they saw.
    watching: RefCell<Vec<tokio::sync::oneshot::Sender<T>>>,
}

impl<T> Default for Watch<T> {
    fn default() -> Self {
        Self {
            value: RefCell::new(None),
            watching: RefCell::new(Vec::new()),
        }
    }
}

/// A watched value's generation, which the watch counts.
trait Generations: Clone + PartialEq + 'static {
    fn generation(&self) -> u64;
    fn at(self, generation: u64) -> Self;
}

impl Generations for SavingState {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for CoreView {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl<T: Generations> Watch<T> {
    /// Counts `now`, a change if it differs from what it held, answering those waiting on it.
    /// Whether it answered any.
    fn count(&self, now: T) -> bool {
        let mut value = self.value.borrow_mut();
        let generation = value.as_ref().map_or(0, T::generation);
        if value
            .as_ref()
            .is_some_and(|value| *value == now.clone().at(generation))
        {
            return false;
        }
        let changed = now.at(generation + 1);
        let watching = std::mem::take(&mut *self.watching.borrow_mut());
        let answered = !watching.is_empty();
        for watching in watching {
            let _ = watching.send(changed.clone());
        }
        *value = Some(changed);
        answered
    }

    /// The value once it differs from the generation `seen`; `served` is held while it waits,
    /// so the watch is answered before it goes (`count`).
    fn get(&self, seen: u64, served: Rc<Served>) -> LocalFuture<T> {
        if let Some(value) = &*self.value.borrow()
            && value.generation() != seen
        {
            let value = value.clone();
            return Box::pin(async move { value });
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.watching.borrow_mut().push(answer);
        Box::pin(async move {
            let value = answered.await;
            drop(served);
            value.expect("a watch is answered before it is let go of")
        })
    }
}

impl Stack {
    /// An executor serving these calls.
    pub fn executor(&self) -> Executor {
        be_wasm_stack_api::guest::executor(self.clone())
    }

    /// Steps `executor` with `inbound`, then answers the watches the step changed, sending the
    /// answers with the step: every change to the stack happens in a step of the guest, so
    /// each is seen by the step it happens in.
    pub fn step(
        &self,
        executor: &Executor,
        inbound: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        executor.step(inbound, outbound)?;
        // Each step that answered a watch may change what they watch, which the next counts.
        while self.count() {
            executor.step(Vec::new(), outbound)?;
        }
        Ok(())
    }

    /// Takes in what the step changed and counts it in the watches, answering those waiting on
    /// them. Whether it answered any.
    fn count(&self) -> bool {
        // What a sign-in said, which its request posted in the step.
        be_host_base::host::deliver();
        self.take_heard();
        let saved = self.0.saving.count(saving_now());
        let core = match (&*self.0.accounts.borrow(), &*self.0.unread.borrow()) {
            (Some(accounts), _) => Some(self.core_now(accounts)),
            // A device whose accounts cannot be read shows why, as adding one failing does.
            (None, Some(why)) => Some(CoreView {
                generation: 0,
                accounts: Vec::new(),
                signing_in: None,
                account_error: Some(why.clone()),
            }),
            (None, None) => None,
        };
        let shown = core.is_some_and(|core| self.0.core.count(core));
        saved || shown
    }

    /// The accounts this device keeps, read the first time a call needs them, or why they
    /// could not be (`unread`, which `core` shows).
    fn accounts<R>(&self, with: impl FnOnce(&mut Accounts) -> R) -> Option<R> {
        let mut accounts = self.0.accounts.borrow_mut();
        if accounts.is_none() {
            let read = HostStateStore::open(HOST_STATE).and_then(|store| {
                let saved = store.accounts()?;
                Ok(Accounts {
                    store,
                    book: Book::new(saved),
                })
            });
            match read {
                Ok(read) => {
                    *accounts = Some(read);
                    *self.0.unread.borrow_mut() = None;
                }
                Err(error) => {
                    *self.0.unread.borrow_mut() = Some(error.to_string());
                    return None;
                }
            }
        }
        accounts.as_mut().map(with)
    }

    /// What the stack shows the person now, its generation for `Watch::count` to set.
    fn core_now(&self, accounts: &Accounts) -> CoreView {
        CoreView {
            generation: 0,
            // The organizations an account belongs to come with choosing one (5f).
            accounts: accounts
                .book
                .rows(self.0.current.borrow().as_ref(), |_| Vec::new()),
            signing_in: accounts.book.signing_in_view(),
            account_error: accounts.book.error.clone(),
        }
    }

    /// Takes in what the sign-in in flight said: an account signed in to is kept. The page
    /// it signs in on the root opens from `signing-in`.
    fn take_heard(&self) {
        let heard: Vec<_> = self.0.heard.borrow_mut().drain(..).collect();
        for event in heard {
            // Heard only once a call read the accounts.
            self.accounts(|accounts| {
                if let Some(Answered::Finished(result, request)) = accounts.book.answered(event) {
                    match result {
                        Ok(session) => {
                            accounts.book.keep(&accounts.store, session, &request);
                        }
                        Err(error) => accounts.book.error = Some(error),
                    }
                }
            });
        }
    }

    /// Does `command`, which `core` then shows.
    fn ask(&self, command: CoreCommand) {
        let heard = Rc::clone(&self.0.heard);
        self.accounts(|accounts| match command {
            CoreCommand::AddAccount(NewAccount::Local(name)) => {
                // Kept; opening it is the next step's, with its organization (5f).
                accounts.book.add_local(&accounts.store, name);
            }
            CoreCommand::AddAccount(NewAccount::Server(server)) => {
                let gateway = match server
                    .gateway
                    .map(|gateway| gateway.as_str().map(str::to_owned))
                {
                    Some(None) => {
                        accounts.book.error = Some("the gateway token is not text".to_owned());
                        return;
                    }
                    Some(Some(gateway)) => Some(gateway),
                    None => None,
                };
                let answers = be_host_base::host::mailbox(move |event| {
                    heard.borrow_mut().push_back(event);
                });
                accounts.book.sign_in(&server.url, gateway, None, answers);
            }
            CoreCommand::CheckSignIn => accounts.book.check_sign_in(),
            CoreCommand::CancelSignIn => accounts.book.cancel_sign_in(),
        });
    }
}

impl stack::Guest for Stack {
    fn start(&self, config: StartConfig) -> LocalFuture<()> {
        *self.0.current.borrow_mut() = Some(SavedAccount {
            server: match config.account.local {
                true => ServerLocation::Local,
                false => ServerLocation::Remote(config.account.server_url.clone()),
            },
            id: Uuid::from_bytes(config.account.account),
            email: config.account.email.clone(),
            name: config.account.display_name.clone(),
            token: String::new(),
            last_organization_id: None,
            authorization: None,
        });
        start(config);
        Box::pin(async {})
    }

    fn stop(&self) -> LocalFuture<()> {
        *self.0.current.borrow_mut() = None;
        Box::pin(crate::stop_and_wait())
    }

    fn saving(&self, seen: u64) -> LocalFuture<SavingState> {
        self.0.saving.get(seen, Rc::clone(&self.0))
    }

    fn core(&self, seen: u64) -> LocalFuture<CoreView> {
        // Read now, so the step that took the call counts it, or why it could not be read.
        self.accounts(|_| ());
        self.0.core.get(seen, Rc::clone(&self.0))
    }

    fn ask_core(&self, command: CoreCommand) -> LocalFuture<()> {
        self.ask(command);
        Box::pin(async {})
    }

    fn editor_of(&self, _: Shown) -> LocalFuture<Result<EditorApp, String>> {
        Box::pin(async { Err(SERVES_NO_EDITORS.to_owned()) })
    }

    fn open_editor(&self, _: u64, _: Shown) -> LocalFuture<Result<OpenedEditor, String>> {
        Box::pin(async { Err(SERVES_NO_EDITORS.to_owned()) })
    }

    fn tell_shell(&self, _: u64, _: u64, _: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn close_editor(&self, _: u64, _: u64) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn forward(&self, _: u64, _: Vec<Vec<u8>>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn forwarded(&self) -> LocalFuture<Vec<RelayedFrames>> {
        // It opens no editors, so it never has frames for one.
        Box::pin(std::future::pending())
    }

    fn show_children(&self, _: u64, _: u64, _: u64, _: Vec<ShownChild>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn tell_editor(&self, _: u64, _: u64, _: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn show_panel(&self, _: u64, _: u64, _: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn assign_size(&self, _: u64, _: u64, _: ViewSize) -> LocalFuture<()> {
        Box::pin(async {})
    }

    fn dock(&self, _: u64, _: u64, _: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }
}

/// Why the stack opens no editor yet: `Forwarded` serves them here from 5e2d
/// (plans/host_as_platform_adapter.md).
const SERVES_NO_EDITORS: &str = "the block stack serves no editors yet";

/// Starts the stack `config` names, handing it the apps staged on this device.
fn start(config: StartConfig) {
    let StartConfig {
        account,
        apps,
        build,
        utc_offset,
    } = config;
    be_host_base::platform::set_utc_offset(utc_offset);
    let tags = apps.iter().filter_map(|app| {
        let tag = app.type_module_tag?;
        let manifest = be_sdk_manifest::manifest_from_json(&app.manifest).ok()?;
        Some((manifest.identity.id, tag))
    });
    crate::types::hand_tags(tags.collect::<Vec<_>>());
    crate::discovery::adopt(crate::discovery::Read::new(
        build,
        apps.into_iter()
            .map(|app| (app.name, app.manifest))
            .collect(),
    ));
    crate::start(crate::Config {
        local: account.local,
        server_url: account.server_url,
        token: account.token,
        account: Uuid::from_bytes(account.account),
        organization: Uuid::from_bytes(account.organization),
        identity: account.identity,
        display_name: account.display_name,
        email: account.email,
        data_dir: "/data".into(),
        clock: be_block_client::Clock::real(),
    });
}

/// Whether the person's changes are saved now, with generation 0 (`Stack::count` counts it).
fn saving_now() -> SavingState {
    let status = crate::status();
    SavingState {
        generation: 0,
        unsaved: status.unsaved > 0,
        saves: status.saves,
        unsent: u32::try_from(status.unsent).unwrap_or(u32::MAX),
        sync: sync_state(&status),
    }
}

/// How the stack's sync stands, as be-host shows it: a local account, which has no server, is
/// saved once saved on this device.
fn sync_state(status: &crate::Status) -> SyncState {
    match (&status.error, status.connected || status.local) {
        (_, false) if status.connecting => SyncState::Connecting,
        (_, false) => SyncState::Offline(u32::try_from(status.waiting).unwrap_or(u32::MAX)),
        (Some(error), true) => SyncState::Failed(error.clone()),
        (None, true) if status.syncing || status.waiting > 0 => SyncState::Syncing,
        (None, true) => SyncState::Saved,
    }
}

/// The stack's instance as a module of its own (crates/be-host-stack-instance).
pub struct Entry {
    executor: Executor,
    stack: Stack,
}

impl Guest for Entry {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let stack = Stack::default();
        let executor = stack.executor();
        executor.set_waker(move || waker.wake());
        Ok(Self { executor, stack })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        self.stack.step(&self.executor, inbound, outbound)?;
        Ok(Flow::Running)
    }
}
