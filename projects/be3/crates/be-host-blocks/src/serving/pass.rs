//! A pass over an app's instances (`Serving::pass`): what the host stack changed reaches them,
//! an editor whose access crossed Join opens again as the other kind, and each instance is
//! opened and told what changed.

use be_lib_stable_hash::HashMap;
use be_sdk_api::EditorInstanceId;
use be_sdk_app_host::calls::{AppCall, Outbound};
use uuid::Uuid;

use super::{
    ContentLink, InstanceBlocks, InstanceRole, Serving, ServingHost, Telling, own_content_type,
};

impl Serving {
    /// One pass over the app's instances: what to send the app, in order. What a host channel
    /// carried waits in the stack, which bounds it, until the instance `listens` for more.
    pub fn pass(
        &mut self,
        host: &impl ServingHost,
        listens: &dyn Fn(EditorInstanceId) -> bool,
    ) -> Vec<Outbound> {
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
            && std::mem::take(&mut self.block_types_due)
        {
            let debug_templates = block_types.debug_templates.clone();
            let block_types = block_types.catalog.clone();
            opened.push(Outbound::App(AppCall::BlockTypes(block_types)));
            opened.push(Outbound::App(AppCall::DebugTemplates(debug_templates)));
        }
        // An editor whose block's access crossed between Join and View opens again as the
        // other kind: closed at the app first, once, before anything else is sent it.
        for instance in &instances {
            opened.extend(self.switch_kind(host, *instance));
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
            let Some((client_id, (account, organization))) = client else {
                continue;
            };
            let listening = self.shares_channel(instance).all(listens);
            self.tell(
                host,
                Telling {
                    instance,
                    client: (client_id, account, organization),
                    graph_moved,
                    contacts_moved,
                    listening,
                },
                &mut channel_news,
                &mut opened,
            );
        }
        opened
    }

    /// `instance`, and every other editor here that joins the host channel it joins: news of it
    /// is taken once, for all of them.
    fn shares_channel(
        &self,
        instance: EditorInstanceId,
    ) -> impl Iterator<Item = EditorInstanceId> + '_ {
        let joins = |blocks: &InstanceBlocks| match blocks.role {
            InstanceRole::Editor(_, block) if blocks.joined => Some(block.id),
            _ => None,
        };
        let channel = self.blocks.get(&instance).and_then(joins);
        self.blocks
            .iter()
            .filter(move |(other, blocks)| {
                **other == instance || channel.is_some() && joins(blocks) == channel
            })
            .map(|(other, _)| *other)
    }

    /// Forgets what a run of the app had of `instance` once the app no longer has it open (it
    /// was closed there to open as another kind), so it is opened again and sent its content,
    /// blocks, keyboard focus and children's statuses afresh.
    fn forget_run_of(&mut self, host: &impl ServingHost, instance: EditorInstanceId) {
        let Some(blocks) = self.blocks.get_mut(&instance) else {
            return;
        };
        blocks.state.opened = false;
        blocks.state.said = Default::default();
        blocks.state.context = None;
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
            self.early_shows.remove(&instance);
            self.owners.retain(|_, owner| *owner != instance);
            self.forget_run_of(host, instance);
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
