//! Dynamic artifacts as a host keeps them for the editors that watch them (guides/blocks/host.md,
//! "Artifacts"): which blocks editors watch (`artifact-watch`), a session for each that is an
//! artifact, which keeps it made from its source by its exporter, and the states editors are
//! told of them (`ArtifactState`). be-host keeps them for its own editors and a root's; the block
//! stack's instance is to keep them for its own (plans/host_as_platform_adapter.md, 5g4d3), each
//! with sessions of its own (`ArtifactSession`), which run the exporter.

use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::EditorInstanceId;
use uuid::Uuid;

/// How an artifact's session stands, as it polls its exporter.
pub enum ArtifactStatus {
    /// Its exporter is starting.
    Starting,
    /// It is made, which its exporter sums up so.
    Described(String),
    /// Its exporter could not make it.
    Failed(String),
}

/// An artifact's session: its exporter, kept making it from its source, polled with what the
/// host that runs the exporter reaches (`C`).
pub trait ArtifactSession<C: ?Sized> {
    /// How it stands, its exporter making it from the settings `data`.
    fn poll(&mut self, cx: &C, data: &[u8]) -> ArtifactStatus;
    /// Makes it again, with the settings `data`.
    fn regenerate(&mut self, data: &[u8]);
    /// How making it again went, once since it was last taken.
    fn take_outcome(&mut self) -> Option<Result<(), String>>;
    /// Whether it is being made again.
    fn regenerating(&self) -> bool;
}

impl<C: ?Sized, T: ArtifactSession<C> + ?Sized> ArtifactSession<C> for Box<T> {
    fn poll(&mut self, cx: &C, data: &[u8]) -> ArtifactStatus {
        (**self).poll(cx, data)
    }

    fn regenerate(&mut self, data: &[u8]) {
        (**self).regenerate(data);
    }

    fn take_outcome(&mut self) -> Option<Result<(), String>> {
        (**self).take_outcome()
    }

    fn regenerating(&self) -> bool {
        (**self).regenerating()
    }
}

/// An editor that watches artifacts: its app's id and its instance.
pub type Watcher = (String, EditorInstanceId);

/// The artifacts editors watch, with a session `S` of each.
pub struct Artifacts<S> {
    /// The blocks each editor watches, as it last said.
    watches: HashMap<Watcher, Vec<Uuid>>,
    /// The editors that closed since what they said was last taken in (`hear`): what one said
    /// before it closed may still arrive, and is not taken.
    closed: HashSet<Watcher>,
    /// Every block some editor watches, in order.
    watched: Vec<Uuid>,
    sessions: HashMap<Uuid, S>,
    /// Why making each again last failed, until it is made again or its session goes.
    errors: HashMap<Uuid, String>,
    /// The states the watching editors were last told (`poll`).
    states: Vec<be_sdk_api::ArtifactState>,
}

impl<S> Default for Artifacts<S> {
    fn default() -> Self {
        Self {
            watches: HashMap::default(),
            closed: HashSet::default(),
            watched: Vec::new(),
            sessions: HashMap::default(),
            errors: HashMap::default(),
            states: Vec::new(),
        }
    }
}

impl<S> Artifacts<S> {
    /// Takes in the blocks editors said they watch (`artifact-watch`), each from its watcher,
    /// unless it closed since the last call. Answers the blocks no editor watches any more,
    /// whose sessions went.
    pub fn hear(&mut self, watches: impl IntoIterator<Item = (Watcher, Vec<Uuid>)>) -> Vec<Uuid> {
        // What an editor reported before it closed reaches here by the next delivery at the
        // latest, which this follows: those closed since the last are forgotten after it.
        let closed = std::mem::take(&mut self.closed);
        let mut rewatched = false;
        for (watcher, blocks) in watches {
            if !closed.contains(&watcher) {
                self.watches.insert(watcher, blocks);
                rewatched = true;
            }
        }
        match rewatched {
            true => self.rewatch(),
            false => Vec::new(),
        }
    }

    /// Forgets what the editor `watcher` watched, once it closed. Answers the blocks no editor
    /// watches any more, whose sessions went.
    pub fn closed(&mut self, watcher: Watcher) -> Vec<Uuid> {
        let gone = match self.watches.remove(&watcher) {
            Some(_) => self.rewatch(),
            None => Vec::new(),
        };
        self.closed.insert(watcher);
        gone
    }

    /// Lets go of the session of `block`, whose editor closed, and why it last failed.
    pub fn close(&mut self, block: Uuid) {
        self.sessions.remove(&block);
        self.errors.remove(&block);
        self.watched.retain(|watched| *watched != block);
    }

    /// Lets go of every watch and session: the organization they were of closed.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Every block some editor watches anew, letting go of the sessions of those none does any
    /// more, which it answers.
    fn rewatch(&mut self) -> Vec<Uuid> {
        let mut watched: Vec<Uuid> = self.watches.values().flatten().copied().collect();
        watched.sort_unstable();
        watched.dedup();
        let mut gone = Vec::new();
        for id in std::mem::replace(&mut self.watched, watched) {
            if !self.watched.contains(&id) {
                self.sessions.remove(&id);
                self.errors.remove(&id);
                gone.push(id);
            }
        }
        gone
    }

    /// The editors that watch artifacts, which are told their states.
    pub fn watchers(&self) -> impl Iterator<Item = &Watcher> {
        self.watches.keys()
    }

    /// Whether the editor `watcher` watches artifacts.
    pub fn watches(&self, watcher: &Watcher) -> bool {
        self.watches.contains_key(watcher)
    }

    /// Every block some editor watches, in order.
    pub fn watched(&self) -> &[Uuid] {
        &self.watched
    }

    /// The states the watching editors were last told (`poll`).
    pub fn states(&self) -> &[be_sdk_api::ArtifactState] {
        &self.states
    }

    pub fn session_mut(&mut self, block: Uuid) -> Option<&mut S> {
        self.sessions.get_mut(&block)
    }

    /// The sessions, as be-host's settings dialog takes one out while it shows it.
    pub fn take_session(&mut self, block: Uuid) -> Option<S> {
        self.sessions.remove(&block)
    }

    pub fn put_session(&mut self, block: Uuid, session: S) {
        self.sessions.insert(block, session);
    }

    pub fn sessions(&self) -> impl Iterator<Item = &S> {
        self.sessions.values()
    }

    pub fn sessions_mut(&mut self) -> impl Iterator<Item = &mut S> {
        self.sessions.values_mut()
    }

    /// Polls the session of every block editors watch that is an artifact, starting the
    /// sessions of those with none (`start`, which says why it cannot), and keeps the states
    /// they stand at for the watching editors (`states`). Answers the blocks that are no
    /// artifact any more, whose sessions went, and those whose exporters described them.
    pub fn poll<C: ?Sized>(
        &mut self,
        cx: &C,
        mut start: impl FnMut(Uuid, &be_block_content::Artifact) -> Result<S, String>,
    ) -> Polled
    where
        S: ArtifactSession<C>,
    {
        let mut polled = Polled::default();
        let mut states = Vec::new();
        for id in self.watched.clone() {
            // A block the account may not read is told no editor of its: an editor watching it
            // learns nothing of what makes it, and starts nothing. Asked each poll, so one it
            // may read later is told then.
            if !be_host_stack::access(id).can_view() {
                self.sessions.remove(&id);
                self.errors.remove(&id);
                continue;
            }
            let Some(descriptor) = artifact_of(id) else {
                self.sessions.remove(&id);
                polled.unlinked.push(id);
                continue;
            };
            let mut unsupported = None;
            let mut session = self.sessions.remove(&id);
            if session.is_none() {
                match start(id, &descriptor) {
                    Ok(started) => session = Some(started),
                    Err(error) => unsupported = Some(error),
                }
            }
            let status = session
                .as_mut()
                .map(|session| session.poll(cx, &descriptor.settings));
            if let Some(outcome) = session.as_mut().and_then(|session| session.take_outcome()) {
                match outcome {
                    Ok(()) => {
                        self.errors.remove(&id);
                    }
                    Err(error) => {
                        self.errors.insert(id, error);
                    }
                }
            }
            states.push(state_of(
                id,
                &descriptor,
                status.as_ref(),
                self.errors.get(&id).cloned(),
                session
                    .as_ref()
                    .is_some_and(|session| session.regenerating()),
                unsupported,
            ));
            if matches!(status, Some(ArtifactStatus::Described(_))) {
                polled.described.push(id);
            }
            if let Some(session) = session {
                self.sessions.insert(id, session);
            }
        }
        self.states = states;
        polled
    }

    /// Makes the artifact `block` again, with the settings it keeps.
    pub fn regenerate<C: ?Sized>(&mut self, block: Uuid)
    where
        S: ArtifactSession<C>,
    {
        if !may_change(block) {
            return;
        }
        let data = artifact_of(block).map(|artifact| artifact.settings);
        if let (Some(data), Some(session)) = (data, self.sessions.get_mut(&block)) {
            session.regenerate(&data);
            self.errors.remove(&block);
        }
    }

    /// Keeps `data` as the artifact `block`'s settings and makes it again with them.
    pub fn store_settings<C: ?Sized>(&mut self, block: Uuid, data: Vec<u8>)
    where
        S: ArtifactSession<C>,
    {
        let Some(descriptor) = artifact_of(block).filter(|_| may_change(block)) else {
            return;
        };
        set_artifact(
            block,
            Some(be_block_content::Artifact {
                settings: data.clone(),
                ..descriptor
            }),
        );
        if let Some(session) = self.sessions.get_mut(&block) {
            session.regenerate(&data);
        }
        self.errors.remove(&block);
    }

    /// Unlinks the artifact `block` from its source: it keeps what was made.
    pub fn unlink(&mut self, block: Uuid) {
        if !may_change(block) {
            return;
        }
        set_artifact(block, None);
        self.errors.remove(&block);
    }
}

/// What a poll found (`Artifacts::poll`).
#[derive(Default)]
pub struct Polled {
    /// The blocks that are no artifact any more, whose sessions went.
    pub unlinked: Vec<Uuid>,
    /// The blocks whose exporters described them.
    pub described: Vec<Uuid>,
}

/// The state the editors watching the artifact `id` are told: what its exporter said of it
/// (`status`, none while its session could not start, for `unsupported`), why making it again
/// last failed (`error`), and whether it is being made again.
pub fn state_of(
    id: Uuid,
    descriptor: &be_block_content::Artifact,
    status: Option<&ArtifactStatus>,
    error: Option<String>,
    regenerating: bool,
    unsupported: Option<String>,
) -> be_sdk_api::ArtifactState {
    let mut state = be_sdk_api::ArtifactState {
        block_id: id.into_bytes(),
        source_type: descriptor.source_type.into_bytes(),
        source: descriptor.source.into_bytes(),
        summary: None,
        error,
        regenerating,
    };
    match status {
        Some(ArtifactStatus::Described(summary)) => state.summary = Some(summary.clone()),
        Some(ArtifactStatus::Failed(error)) => state.error = Some(error.clone()),
        Some(ArtifactStatus::Starting) => {}
        None => state.error = Some(unsupported.unwrap_or_default()),
    }
    state
}

/// The app and editor that make an artifact of a `source_type` block with its exporter
/// `exporter` among the apps staged (`manifests`): the type's default editor, if its manifest
/// declares that exporter.
pub fn artifact_editor(
    manifests: &[std::sync::Arc<be_sdk_manifest::AppManifest>],
    source_type: Uuid,
    exporter: &str,
) -> Result<(std::sync::Arc<be_sdk_manifest::AppManifest>, Uuid), String> {
    let (app, editor) = manifests
        .iter()
        .find_map(|app| {
            let editor = app
                .editors
                .iter()
                .find(|editor| editor.edits == be_sdk_api::Edits::Type(source_type.into_bytes()))?;
            Some((app, editor))
        })
        .ok_or_else(|| format!("unsupported dynamic artifact source type {source_type}"))?;
    match editor.exporter(exporter) {
        Some(_) => Ok((std::sync::Arc::clone(app), Uuid::from_bytes(editor.id))),
        None => Err(format!("these blocks are not exported as \"{exporter}\"")),
    }
}

/// Whether the account may make the artifact `block` again, change its settings or unlink it,
/// which edit the block: at the access the stack lists it at, or simulates (`access`). Its
/// editors show it read-only all the same, since what it holds is made from its source.
pub fn may_change(block: Uuid) -> bool {
    be_host_stack::access(block).can_edit()
}

/// The access an editor of `block` is told it has (be-host's `editor_access` caps it alike): at
/// most the account's (`be_host_stack::access`, under any simulated), and at most View for an
/// artifact, which its exporter makes.
pub fn editor_access(block: Uuid) -> be_block_graph::Access {
    let access = be_host_stack::access(block);
    match artifact_of(block) {
        Some(_) => access.min(be_block_graph::Access::View),
        None => access,
    }
}

/// The artifact `id` is, as the stack lists it: what makes it, and from what.
pub fn artifact_of(id: Uuid) -> Option<be_block_content::Artifact> {
    be_host_stack::node(id)?
        .metadata
        .get(&be_block_content::ARTIFACT)
}

/// Says `id` is the artifact `artifact`, or none: an unlinked block keeps what was made, and no
/// longer says what made it.
pub fn set_artifact(id: Uuid, artifact: Option<be_block_content::Artifact>) {
    let mut defined = vec![be_block_content::ARTIFACT.definition(artifact.as_ref())];
    if artifact.is_none() {
        defined.push(be_block_content::ARTIFACT_MADE.definition(None));
    }
    be_host_stack::define(id, defined);
}

#[cfg(test)]
mod tests;
