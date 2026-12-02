//! A pass over an app's instances (`Serving::pass`): what the host stack changed reaches them,
//! an editor whose access crossed Join opens again as the other kind, and each instance is
//! opened and told what changed, as far as its screens (`Screens`) let it be.

use be_lib_stable_hash::HashMap;
use be_sdk_api::{ChildStatus, EditorInstanceId};
use be_sdk_app_host::calls::{AppCall, Outbound};
use uuid::Uuid;

use super::{
    ContentLink, InstanceRole, ServedEvent, Serving, ServingHost, Telling, own_content_type,
};

/// What a pass asks of the screens the host keeps of an app's instances, which a root's host
/// keeps none of.
pub trait Screens {
    /// `instance`'s run at its app ended and it opens again: what the run had of its screens
    /// goes, as it is to hear everything afresh.
    fn forget_run(&mut self, app_id: &str, instance: EditorInstanceId);
    /// What only its screens know that the pass tells `instance`, or `None` to tell it
    /// nothing in this pass.
    fn telling(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        opened: bool,
    ) -> Option<ScreenTelling>;
    /// The pass told `instance`.
    fn told(&mut self, instance: EditorInstanceId);
}

/// What only the screens know that a pass tells an instance (`Screens::telling`).
pub struct ScreenTelling {
    /// The statuses its screens last reported of the children it placed, which it hears again
    /// as it opens.
    pub screen_statuses: Vec<ChildStatus>,
    /// Whether it is visible to others (`editor-event.presence`), read only as it opens.
    pub presence: bool,
    /// Whether one of its views presents.
    pub presenting: bool,
    /// Whether a root serves it, whose screen requests it asks of the app itself: its view goes
    /// as an event (`editor-event.view-changed`), not with screens be-host asks for.
    pub forwarded: bool,
}

impl Serving {
    /// One pass over the app's instances: what to send the app, in order.
    pub fn pass(&mut self, host: &impl ServingHost, screens: &mut impl Screens) -> Vec<Outbound> {
        let client = self
            .client
            .map(|client_id| (client_id, be_host_stack::identity().unwrap_or_default()));
        let mut instances: Vec<_> = self.blocks.keys().copied().collect();
        instances.sort_by_key(|instance| instance.0);
        let changes = self.stack_changes.take();
        self.touch(&changes);
        let graph_moved = changes.graph;
        if graph_moved {
            self.settle_openings();
        }
        let contacts_moved = changes.contacts;
        // What each joined block's host channel did, taken once in this pass for every editor
        // that joins it.
        let mut channel_news: HashMap<Uuid, Vec<be_sdk_api::blocks::ChannelEvent>> =
            HashMap::default();
        let mut opened = Vec::new();
        self.relaying.clear();
        if let Some(block_types) = &self.block_types
            && let Some(program_editors) = self.program_editors.take()
        {
            let debug_templates = block_types.debug_templates.clone();
            let mut block_types = block_types.catalog.clone();
            block_types.editors.extend(program_editors);
            opened.push(Outbound::App(AppCall::BlockTypes(block_types)));
            opened.push(Outbound::App(AppCall::DebugTemplates(debug_templates)));
        }
        // An editor whose block's access crossed between Join and View opens again as the
        // other kind: closed at the app first, once, before anything else is sent it.
        for instance in &instances {
            opened.extend(self.switch_kind(host, screens, *instance));
        }
        for instance in instances {
            let Some(blocks) = self.blocks.get(&instance) else {
                continue;
            };
            if let InstanceRole::Editor(_, block) = blocks.role {
                be_host_stack::want_channel(
                    be_host_stack::Owner::Editor(instance.0),
                    blocks.joined.then_some(block.id),
                );
            }
            be_host_stack::want(be_host_stack::Owner::Editor(instance.0), blocks.wants());
            be_host_stack::want_searches(
                be_host_stack::Owner::Editor(instance.0),
                blocks.search_asks(),
            );
            be_host_stack::want_versions(
                be_host_stack::Owner::Editor(instance.0),
                blocks.versions_wanted(),
            );
            let Some(screen) = screens.telling(instance, blocks.role, blocks.state.opened) else {
                continue;
            };
            let Some((client_id, (account, organization))) = client else {
                continue;
            };
            self.tell(
                host,
                Telling {
                    instance,
                    client: (client_id, account, organization),
                    graph_moved,
                    contacts_moved,
                    screen_statuses: screen.screen_statuses,
                    presence: screen.presence,
                    presenting: screen.presenting,
                    forwarded: screen.forwarded,
                },
                &mut channel_news,
                &mut opened,
            );
            screens.told(instance);
        }
        opened
    }

    /// The app restarted (`Runtime::restart`): what the old run had of its instances goes, so
    /// the new run is sent their content, blocks, keyboard focus and children's statuses again.
    pub fn reopen(&mut self, host: &impl ServingHost, screens: &mut impl Screens) {
        self.program_editors.again();
        let instances: Vec<_> = self.blocks.keys().copied().collect();
        for instance in instances {
            self.forget_run_of(host, screens, instance);
        }
        self.forget_services();
        self.owners.clear();
        self.accepted.clear();
        self.epoch += 1;
    }

    /// Forgets what a run of the app had of `instance` once the app no longer has it open (it
    /// restarted, or the instance was closed there to open as another kind), so it is opened
    /// again and sent its content, blocks, keyboard focus and children's statuses afresh.
    fn forget_run_of(
        &mut self,
        host: &impl ServingHost,
        screens: &mut impl Screens,
        instance: EditorInstanceId,
    ) {
        let Some(blocks) = self.blocks.get_mut(&instance) else {
            return;
        };
        blocks.state.opened = false;
        for request in blocks.state.renders.drain() {
            host.emit(
                &self.app_id,
                instance,
                ServedEvent::Rendered {
                    request,
                    body: None,
                },
            );
        }
        blocks.state.deferred.clear();
        screens.forget_run(&self.app_id, instance);
        blocks.state.reported_focus = None;
        blocks.state.reported_editable = None;
        blocks.state.reported_hosting = None;
        blocks.state.reported_presenting = false;
        blocks.state.published.forget_reported();
        blocks.forget_run(host, &self.app_id, instance);
    }

    /// Opens an editor again as a Join member (`opening-kind.join`, no content) once its
    /// block's access fell to Join, or as an ordinary editor once it rose from it: closed at the
    /// app if it was open there, with all an app's close ends (its services, waiting
    /// messages, early shows, the screens it announced) forgotten, as closing forgets them,
    /// but the instance kept, so the next pass opens it again.
    fn switch_kind(
        &mut self,
        host: &impl ServingHost,
        screens: &mut impl Screens,
        instance: EditorInstanceId,
    ) -> Vec<Outbound> {
        let Some(served) = self.blocks.get(&instance) else {
            return Vec::new();
        };
        let InstanceRole::Editor(_, block) = served.role else {
            return Vec::new();
        };
        let joined = be_host_stack::access(block.id) == be_block_graph::Access::Join;
        if joined == served.joined {
            return Vec::new();
        }
        let was_open = served.state.opened;
        let mut closed = Vec::new();
        if was_open {
            closed.push(Outbound::Close(instance));
            self.withdraw_all(instance);
            self.waiting.remove(&instance);
            self.early_shows.remove(&instance);
            self.owners.retain(|_, owner| *owner != instance);
            self.forget_run_of(host, screens, instance);
        }
        let Some(blocks) = self.blocks.get_mut(&instance) else {
            return closed;
        };
        let shown = blocks.shown_on(block.id);
        if let Some(link) = blocks.content.as_mut() {
            link.detach(instance, &self.app_id, block.id, &shown);
        }
        blocks.shown.retain(|(on, _)| *on != block.id);
        blocks.joined = joined;
        blocks.content = match joined {
            true => None,
            false => own_content_type(block).map(ContentLink::new),
        };
        closed
    }
}
