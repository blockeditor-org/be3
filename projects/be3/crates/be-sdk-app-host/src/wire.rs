//! One app's connection, from the host that runs it: what the host sends it (`AppCall`, the
//! editors it opens and closes) and what it hears back (`Heard`), with the watches it serves the
//! app itself. What the app asks for an editor is on that editor's own (`EditorWire`).
use be_lib_stable_hash::{HashMap, HashSet};
use std::collections::BTreeMap;

use crate::calls::{AppCall, Heard};
use be_sdk_api::Catalog;
use be_sdk_api::DebugTemplate;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::Fonts;
use be_sdk_api::HelloAccepted;
use be_sdk_api::InputBatch;
use be_sdk_api::Preferences;
use be_sdk_api::Watch;
use be_sdk_api::app::embed as app;
use be_sdk_api::app::embed::Editor;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::debug::paintings::embed as paintings;
use be_sdk_api::editor_app as embed;
use be_sdk_api::host::embed::Call;
use be_sdk_api::ops::Connection;
use be_sdk_api::ops::Incoming;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Reply;
use be_sdk_api::ops::Side;
use be_sdk_api::ops::Started;
use be_sdk_api::ops::Ticket;
use be_sdk_api::shell::embed::Call as ShellCall;

pub struct Wire {
    connection: Connection,
    connecting: Option<Reply<be_sdk_api::HelloAccepted>>,
    editors: HashMap<EditorInstanceId, Editor>,
    /// The editors open in it that the host shows, whose calls of the shell it answers.
    shown: HashSet<EditorInstanceId>,
    /// The editors it closed whose close the app has yet to answer (`Heard::Closed`).
    closing: HashMap<OpId, EditorInstanceId>,
    answers: BTreeMap<OpId, Awaited>,
    painting: HashMap<OpId, Ticket<Vec<u8>>>,
    preferences: Watch<Preferences>,
    utc_offset: Watch<i32>,
    fonts: Watch<Fonts>,
    input: Watch<Vec<InputBatch>>,
    block_types: Watch<Catalog>,
    debug_templates: Watch<Vec<DebugTemplate>>,
    /// Answers to the calls an app makes without waiting on them (`layout`,
    /// `laid-out`, `frame-needed`, `missing-characters`). They go with the next
    /// thing sent to the app rather than alone, since an answer alone would step
    /// the app for nothing: each frame it draws sends `laid-out`. Every other call
    /// the host answers as soon as it can.
    acks: Vec<Reply<()>>,
}

enum Awaited {
    Draw,
    PutAway,
    Shutdown,
}

impl Default for Wire {
    fn default() -> Self {
        Self {
            connection: Connection::new(Side::Host),
            connecting: None,
            editors: HashMap::default(),
            shown: HashSet::default(),
            closing: HashMap::default(),
            answers: BTreeMap::new(),
            painting: HashMap::default(),
            preferences: Watch::default(),
            utc_offset: Watch::default(),
            fonts: Watch::default(),
            input: Watch::default(),
            block_types: Watch::default(),
            debug_templates: Watch::default(),
            acks: Vec::new(),
        }
    }
}

impl Wire {
    pub fn accept(&mut self, accepted: &HelloAccepted) {
        if let Some(reply) = self.connecting.take() {
            reply.send(&mut self.connection, accepted);
        }
    }

    pub fn shutdown(&mut self) {
        let done = app::shutdown(&mut self.connection);
        self.answers.insert(done.op(), Awaited::Shutdown);
    }

    /// Opens an editor in the app as `instance`, which reads what it opens as from what serves
    /// it under the grant `grant`. One the host shows nowhere (`shown` false) has no shell
    /// around it, and what it tells one is refused.
    pub fn open(&mut self, instance: EditorInstanceId, grant: String, shown: bool) {
        if shown {
            self.shown.insert(instance);
        }
        let editor = Editor::new(&mut self.connection, instance, grant);
        self.editors.insert(instance, editor);
    }

    /// Closes the editor `instance`, heard once the app sent the last of what the editor had to
    /// say (`Heard::Closed`).
    pub fn close(&mut self, instance: EditorInstanceId) {
        self.shown.remove(&instance);
        if let Some(editor) = self.editors.remove(&instance) {
            self.closing.insert(editor.op(), instance);
            editor.resource_drop(&mut self.connection);
        }
    }

    pub fn send(&mut self, calls: impl IntoIterator<Item = AppCall>) {
        for call in calls {
            self.call(call);
        }
    }

    fn call(&mut self, call: AppCall) {
        let connection = &mut self.connection;
        match call {
            AppCall::Preferences(preferences) => {
                self.preferences.change(connection, |_| preferences);
            }
            AppCall::UtcOffset(seconds) => self.utc_offset.change(connection, |_| seconds),
            AppCall::Fonts(fonts) => self.fonts.change(connection, |held| merged(held, fonts)),
            AppCall::Input(batch) => self.input.change(connection, |held| {
                let mut batches = held.unwrap_or_default();
                InputBatch::queue(&mut batches, batch);
                batches
            }),
            AppCall::Screens(screens) => {
                app::screens(connection, screens);
            }
            AppCall::Configure(serial) => {
                app::configure(connection, serial);
            }
            AppCall::Draw {
                now_micros,
                wall_micros,
            } => {
                let drawn = app::draw(connection, now_micros, wall_micros);
                self.answers.insert(drawn.op(), Awaited::Draw);
            }
            AppCall::BlockTypes(catalog) => self.block_types.change(connection, |_| catalog),
            AppCall::DebugTemplates(templates) => {
                self.debug_templates.change(connection, |_| templates)
            }
            AppCall::RunAction { view, id, anchor } => {
                app::run_action(connection, view, id, anchor);
            }
            AppCall::NodeAction { screen, request } => {
                app::node_action(connection, screen, request);
            }
            AppCall::Surface(instance, event) => {
                app::surface_event(connection, instance, event);
            }
            AppCall::PutAway => {
                let put_away = app::put_away(connection);
                self.answers.insert(put_away.op(), Awaited::PutAway);
            }
            AppCall::Paintings => {
                let painted = paintings::paintings(connection);
                self.painting.insert(painted.op(), painted);
            }
        }
    }

    pub fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        // Acks never wait long: every frame the host asks for, and shutting
        // down, sends the app something. Nothing in the app waits on them; they
        // only close the ops it left open.
        if self.connection.has_outbound() {
            for ack in self.acks.drain(..) {
                ack.send(&mut self.connection, &());
            }
        }
        self.connection.take_outbound()
    }

    pub fn holds_input(&self) -> bool {
        self.input.holding()
    }

    pub fn has_outbound(&self) -> bool {
        self.connection.has_outbound()
    }

    /// Takes a frame the app sent. The app protocol's interfaces carry no secret (none takes a
    /// `ZeroesOnDrop` argument), so it does not zero it.
    pub fn receive(&mut self, frame: &[u8], heard: &mut Vec<Heard>) -> Result<(), String> {
        self.connection
            .receive(frame)
            .map_err(|error| format!("the app sent a frame that did not decode: {error}"))?;
        while let Some(event) = self.connection.next_event() {
            match event {
                Incoming::Started(started) => self.started(started, heard)?,
                Incoming::Completed { op, outcome } => self.completed(op, outcome, heard)?,
                Incoming::Canceled { op } => {
                    self.block_types.closed(op);
                    self.debug_templates.closed(op);
                    self.preferences.closed(op);
                    self.utc_offset.closed(op);
                    self.fonts.closed(op);
                    self.input.closed(op);
                    self.connection
                        .complete(op, Outcome::Err(OpError::Canceled));
                }
                Incoming::Yielded { .. } | Incoming::Credited { .. } => {}
            }
        }
        Ok(())
    }

    fn completed(
        &mut self,
        op: OpId,
        outcome: Outcome,
        heard: &mut Vec<Heard>,
    ) -> Result<(), String> {
        if let Some(instance) = self.closing.remove(&op) {
            heard.push(Heard::Closed(instance));
            return Ok(());
        }
        if let Some(painted) = self.painting.remove(&op) {
            heard.push(Heard::Paintings(
                painted.decode(outcome).unwrap_or_default(),
            ));
            return Ok(());
        }
        match (self.answers.remove(&op), outcome) {
            (Some(Awaited::Draw), Outcome::Ok(bytes)) => {
                let commit = be_sdk_api::ops::decode::<be_sdk_api::PresentCommit>(&bytes)
                    .ok_or("the app answered a draw with a present that did not decode")?;
                heard.push(Heard::Presented(commit));
            }
            (Some(Awaited::PutAway), Outcome::Ok(_)) => heard.push(Heard::PutAway),
            (Some(Awaited::Shutdown), Outcome::Ok(_)) => heard.push(Heard::ShutDown),
            (Some(_), Outcome::Err(error)) => heard.push(Heard::Unanswered(format!(
                "the app did not answer: {error:?}"
            ))),
            (None, _) => {}
        }
        Ok(())
    }

    fn started(&mut self, started: Started, heard: &mut Vec<Heard>) -> Result<(), String> {
        let op = started.op;
        let connection = &mut self.connection;
        let call = match embed::Call::accept(connection, started) {
            None => return Ok(()),
            Some(embed::Call::Host(call)) => call,
            Some(embed::Call::Shell(ShellCall::Tell {
                reply,
                instance,
                messages,
            })) if self.shown.contains(&instance) => {
                reply.send(connection, &());
                heard.push(Heard::Told(instance, messages));
                return Ok(());
            }
            Some(embed::Call::Shell(ShellCall::BlockTypesWatchNew { resource })) => {
                self.block_types.opened(resource.op());
                return Ok(());
            }
            Some(embed::Call::Shell(ShellCall::BlockTypesWatchNext { reply, .. })) => {
                self.block_types.next(connection, reply);
                return Ok(());
            }
            Some(embed::Call::Debug(DebugCall::DebugTemplatesWatchNew { resource })) => {
                self.debug_templates.opened(resource.op());
                return Ok(());
            }
            Some(embed::Call::Debug(DebugCall::DebugTemplatesWatchNext { reply, .. })) => {
                self.debug_templates.next(connection, reply);
                return Ok(());
            }
            // An editor's, asked under no editor's grant, or of a shell it has none of.
            Some(_) => {
                connection.complete(op, Outcome::Err(OpError::Denied));
                return Ok(());
            }
        };
        match call {
            Call::Connect { reply, hello } => {
                self.connecting = Some(reply);
                heard.push(Heard::Hello(hello));
            }
            Call::Layout { reply, layout } => {
                self.acks.push(reply);
                heard.push(Heard::Layout(layout));
            }
            Call::LaidOut { reply, commit } => {
                self.acks.push(reply);
                commit
                    .validate()
                    .map_err(|error| format!("the app laid out a frame it may not: {error}"))?;
                heard.push(Heard::LaidOut(Box::new(commit)));
            }
            Call::FrameNeeded { reply } => {
                self.acks.push(reply);
                heard.push(Heard::FrameNeeded);
            }
            Call::MissingCharacters { reply, characters } => {
                self.acks.push(reply);
                heard.push(Heard::MissingCharacters(characters));
            }
            Call::PreferencesWatchNew { resource } => self.preferences.opened(resource.op()),
            Call::PreferencesWatchNext { reply, .. } => self.preferences.next(connection, reply),
            Call::UtcOffsetWatchNew { resource } => self.utc_offset.opened(resource.op()),
            Call::UtcOffsetWatchNext { reply, .. } => self.utc_offset.next(connection, reply),
            Call::FontsWatchNew { resource } => self.fonts.opened(resource.op()),
            Call::FontsWatchNext { reply, .. } => self.fonts.next(connection, reply),
            Call::InputNew { resource } => self.input.opened(resource.op()),
            Call::InputNext { reply, .. } => self.input.next(connection, reply),
        }
        Ok(())
    }
}

fn merged(held: Option<Fonts>, fonts: Fonts) -> Fonts {
    match held {
        Some(mut held) if !fonts.replace => {
            held.faces.extend(fonts.faces);
            held
        }
        _ => fonts,
    }
}

#[cfg(test)]
mod tests;
