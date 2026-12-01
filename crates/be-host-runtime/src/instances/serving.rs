//! What `Instances` keeps of the serving code (`be_host_blocks::serving`): what it asks of the
//! host (`Outside`, its `ServingHost`), and the calls be-host-runtime makes of it.

use be_host_base::host;
use be_host_blocks::serving::{ServedEvent, ServingHost};
use be_lib_stable_hash::HashSet;
use be_sdk_api::shell_types::{ChildCreation, ClipOffer};
use be_sdk_api::{
    EditorInstanceId,
    embed::{blocks::Call, network::Call as NetworkCall},
    ops::{OpId, Outcome},
};
use be_sdk_app_host::wire::Service;
use uuid::Uuid;

use super::{Instances, OpenRequest};
use crate::{EditorAction, events::InstanceEvent};

/// What `Instances` keeps that the serving code asks of it (`ServingHost`).
#[derive(Default)]
pub(super) struct Outside {
    pub(super) shell: Option<EditorInstanceId>,
    /// Whether the shell said it lays out as on a phone (`set-phone-layout`), as a root's host
    /// hears it of the root's shell (`Forwarded::phone_layout`).
    pub(super) phone_layout: bool,
    pub(super) gone: HashSet<EditorInstanceId>,
}

impl ServingHost for Outside {
    fn emit(&self, app_id: &str, instance: EditorInstanceId, event: ServedEvent) {
        let event = match event {
            ServedEvent::OpenBlock(request) => {
                InstanceEvent::Action(EditorAction::OpenBlock(OpenRequest {
                    id: Uuid::from_bytes(request.block_id),
                    block_type: Uuid::from_bytes(request.block_type),
                    via: request.via.map(Uuid::from_bytes),
                    editor: request.editor.map(Uuid::from_bytes),
                    at: request.at,
                }))
            }
            ServedEvent::Command { block, command } => {
                InstanceEvent::Action(EditorAction::Command { id: block, command })
            }
            ServedEvent::ArtifactWatch(blocks) => InstanceEvent::ArtifactWatch(blocks),
            // A dock that shows the instance shows its details itself.
            ServedEvent::Details if crate::docks::details(instance) => return,
            ServedEvent::Details => InstanceEvent::Details,
            ServedEvent::Menu { view, items } => {
                crate::docks::set_menu(instance, view, items);
                return;
            }
            ServedEvent::Leaving => InstanceEvent::Leaving,
            ServedEvent::ViewChange(change) => InstanceEvent::ViewChange(change),
            ServedEvent::Focused(focus) => InstanceEvent::Focused(focus),
            ServedEvent::ChildDismissed(child) => InstanceEvent::ChildDismissed(child),
            ServedEvent::ChildClosed(child) => InstanceEvent::ChildClosed(child),
            ServedEvent::ChildCommitted(ChildCreation {
                child,
                parent,
                name,
            }) => InstanceEvent::ChildCommitted(crate::ChildCommit {
                child,
                parent,
                name,
            }),
            ServedEvent::SimulateAccess { block, access } => {
                InstanceEvent::Action(EditorAction::SimulateAccess { id: block, access })
            }
            ServedEvent::Created(created) => InstanceEvent::Created(created),
            ServedEvent::ArtifactOutcome(outcome) => InstanceEvent::ArtifactOutcome(outcome),
            ServedEvent::Rendered { request, body } => InstanceEvent::Rendered { request, body },
            ServedEvent::BlockDrag {
                block_id,
                block_type,
            } => InstanceEvent::BlockDrag(crate::BlockDrag {
                block_id,
                block_type,
            }),
        };
        crate::events::emit(app_id, instance, event);
    }

    fn copy(&self, app_id: &str, instance: EditorInstanceId, clip: ClipOffer) {
        host::copy(host::CopiedClip {
            app_id: app_id.to_owned(),
            instance,
            serial: clip.serial,
            items: clip.items,
        });
    }

    fn paste(&self) {
        host::request_paste();
    }

    fn report_failure(&self, message: String) {
        be_host_base::notices::report(message);
    }

    fn pick_file(
        &self,
        filter: be_sdk_api::FileFilter,
        deliver: Box<dyn FnOnce(be_sdk_api::FilePick)>,
    ) {
        host::pick_file(filter, deliver);
    }

    fn file_saver(&self) -> be_host_blocks::serving::FileSaver {
        Box::new(|file, deliver| host::save_file(file, deliver))
    }

    fn open_link(&self, url: &str) -> Result<(), String> {
        be_host_base::platform::open_link(url)
    }

    fn picker(&self, instance: EditorInstanceId) -> be_sdk_api::OpenPicker {
        let picker = crate::picker_request(instance).unwrap_or_default();
        be_sdk_api::OpenPicker {
            filter: picker.filter,
            parent: picker.parent,
            sheet: picker.sheet,
        }
    }

    fn export_request(&self, instance: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
        crate::export_request(instance)
    }

    fn page_origin(&self) -> String {
        super::page_origin()
    }

    fn host_draws_palette(&self) -> bool {
        crate::host_draws_palette()
    }

    fn hosting(&self, block: Uuid) -> be_sdk_api::blocks::HostingHere {
        super::hosting_of(block)
    }

    fn is_shell(&self, instance: EditorInstanceId) -> bool {
        self.shell == Some(instance)
    }

    fn set_phone_layout(&mut self, app_id: &str, instance: EditorInstanceId, on: bool) {
        crate::runtime::ask_phone_layout(app_id, instance, on);
        self.phone_layout = on;
    }

    fn gone(&self, instance: EditorInstanceId) -> bool {
        self.gone.contains(&instance)
    }
}

impl Instances {
    /// One `be3:blocks` call. Whether it changed what the host shows.
    pub fn blocks_call(&mut self, instance: EditorInstanceId, call: Call) -> bool {
        self.serving.blocks_call(&mut self.outside, instance, call)
    }

    pub fn ended(&mut self, op: OpId) {
        self.serving.ended(&mut self.outside, op);
    }

    pub fn answers(&mut self, waiting: &[OpId]) -> Vec<(OpId, Vec<u8>)> {
        self.serving.answers(&mut self.outside, waiting)
    }

    pub fn relay(&mut self, send: impl FnMut(OpId, &Vec<u8>) -> bool) {
        self.serving.relay(send);
    }

    pub fn take_accepted(&mut self) -> Vec<OpId> {
        self.serving.take_accepted()
    }

    /// Asks a shell to show a block's version history, at `commit` when named.
    pub fn show_history(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        commit: Option<[u8; 32]>,
    ) {
        self.serving.show_history(instance, block, commit);
    }

    pub fn show_panel(&mut self, instance: EditorInstanceId, panel: be_sdk_api::HostPanel) {
        self.serving.show_panel(instance, panel);
    }

    pub fn show_block(&mut self, instance: EditorInstanceId, open: OpenRequest) {
        let request = be_sdk_api::blocks::OpenRequest {
            block_id: open.id.into_bytes(),
            block_type: open.block_type.into_bytes(),
            via: open.via.map(Uuid::into_bytes),
            editor: open.editor.map(Uuid::into_bytes),
            at: open.at,
        };
        self.serving.show_block(&self.outside, instance, request);
    }

    pub fn set_artifact_states(
        &mut self,
        instance: EditorInstanceId,
        states: Vec<be_sdk_api::ArtifactState>,
    ) {
        self.serving.set_artifact_states(instance, states);
    }

    pub fn network(&mut self, instance: EditorInstanceId, call: NetworkCall) {
        self.serving.network(&self.outside, instance, call);
    }

    /// Yields what each fetch's body stream has credit for (`send` answers whether it had),
    /// and answers the streams whose body is whole.
    pub fn stream_fetches(
        &mut self,
        send: impl FnMut(OpId, &[u8]) -> bool,
    ) -> Vec<(OpId, Outcome)> {
        self.serving.stream_fetches(send)
    }

    pub fn forget_fetches(&mut self, instance: Option<EditorInstanceId>) {
        self.serving.forget_fetches(instance);
    }

    pub fn serve(&mut self, service: Service) {
        self.serving.serve(&mut self.outside, service);
    }

    pub fn withdraw(&mut self, op: OpId) {
        self.serving.withdraw(op);
    }

    pub fn take_answers(&mut self) -> Vec<(OpId, Outcome)> {
        self.deliver();
        self.serving.take_answers()
    }
}
