//! The block stack's instance (plans/host_as_platform_adapter.md, step 5d3): `be3:stack` served
//! from a guest the root spawns, its stack's objects in the directory its spawner granted it
//! (`/data`) and its type modules spawned through the sandbox it was granted. crates/be-host-stack-instance is
//! its module, which `Entry` alone makes; a guest that does more serves `Stack` itself.

use std::{cell::RefCell, rc::Rc};

use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_stack_api::{SavingState, StartConfig, SyncState, guest::exports::stack};
use uuid::Uuid;

/// `be3:stack`'s calls, answered from the stack this guest runs.
#[derive(Clone, Default)]
pub struct Stack(Rc<Watched>);

#[derive(Default)]
struct Watched {
    /// Whether the person's changes are saved, as `saving` answers, once a step counted it
    /// (`count`).
    saving: RefCell<Option<SavingState>>,
    /// The `saving` calls waiting for it to change from what they saw.
    watching: RefCell<Vec<tokio::sync::oneshot::Sender<SavingState>>>,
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
        if self.count() {
            executor.step(Vec::new(), outbound)?;
        }
        Ok(())
    }

    /// Counts what the stack's last changes did to its watches, answering those waiting on
    /// them. Whether it answered any.
    fn count(&self) -> bool {
        let now = saving_now();
        let mut saving = self.0.saving.borrow_mut();
        let generation = saving.as_ref().map_or(0, |saving| saving.generation);
        let changed = SavingState {
            generation: generation + 1,
            ..now
        };
        if saving.as_ref().is_some_and(|saving| {
            *saving
                == SavingState {
                    generation,
                    ..changed.clone()
                }
        }) {
            return false;
        }
        let watching = std::mem::take(&mut *self.0.watching.borrow_mut());
        let answered = !watching.is_empty();
        for watching in watching {
            let _ = watching.send(changed.clone());
        }
        *saving = Some(changed);
        answered
    }
}

impl stack::Guest for Stack {
    fn start(&self, config: StartConfig) -> LocalFuture<()> {
        start(config);
        Box::pin(async {})
    }

    fn stop(&self) -> LocalFuture<()> {
        Box::pin(crate::stop_and_wait())
    }

    fn saving(&self, seen: u64) -> LocalFuture<SavingState> {
        if let Some(saving) = &*self.0.saving.borrow()
            && saving.generation != seen
        {
            let saving = saving.clone();
            return Box::pin(async move { saving });
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.0.watching.borrow_mut().push(answer);
        // Held while it waits, so the watch it waits on is answered before it goes (`count`).
        let watched = Rc::clone(&self.0);
        Box::pin(async move {
            let saving = answered.await;
            drop(watched);
            saving.expect("a watch is answered before it is let go of")
        })
    }
}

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

/// Whether the person's changes are saved now, with generation 0 (`Stack::stepped` counts it).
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
