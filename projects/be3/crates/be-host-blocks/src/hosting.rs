//! Runs a hosted block's host component on this device while it hosts the block, through the
//! stack's root (`HostRunner`)
//! (projects/be3/guides/blocks/hosted.md, "Hosting"): an editor of the block open here, this account allowed
//! to edit it, and no other device hosting its session (`be_host_stack::may_host`). Starting the
//! component claims the session's lease (`be_host_stack::restart_host`), which makes this device
//! the host; if another device claims after it, this one stops its own. When the host leaves,
//! the session has no host until a device with an editor open starts its component and claims.
//! Closing the last editor of the block here stops it, so a world left closed uses nothing,
//! unless the person chose Keep hosting in its frame menu (`block-command.keep-hosting`): a kept
//! block's component runs on with no editor open, listed in the host menu with Stop, until
//! Stop, the account may no longer edit it, or be-host quits; meanwhile this device holds its
//! replica open, so a lease lost to a disconnect comes back. Nothing keeps it across a restart.

use std::collections::HashMap;
use std::sync::Arc;

use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::HostingHere;
use be_sdk_manifest::AppManifest;
use be_wasm_stack_api::HostingStands;
use uuid::Uuid;

use crate::serving::EditorBlock;

/// What runs host components for `Hosts`: the root the stack's instance asks.
pub trait HostRunner {
    /// The blocks editors are open on here, and the host components that run.
    fn editing_and_hosting(&self) -> (Vec<EditorBlock>, Vec<EditorInstanceId>);
    /// The instance a component started now runs as.
    fn next_instance(&mut self) -> EditorInstanceId;
    /// Opens the host component `host` of `app` on `block` as `instance`, asked again each step
    /// until it answers it opened or failed.
    fn open(
        &mut self,
        app: &Arc<AppManifest>,
        host: Uuid,
        block: EditorBlock,
        instance: EditorInstanceId,
    ) -> Opening;
    /// Why the component that runs or was opened as `instance` failed (`Opening::Failed`, or one
    /// that ran and runs no more).
    fn failure(&self, instance: EditorInstanceId) -> String;
    /// Stops the component `app` runs as `instance`.
    fn close(&mut self, app: &Arc<AppManifest>, instance: EditorInstanceId);
    /// Tells the block's editors whether this device hosts it, hosted or kept.
    fn set_hosting(&mut self, block: Uuid, hosting: HostingHere);
}

/// How opening a host component stands (`HostRunner::open`).
pub enum Opening {
    Starting,
    Ready,
    Failed,
}

/// A block kept hosting (`Hosts::keep`): its type, and whether this device hosts it now, or why
/// not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub block: Uuid,
    pub block_type: Uuid,
    pub stands: HostingStands,
}

/// The host component of each block's type, from the apps' manifests (`hosts`).
#[derive(Default)]
pub struct HostedTypes(HashMap<Uuid, (Arc<AppManifest>, Uuid)>);

impl HostedTypes {
    pub fn of(manifests: &[Arc<AppManifest>]) -> Self {
        let mut types = HashMap::new();
        for manifest in manifests {
            for host in &manifest.hosts {
                types
                    .entry(Uuid::from_bytes(host.edits))
                    .or_insert_with(|| (Arc::clone(manifest), Uuid::from_bytes(host.id)));
            }
        }
        Self(types)
    }

    fn of_type(&self, block_type: Uuid) -> Option<&(Arc<AppManifest>, Uuid)> {
        self.0.get(&block_type)
    }
}

/// A host component this device runs.
struct Running {
    app: Arc<AppManifest>,
    host: Uuid,
    block: EditorBlock,
    instance: EditorInstanceId,
    /// Its app opened it: it need not be reported again.
    ready: bool,
}

/// The host components this device runs, by block.
#[derive(Default)]
pub struct Hosts {
    running: HashMap<Uuid, Running>,
    /// Blocks whose host component failed to start or stopped, and why: not started again until
    /// the block stops being one this device should host (its editors close, the lease or the
    /// access changes).
    failed: HashMap<Uuid, String>,
    /// The leases this device held and the instances the runtime ran as of the last look:
    /// looked at again only when either moved, or the graph changed (the account's access).
    seen: Option<(u64, u64)>,
    /// The blocks kept hosting after their editors here close (Keep hosting), in memory only.
    kept: HashMap<Uuid, EditorBlock>,
    /// What the runner was last told this device hosts (`HostRunner::set_hosting`).
    told: HashMap<Uuid, HostingHere>,
}

impl Hosts {
    /// Keeps hosting `block` after its editors here close, or no longer: only a block whose
    /// component runs here may be kept.
    /// While kept, this device holds the block's replica open itself (`be_host_stack::open`),
    /// so a lease lost to a disconnect or a rejoin comes back with the session and the
    /// component starts again; only Stop, or the account no longer allowed to edit, lets it go.
    pub fn keep(&mut self, block: Uuid, keep: bool) {
        match keep {
            true => {
                let Some(running) = self.running.get(&block) else {
                    return;
                };
                self.host(running.block);
            }
            false => self.let_go(block),
        }
        self.seen = None;
    }

    /// Hosts `block` with no editor of it open here, whether or not its component runs yet, as
    /// one kept is.
    pub fn host(&mut self, block: EditorBlock) {
        if self.kept.insert(block.id, block).is_none() {
            be_host_stack::open(block.id, block.block_type);
        }
        self.seen = None;
    }

    fn let_go(&mut self, block: Uuid) {
        if self.kept.remove(&block).is_some() {
            be_host_stack::close(block);
        }
    }

    /// The blocks kept hosting, for the host menu's Stop.
    pub fn kept(&self) -> Vec<Kept> {
        self.kept
            .iter()
            .map(|(block, kept)| Kept {
                block: *block,
                block_type: kept.block_type,
                stands: self.stands(*block),
            })
            .collect()
    }

    /// Whether this device hosts `block`, kept hosting, now, or why not.
    fn stands(&self, block: Uuid) -> HostingStands {
        if let Some(why) = self.failed.get(&block) {
            return HostingStands::Failed(why.clone());
        }
        let status = be_host_stack::status();
        let listed = be_host_stack::Query::Block(block);
        if status.signed_out {
            HostingStands::SignedOut
        } else if !status.connected && !status.connecting {
            HostingStands::Offline(status.error)
        } else if self.told.contains_key(&block) {
            // Its component is being opened while it holds the lease.
            match self
                .running
                .get(&block)
                .is_some_and(|running| running.ready)
            {
                true => HostingStands::Now,
                false => HostingStands::Starting,
            }
        } else if be_host_stack::hosted_elsewhere(block) {
            HostingStands::Elsewhere
        } else if be_host_stack::ready(listed) && be_host_stack::node(block).is_none() {
            HostingStands::NoAccess
        } else {
            HostingStands::Starting
        }
    }

    /// Starts the host component of each block this device should host now and stops each one
    /// that should no longer run. Called every frame, it looks again only when a lease, the
    /// instances running or the graph changed, or a component it started is not open yet.
    pub fn step(&mut self, types: &HostedTypes, runner: &mut impl HostRunner, graph_changed: bool) {
        let starting = self.running.values().any(|running| !running.ready);
        let revisions = (
            be_host_stack::lease_revision(),
            crate::serving::roles_revision(),
        );
        if !graph_changed && !starting && self.seen == Some(revisions) {
            return;
        }
        let (editing, hosting) = runner.editing_and_hosting();
        // One its app no longer runs (it crashed or stopped) failed.
        let ended: Vec<Uuid> = self
            .running
            .iter()
            .filter(|(_, running)| running.ready && !hosting.contains(&running.instance))
            .map(|(block, _)| *block)
            .collect();
        for block in ended {
            if let Some(running) = self.running.remove(&block) {
                self.failed.insert(block, runner.failure(running.instance));
                runner.close(&running.app, running.instance);
            }
        }
        let mut wanted: HashMap<Uuid, EditorBlock> = HashMap::new();
        // A kept block counts as edited here, so its component runs on with no editor open.
        let kept: Vec<EditorBlock> = self.kept.values().copied().collect();
        for block in editing.into_iter().chain(kept) {
            if types.of_type(block.block_type).is_some()
                && be_host_stack::access(block.id).can_edit()
                && be_host_stack::may_host(block.id)
            {
                wanted.insert(block.id, block);
            }
        }
        // One the account is known no longer to edit (its node there, with less than Edit) is
        // kept no longer; a node not loaded yet, as the graph reloads after a reconnect, keeps
        // it. One whose lease went (a disconnect, a rejoin, another device's turn) stays kept:
        // its replica stays open, and the component starts again once the lease comes back.
        let unkept: Vec<Uuid> = self
            .kept
            .keys()
            .filter(|block| {
                be_host_stack::node(**block).is_some_and(|node| !node.access.can_edit())
            })
            .copied()
            .collect();
        for block in unkept {
            self.let_go(block);
        }
        self.failed.retain(|block, _| wanted.contains_key(block));
        self.running.retain(|block, running| {
            let keep = wanted.contains_key(block);
            if !keep {
                runner.close(&running.app, running.instance);
                be_host_stack::release_host(*block);
            }
            keep
        });
        // One the server names this device host of that runs no component here (a claim left
        // from one that stopped, named again once a later claimant went) is let go too.
        for block in be_host_stack::hosted() {
            if !self.running.contains_key(&block) && !wanted.contains_key(&block) {
                be_host_stack::release_host(block);
            }
        }
        for (id, block) in wanted {
            if self.running.contains_key(&id) || self.failed.contains_key(&id) {
                continue;
            }
            let Some((app, host)) = types.of_type(block.block_type) else {
                continue;
            };
            // It hears the members already admitted join, and nothing older.
            be_host_stack::restart_host(id);
            self.running.insert(
                id,
                Running {
                    app: Arc::clone(app),
                    host: *host,
                    block,
                    instance: runner.next_instance(),
                    ready: false,
                },
            );
        }
        // Reported, as an editor's creation is, until its app opens it.
        let mut failed = Vec::new();
        for (id, running) in &mut self.running {
            if running.ready {
                continue;
            }
            match runner.open(&running.app, running.host, running.block, running.instance) {
                Opening::Ready => running.ready = true,
                Opening::Failed => failed.push(*id),
                Opening::Starting => {}
            }
        }
        for id in failed {
            if let Some(running) = self.running.remove(&id) {
                self.failed.insert(id, runner.failure(running.instance));
                runner.close(&running.app, running.instance);
            }
        }
        self.tell(runner);
        self.seen = Some((
            be_host_stack::lease_revision(),
            crate::serving::roles_revision(),
        ));
    }

    /// Tells the runner which blocks this device hosts and keeps, so their editors show it: one
    /// whose component runs here, once the server names this device its host, so a claim
    /// refused or overtaken offers no Keep hosting.
    fn tell(&mut self, runner: &mut impl HostRunner) {
        let hosted = be_host_stack::hosted();
        let now: HashMap<Uuid, HostingHere> = self
            .running
            .keys()
            .filter(|block| hosted.contains(block))
            .map(|block| {
                let hosting = match self.kept.contains_key(block) {
                    true => HostingHere::Kept,
                    false => HostingHere::Yes,
                };
                (*block, hosting)
            })
            .collect();
        for (block, _) in self
            .told
            .iter()
            .filter(|(block, _)| !now.contains_key(block))
        {
            runner.set_hosting(*block, HostingHere::No);
        }
        for (block, hosting) in &now {
            if self.told.get(block) != Some(hosting) {
                runner.set_hosting(*block, *hosting);
            }
        }
        self.told = now;
    }
}

#[cfg(test)]
mod tests;
