//! What a pass opens an instance with and tells it (`Serving::tell`).

use be_host_stack::Device;
use be_lib_stable_hash::HashMap;
use be_sdk_api::blocks::ChannelEvent;
use be_sdk_api::shell_types::EditorEvent;
use be_sdk_api::{
    EditorContext, EditorInstanceId, OpenArtifact, OpenBlock, OpenCreation, OpenExport, OpenHost,
    OpenJoin, OpenRename, Opening, OpeningKind,
};
use be_sdk_app_host::blocks::Subject;
use be_sdk_app_host::calls::{EditorCall, Outbound};
use uuid::Uuid;

use super::{EditorBlock, InstanceRole, Serving, ServingHost, head_value};

/// What a pass tells one instance (`Serving::tell`).
pub struct Telling<'a> {
    pub instance: EditorInstanceId,
    /// The device it opens for.
    pub device: &'a Device,
    /// The account and the organization it opens for.
    pub identity: (Uuid, Uuid),
    pub graph_moved: bool,
    pub contacts_moved: bool,
    /// Whether it took what happened before, and so is told what its block's host channel carried
    /// since.
    pub listening: bool,
}

impl Serving {
    /// Opens `instance` in its app once, then tells it what changed since the last pass: what
    /// the host says of it (`EditorContext`), its block's members and host channel, the answers
    /// to its watches and the interfaces it watches.
    pub fn tell(
        &mut self,
        host: &impl ServingHost,
        telling: Telling<'_>,
        channel_news: &mut HashMap<Uuid, Vec<ChannelEvent>>,
        out: &mut Vec<Outbound>,
    ) {
        let Telling {
            instance,
            device,
            identity: (account, organization),
            graph_moved,
            contacts_moved,
            listening,
        } = telling;
        let scope = self.scope(instance);
        let focus = &self.focus;
        let published = &self.published;
        let Some(blocks) = self.blocks.get_mut(&instance) else {
            return;
        };
        let fresh = !blocks.state.opened;
        let stale = std::mem::take(&mut blocks.stale);
        let held = blocks.state.context.as_ref();
        let editable = match &blocks.role {
            InstanceRole::Editor(..) if blocks.joined => false,
            InstanceRole::Editor(_, block) | InstanceRole::Host(_, block) => match held {
                Some(held) if !stale && !graph_moved => held.editable,
                _ => be_host_stack::access(block.id).can_edit(),
            },
            // What a dialog shows is its own until it is accepted.
            _ => true,
        };
        let context = EditorContext {
            editable,
            // An editor of a block is opened to be shown: its block's others see it from the
            // first.
            presence: matches!(blocks.role, InstanceRole::Editor(..)),
            focus: focus.clone(),
            hosting: match blocks.role {
                InstanceRole::Editor(_, block) => host.hosting(block.id),
                _ => be_sdk_api::blocks::HostingHere::No,
            },
            artifact: blocks.state.settings.clone(),
        };
        let told = blocks.state.context.replace(context.clone());
        if fresh {
            blocks.state.opened = true;
            let account_id = account.into_bytes();
            let organization_id = organization.into_bytes();
            let (editor, kind) = match blocks.role.clone() {
                InstanceRole::Editor(editor, block) if blocks.joined => (
                    editor,
                    OpeningKind::Join(OpenJoin {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        page_origin: host.page_origin(),
                        host_palette: host.host_draws_palette(),
                    }),
                ),
                InstanceRole::Editor(editor, block) => (
                    editor,
                    OpeningKind::Block(OpenBlock {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        view_block: block.view_block.map(Uuid::into_bytes),
                        page_origin: host.page_origin(),
                        host_palette: host.host_draws_palette(),
                    }),
                ),
                InstanceRole::Host(editor, block) => (
                    editor,
                    OpeningKind::Host(OpenHost {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                    }),
                ),
                InstanceRole::Picker(editor) => {
                    (editor, OpeningKind::Picker(host.picker(instance)))
                }
                InstanceRole::Rename(editor, block, sheet) => (
                    editor,
                    OpeningKind::Rename(OpenRename {
                        block_id: block.into_bytes(),
                        sheet,
                    }),
                ),
                InstanceRole::Creation(editor, template) => (
                    editor,
                    OpeningKind::Creation(OpenCreation {
                        template: template.to_string(),
                    }),
                ),
                InstanceRole::Artifact(editor, block, source) => (
                    editor,
                    OpeningKind::Artifact(open_artifact(block, source, &blocks.state.exporter)),
                ),
                InstanceRole::ArtifactSettings(editor, block, source) => (
                    editor,
                    OpeningKind::ArtifactSettings(open_artifact(
                        block,
                        source,
                        &blocks.state.exporter,
                    )),
                ),
                InstanceRole::Export(editor, block) => (
                    editor,
                    OpeningKind::Export(OpenExport {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        // Asked before it is placed (`AppPicker::export`), and forgotten
                        // only as it closes.
                        request: host
                            .export_request(instance)
                            .expect("an Export dialog instance is told what it runs"),
                    }),
                ),
            };
            out.push(Outbound::Open(Box::new(Opening {
                instance,
                editor: editor.into_bytes(),
                account_id,
                organization_id,
                client_id: device.client.into_bytes(),
                settings: (device.settings.iter())
                    .map(|(block, block_type)| (block.into_bytes(), block_type.into_bytes()))
                    .collect(),
                offers_share: !be_host_stack::is_local(),
                kind,
                context,
            })));
            let mut statuses: Vec<_> = blocks
                .state
                .statuses
                .values()
                .flat_map(|reported| reported.values().cloned())
                .collect();
            statuses.sort_by_key(|status| status.child.0);
            if !statuses.is_empty() {
                out.push(Outbound::Editor(
                    instance,
                    EditorCall::ChildStatuses(statuses),
                ));
            }
        } else if told.as_ref() != Some(&context) {
            out.push(Outbound::Editor(
                instance,
                EditorCall::Context(Box::new(context)),
            ));
        }
        self.relaying.insert(instance);
        if stale || graph_moved {
            blocks.reattach(instance, &self.app_id);
        }
        // A host component hears its block's host channel members come, speak and go
        // (projects/be3/guides/blocks/hosted.md, "Hosting"), as the stack admits them.
        // Taken on every pass it reaches, so news queued while it was skipped (no
        // connection yet) or has yet to take what came before waits for it.
        if let InstanceRole::Host(_, block) = blocks.role
            && listening
        {
            for event in be_host_stack::take_member_events(block.id) {
                out.push(Outbound::Event(instance, EditorEvent::Member(event)));
            }
        }
        // A Join member hears its block's host channel open, close and carry what the host
        // says. For one that comes while it is open, or fell behind, it opens there, and the host
        // is asked for the state.
        if let InstanceRole::Editor(_, block) = blocks.role
            && blocks.joined
        {
            let events = channel_news
                .entry(block.id)
                .or_insert_with(|| be_host_stack::take_channel_events(block.id));
            for event in events.iter() {
                blocks.channel.hear(event.clone());
            }
            if listening {
                for event in blocks.channel.take() {
                    out.push(Outbound::Event(instance, EditorEvent::Channel(event)));
                }
            }
            if let Some(hosted_by) = be_host_stack::channel_host(block.id)
                && blocks.channel.follow(hosted_by)
            {
                be_host_stack::tell_host(block.id, Vec::new());
            }
        }
        blocks.offer_blocks(scope);
        blocks.offer_searches(scope);
        if stale {
            blocks.offer_version();
        }
        if stale || graph_moved || contacts_moved {
            blocks.offer_members(instance, self.epoch, &self.mail.names_reads.1);
        }
        if stale || graph_moved {
            blocks.offer_histories();
            let mut heads = Vec::new();
            blocks.heads.request(
                instance,
                self.epoch,
                &self.mail.head_reads.1,
                |block, head| {
                    heads.push((block, head));
                },
            );
            for (block, head) in heads {
                blocks.held.offer(Subject::Head(block), &head_value(head));
            }
        }
        if stale || graph_moved {
            blocks.name_content();
        }
        let mut reported = Vec::new();
        blocks.state.published.report(
            instance,
            self.shell == Some(instance),
            published,
            &mut reported,
        );
        out.extend(reported);
    }
}

/// The artifact `block` as an editor opens on it: made from `source` by the exporter `exporter`.
fn open_artifact(block: EditorBlock, source: Uuid, exporter: &str) -> OpenArtifact {
    OpenArtifact {
        block_id: block.id.into_bytes(),
        block_type: block.block_type.into_bytes(),
        source: source.into_bytes(),
        exporter: exporter.to_owned(),
    }
}
