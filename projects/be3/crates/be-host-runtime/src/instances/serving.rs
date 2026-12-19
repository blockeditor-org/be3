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

use super::Instances;

/// What the serving code asks of be-host-runtime (`ServingHost`).
#[derive(Default)]
pub struct Outside;

impl ServingHost for Outside {
    /// What an instance did is for owners in the host to act on, and a headless runtime has
    /// none: only a dock that shows the instance takes its details and menus.
    fn emit(&self, _app_id: &str, instance: EditorInstanceId, event: ServedEvent) {
        match event {
            ServedEvent::Details => {
                crate::docks::details(instance);
            }
            ServedEvent::Menu { view, items } => crate::docks::set_menu(instance, view, items),
            _ => {}
        }
    }

    /// A headless runtime has no clipboard: what its apps copy goes nowhere, and they paste
    /// nothing.
    fn copy(&self, _: &str, _: EditorInstanceId, _: ClipOffer) {}

    fn paste(&self, _: &str, _: EditorInstanceId) {}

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
        be_host_staged::discovery::read_data(app_id, path.as_deref(), deliver);
    }

    /// The apps be-host runs itself open no picker.
    fn picker(&self, _: EditorInstanceId) -> be_sdk_api::OpenPicker {
        be_sdk_api::OpenPicker {
            filter: be_sdk_api::BlockFilter::default(),
            parent: be_sdk_api::BlockLocation::Root,
            sheet: false,
        }
    }

    /// Nor are they asked to export.
    fn export_request(&self, _: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
        None
    }

    fn page_origin(&self) -> String {
        super::page_origin()
    }

    /// A headless runtime draws no palette: its editors draw their own.
    fn host_draws_palette(&self) -> bool {
        false
    }

    fn hosting(&self, block: Uuid) -> be_sdk_api::blocks::HostingHere {
        super::hosting_of(block)
    }

    fn ask_phone_layout(&self, _: &str, _: EditorInstanceId, _: bool) {}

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
