//! What a pass opens an instance with and tells it (`Serving::tell`).

use be_lib_stable_hash::HashMap;
use be_sdk_api::app::EditorEvent;
use be_sdk_api::{
    ChildStatus, EditorInstanceId, OpenArtifact, OpenBlock, OpenCreation, OpenExport, OpenHost,
    OpenJoin, OpenRename, Opening, OpeningKind,
};
use be_sdk_app_host::blocks::Subject;
use be_sdk_app_host::calls::{EditorCall, Outbound};
use uuid::Uuid;

use super::{InstanceRole, Serving, ServingHost, head_value};

/// What a pass tells one instance (`Serving::tell`), with what only the screens know.
pub struct Telling {
    pub instance: EditorInstanceId,
    /// The device, account and organization it opens for.
    pub client: (Uuid, Uuid, Uuid),
    pub graph_moved: bool,
    pub contacts_moved: bool,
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
    /// Opens `instance` in its app once, then tells it what changed since the last pass: what
    /// waited for it to open, whether it may edit, its block's members, hosting and host
    /// channel, the answers to its watches, the focus, whether it presents and the interfaces
    /// it watches.
    pub fn tell(
        &mut self,
        host: &impl ServingHost,
        telling: Telling,
        channel_news: &mut HashMap<Uuid, Vec<be_sdk_api::blocks::ChannelEvent>>,
        out: &mut Vec<Outbound>,
    ) {
        let Telling {
            instance,
            client: (client_id, account, organization),
            graph_moved,
            contacts_moved,
            screen_statuses,
            presence,
            presenting,
            forwarded,
        } = telling;
        let scope = self.scope(instance);
        let focus = &self.focus;
        let published = &self.published;
        let Some(blocks) = self.blocks.get_mut(&instance) else {
            return;
        };
        let client_id = client_id.into_bytes();
        let fresh = !blocks.state.opened;
        if !blocks.state.opened {
            blocks.state.opened = true;
            let account_id = account.into_bytes();
            let organization_id = organization.into_bytes();
            let (editor, kind) = match blocks.role {
                InstanceRole::Editor(editor, block) if blocks.joined => {
                    blocks.state.reported_editable = Some(false);
                    (
                        editor,
                        OpeningKind::Join(OpenJoin {
                            block_id: block.id.into_bytes(),
                            block_type: block.block_type.into_bytes(),
                            page_origin: host.page_origin(),
                            host_palette: host.host_draws_palette(),
                        }),
                    )
                }
                InstanceRole::Editor(editor, block) => (
                    editor,
                    OpeningKind::Block(OpenBlock {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        view_block: block.view_block.map(Uuid::into_bytes),
                        editable: {
                            let editable = be_host_stack::access(block.id).can_edit();
                            blocks.state.reported_editable = Some(editable);
                            editable
                        },
                        page_origin: host.page_origin(),
                        host_palette: host.host_draws_palette(),
                    }),
                ),
                InstanceRole::Host(editor, block) => (
                    editor,
                    OpeningKind::Host(OpenHost {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        editable: {
                            let editable = be_host_stack::access(block.id).can_edit();
                            blocks.state.reported_editable = Some(editable);
                            editable
                        },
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
                        template: template.to_owned(),
                    }),
                ),
                InstanceRole::Artifact(editor, block, source) => (
                    editor,
                    OpeningKind::Artifact(OpenArtifact {
                        block_id: block.id.into_bytes(),
                        block_type: block.block_type.into_bytes(),
                        source: source.into_bytes(),
                        exporter: blocks.state.artifact.exporter.clone(),
                        data: blocks.state.artifact.data.clone(),
                    }),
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
                client_id,
                offers_share: !be_host_stack::is_local(),
                kind,
            })));
            let mut statuses: Vec<_> = screen_statuses
                .into_iter()
                .chain(
                    blocks
                        .state
                        .forwarded_statuses
                        .values()
                        .flat_map(|reported| reported.values().cloned()),
                )
                .collect();
            statuses.sort_by_key(|status| status.child.0);
            if !statuses.is_empty() {
                out.push(Outbound::Editor(
                    instance,
                    EditorCall::ChildStatuses(statuses),
                ));
            }
            if presence && blocks.state.presence_visible != Some(true) {
                blocks.state.presence_visible = Some(true);
                out.push(Outbound::Event(instance, EditorEvent::Presence(presence)));
            }
        }
        out.append(&mut blocks.state.deferred);
        self.relaying.insert(instance);
        let stale = std::mem::take(&mut blocks.stale);
        if stale || graph_moved {
            blocks.reattach(instance);
        }
        if let InstanceRole::Editor(_, block) = blocks.role
            && (stale || graph_moved)
        {
            let editable = be_host_stack::access(block.id).can_edit();
            if blocks.state.reported_editable != Some(editable) {
                blocks.state.reported_editable = Some(editable);
                out.push(Outbound::Event(
                    instance,
                    EditorEvent::SetEditable(editable),
                ));
            }
        }
        // A host component hears its block's host channel members come, speak and go
        // (guides/blocks/hosted.md, "Hosting"), as the stack admits them.
        // Taken on every pass it reaches, so news queued while it was skipped (no
        // connection yet) waits for it rather than being passed over.
        if let InstanceRole::Host(_, block) = blocks.role {
            for event in be_host_stack::take_member_events(block.id) {
                out.push(Outbound::Event(instance, EditorEvent::Member(event)));
            }
        }
        // An editor hears whether this device hosts its block, once it is anything but `no`
        // and whenever it changes after.
        if let InstanceRole::Editor(_, block) = blocks.role {
            let hosting = host.hosting(block.id);
            let told = blocks
                .state
                .reported_hosting
                .unwrap_or(be_sdk_api::blocks::HostingHere::No);
            if told != hosting {
                blocks.state.reported_hosting = Some(hosting);
                out.push(Outbound::Event(instance, EditorEvent::Hosting(hosting)));
            }
        }
        // A Join member hears its block's host channel open, close and carry what the host
        // says; one just opened hears first who hosts now.
        if let InstanceRole::Editor(_, block) = blocks.role
            && blocks.joined
        {
            if fresh && let Some(hosted_by) = be_host_stack::channel_host(block.id) {
                out.push(Outbound::Event(
                    instance,
                    EditorEvent::Channel(be_sdk_api::blocks::ChannelEvent::Open(
                        hosted_by.into_bytes(),
                    )),
                ));
            }
            let events = channel_news
                .entry(block.id)
                .or_insert_with(|| be_host_stack::take_channel_events(block.id));
            for event in events.iter() {
                out.push(Outbound::Event(
                    instance,
                    EditorEvent::Channel(event.clone()),
                ));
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
        if blocks.state.reported_focus.as_ref() != Some(focus) {
            blocks.state.reported_focus = Some(focus.clone());
            let (block_id, block_type) = match focus.block {
                Some((block_id, block_type)) => {
                    (Some(block_id.into_bytes()), block_type.into_bytes())
                }
                None => (None, [0; 16]),
            };
            out.push(Outbound::Event(
                instance,
                EditorEvent::FocusChanged(be_sdk_api::shell_types::Focus {
                    block_id,
                    block_type,
                    editor: focus.editor.map(Uuid::into_bytes),
                    via: focus.via.iter().map(|id| id.into_bytes()).collect(),
                }),
            ));
        }
        if presenting != blocks.state.reported_presenting {
            blocks.state.reported_presenting = presenting;
            out.push(Outbound::Event(
                instance,
                EditorEvent::PresentingChanged(presenting),
            ));
        }
        let mut reported = Vec::new();
        blocks.state.published.report(
            instance,
            self.shell == Some(instance),
            published,
            &mut reported,
        );
        out.extend(reported);
        if forwarded && blocks.state.view != blocks.state.reported_view {
            blocks.state.reported_view = blocks.state.view;
            if let Some(view) = blocks.state.view {
                out.push(Outbound::Event(
                    instance,
                    EditorEvent::ViewChanged(be_sdk_api::ViewFrame {
                        view: view.rect,
                        scale: view.scale,
                    }),
                ));
            }
        }
    }
}
