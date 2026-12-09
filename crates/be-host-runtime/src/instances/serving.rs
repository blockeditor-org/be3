//! What `Instances` keeps of the serving code (`be_host_blocks::serving`): what it asks of the
//! host (`Outside`, its `ServingHost`), and the calls be-host-runtime makes of it.

use be_host_base::host;
use be_host_blocks::serving::{Focus, ServedEvent, ServingHost};
use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::embed::Call;
use be_sdk_api::network::embed::Call as NetworkCall;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::shell_types::ClipOffer;
use be_sdk_app_host::wire::Service;
use uuid::Uuid;

use super::{Instances, OpenRequest};
use crate::{EditorAction, events::InstanceEvent};

/// What the serving code asks of be-host-runtime (`ServingHost`).
#[derive(Default)]
pub struct Outside;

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
            ServedEvent::ChildCommitted(commit) => InstanceEvent::ChildCommitted(commit),
            ServedEvent::Closed => InstanceEvent::Closed,
            ServedEvent::KeyboardWithdrawn => InstanceEvent::KeyboardAsked(None),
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

    fn paste(&self, app_id: &str, instance: EditorInstanceId) {
        host::request_paste(app_id, instance);
    }

    fn report_failure(&self, message: String) {
        be_host_base::notices::report(message);
    }

    /// A file is picked only under the root, which stores it in the editor's block: the apps
    /// be-host runs itself pick none.
    fn pick_file(
        &self,
        _: EditorInstanceId,
        _: be_sdk_api::FileFilter,
        deliver: Box<dyn FnOnce(be_sdk_api::StoredPick)>,
    ) {
        deliver(Err(
            "a file is picked only for an editor the root runs".to_owned()
        ));
    }

    /// The handler the platform installed turns them on or off (`push_device::set`).
    fn set_push_device(
        &self,
        _: EditorInstanceId,
        on: bool,
        deliver: Box<dyn FnOnce(Result<(), String>)>,
    ) {
        be_host_base::push_device::set(on, deliver);
    }

    fn file_saver(&self, _: EditorInstanceId) -> be_host_blocks::serving::FileSaver {
        Box::new(|file, deliver| host::save_file(file, deliver))
    }

    fn open_link(&self, _: EditorInstanceId, url: &str) -> Result<(), String> {
        be_host_base::platform::open_link(url)
    }

    fn read_data(
        &self,
        app_id: &str,
        _: EditorInstanceId,
        path: Option<String>,
        deliver: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>,
    ) {
        be_host_stack::discovery::read_data(app_id, path.as_deref(), deliver);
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

    fn ask_phone_layout(&self, app_id: &str, instance: EditorInstanceId, on: bool) {
        crate::runtime::ask_phone_layout(app_id, instance, on);
    }

    fn presence_wanted(&self, instance: EditorInstanceId) -> bool {
        super::presence_wanted(instance)
    }

    fn want_presence(&self, instance: EditorInstanceId, visible: bool) {
        super::want_presence(instance, visible);
    }

    fn focus(&self) -> Focus {
        crate::runtime::focus()
    }

    fn set_focus(&self, focus: Focus) {
        crate::set_focus(focus.block, focus.editor, focus.via);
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
        self.serving.show_block(instance, open.into());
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
