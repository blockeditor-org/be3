//! The editors the block stack's instance opens in apps the root spawned (`be3:stack`'s editor
//! calls, plans/host_as_platform_adapter.md, 5e2d): one `Forwarded` for each of the root's
//! instances, which serves what each app's editors ask through the root as be-host serves the
//! root's (be-host's `root/serving.rs`), with what the instance reaches of a host
//! (`InstanceHost`).

use std::{cell::RefCell, sync::Arc};

use be_lib_stable_hash::HashMap;
use be_sdk_api::{EditorInstanceId, shell_types::ShellMessage};
use be_sdk_manifest::AppManifest;
use be_wasm_stack_api::{
    EditorApp, OpenedEditor, RelayedFrames, Shown, ShownBlock, ShownChild, ViewSize,
};
use uuid::Uuid;

use crate::forwarded::Forwarded;
use crate::serving::{
    AppCatalog, EditorBlock, FileSaver, Focus, InstanceRole, ServedEvent, ServingHost,
};

thread_local! {
    /// What the editors raised that the stack acts on (`InstanceHost::emit`), until the next
    /// step does (`StackEditors::act_on_raised`).
    static RAISED: RefCell<Vec<(EditorInstanceId, ServedEvent)>> = const { RefCell::new(Vec::new()) };
}

/// Whether the account may edit `block`, as the stack lists it: undo and redo change it.
fn may_edit(block: Uuid) -> bool {
    be_host_stack::node(block).is_some_and(|node| node.access.can_edit())
}

/// The editors the stack's instance serves (be-host-stack's `instance::Editors`).
#[derive(Default)]
pub struct StackEditors {
    /// The `Forwarded` of each of the root's instances it opened an editor in.
    served: HashMap<u64, Forwarded<InstanceHost>>,
    /// The block each editor it opened shows, by the root's instance and the editor, which the
    /// stack keeps listed while it shows.
    opened: HashMap<(u64, u64), Uuid>,
    /// The blocks asked after since the last step, which the stack lists.
    asked: Vec<Uuid>,
    /// The last editor it opened, whose instance ids it counts up from.
    last_editor: u64,
    /// What the editors answered the frames the root forwarded, for the next step to hand on.
    relayed: Vec<RelayedFrames>,
    /// The editor placing each editor it opened that a placer shows (`show_children`), by the
    /// root's instance and the editor.
    placers: HashMap<(u64, u64), (u64, u64)>,
    /// The editors it opened whose manifests accept show requests (`open_block`).
    accepting: Vec<(u64, u64)>,
    /// Places blocks were opened at (a search hit's), until the editor showing them is open.
    reveals: crate::reveals::Reveals,
    /// What quick open was asked to find since the last step (`find_blocks`) that the search
    /// index has not answered yet, which the step wants searched.
    searching: Vec<String>,
    /// The blocks its editors asked to leave since the instance last took them
    /// (`take_leaving`).
    leaving: Vec<Uuid>,
    /// The apps staged the catalog was last read from: read again only once they are others
    /// (`changed_block_types`).
    catalog_of: crate::read_from::ReadFrom<be_host_stack::discovery::Apps>,
}

impl StackEditors {
    /// The app and editor that show `shown`, and its block as it opens, or why none does; none
    /// while the stack may yet list its block.
    fn chosen(
        &mut self,
        shown: &Shown,
    ) -> Option<Result<(Arc<AppManifest>, Uuid, EditorBlock), String>> {
        let shown = match shown {
            Shown::Block(shown) => shown,
            Shown::Dialog(_) => return Some(Err("the block stack runs no dialogs yet".to_owned())),
        };
        let block = Uuid::from_bytes(shown.block);
        self.asked.push(block);
        if unlisted_yet(block) {
            return None;
        }
        Some(editor_of(shown))
    }
}

impl StackEditors {
    /// Lets go of what it kept of the editors `gone` names, which closed.
    fn forget(&mut self, gone: impl Fn(&(u64, u64)) -> bool) {
        self.placers
            .retain(|child, placer| !gone(child) && !gone(placer));
        self.accepting.retain(|key| !gone(key));
    }

    /// Has the editor that handles show requests from `from` (the root's instance and the
    /// editor, or none for the session's) show `request`: the nearest of it and the editors
    /// placing it whose manifest accepts them, else the session's editor, the one showing
    /// `showing` that nothing places.
    fn show_block(
        &mut self,
        from: Option<(u64, u64)>,
        request: be_sdk_api::blocks::OpenRequest,
        showing: Option<Uuid>,
    ) {
        let shell = self
            .opened
            .iter()
            .find(|(key, block)| Some(**block) == showing && !self.placers.contains_key(key))
            .map(|(key, _)| *key);
        let accepting = &self.accepting;
        let placers = &self.placers;
        let Some((instance, editor)) = crate::placing::handler(
            from,
            shell,
            |key| accepting.contains(key),
            |key| placers.get(key).copied(),
        ) else {
            return;
        };
        // Where it is opened at (a search hit), which its editor is told once it opens.
        self.reveals.opened(
            Uuid::from_bytes(request.block_id),
            request.at.clone(),
            be_host_base::host::now(),
        );
        if let Some(forwarded) = self.served.get_mut(&instance) {
            forwarded.show_block(EditorInstanceId(editor), request);
        }
    }

    /// Acts on what its editors raised since the last step (`InstanceHost::emit`), as be-host
    /// acts on what a root's editors raise: a block one opens goes to the editor that handles
    /// show requests (`show_block`); a share, export or history dialog shows in the session's
    /// shell; undo and redo go to the stack where the account may edit the block; leaving a
    /// block is asked of the person (`take_leaving`). The rest waits for the slices that move
    /// it (plans/host_as_platform_adapter.md, 5g4d to 5g4f): closing an editor, artifacts, the
    /// transfers of blocks between containers, and keeping a block hosted.
    fn act_on_raised(&mut self, showing: Option<Uuid>) {
        use be_sdk_api::BlockCommand;
        for (editor, event) in RAISED.take() {
            // Each editor it opened has an id of its own, whichever of the root's instances.
            let from = self
                .opened
                .keys()
                .find(|(_, opened)| *opened == editor.0)
                .copied();
            match event {
                ServedEvent::OpenBlock(request) => self.show_block(from, request, showing),
                ServedEvent::Command { block, command } => match command {
                    BlockCommand::Share => self.show_dialog(block, be_sdk_api::ShellDialog::Share),
                    BlockCommand::Export(request) => {
                        self.show_dialog(block, be_sdk_api::ShellDialog::Export(request));
                    }
                    BlockCommand::History(commit) => {
                        if !self
                            .served
                            .values_mut()
                            .any(|forwarded| forwarded.show_history(block, commit))
                        {
                            eprintln!("be-host-stack: no shell is open to show {block}'s history");
                        }
                    }
                    BlockCommand::Undo if may_edit(block) => be_host_stack::undo(block),
                    BlockCommand::Redo if may_edit(block) => be_host_stack::redo(block),
                    BlockCommand::Leave => self.leaving.push(block),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    /// Shows `dialog` for `block` in the session's shell, as be-host's own shell shows it.
    fn show_dialog(&mut self, block: Uuid, dialog: be_sdk_api::ShellDialog) {
        let shown = self
            .served
            .values_mut()
            .any(|forwarded| forwarded.show_dialog(block, dialog.clone()));
        if !shown {
            eprintln!("be-host-stack: no shell is open to show {dialog:?} for block {block}");
        }
    }

    /// Tells each block opened at a place (a search hit's) that place (`editor-event.reveal`)
    /// once an editor it opened shows it, as be-host tells its own.
    fn reveal_opened(&mut self) {
        if self.reveals.is_empty() {
            return;
        }
        let mut reveals = std::mem::take(&mut self.reveals);
        reveals.deliver(be_host_base::host::now(), |block, at| {
            let showing: Vec<(u64, u64)> = self
                .opened
                .iter()
                .filter(|(_, opened)| **opened == block)
                .map(|(key, _)| *key)
                .collect();
            let mut delivery = crate::reveals::Delivery::NoEditor;
            for (instance, editor) in showing {
                let Some(forwarded) = self.served.get_mut(&instance) else {
                    continue;
                };
                if forwarded.reveal(EditorInstanceId(editor), at.clone()) {
                    return crate::reveals::Delivery::Told;
                }
                delivery = crate::reveals::Delivery::Opening;
            }
            delivery
        });
        self.reveals = reveals;
    }
}

impl be_host_stack::instance::Editors for StackEditors {
    fn editor_of(&mut self, shown: &Shown) -> Option<Result<EditorApp, String>> {
        let chosen = self.chosen(shown)?;
        // Only the desktop shell's editor shows its windows as a desktop's own, and the stack
        // opens no desktop.
        Some(chosen.map(|(app, editor, _)| crate::apps::to_spawn(&app, editor, false)))
    }

    fn open_editor(
        &mut self,
        instance: u64,
        shown: &Shown,
        client: Uuid,
        showing: Option<Uuid>,
    ) -> Option<Result<OpenedEditor, String>> {
        let (app, editor, block) = match self.chosen(shown)? {
            Ok(chosen) => chosen,
            Err(why) => return Some(Err(why)),
        };
        self.last_editor += 1;
        let opened = EditorInstanceId(self.last_editor);
        self.opened.insert((instance, opened.0), block.id);
        if app
            .editor(editor.into_bytes())
            .is_some_and(|editor| editor.accepts(be_sdk_manifest::ShellRequest::ShowBlock))
        {
            self.accepting.push((instance, opened.0));
        }
        let catalog = Arc::new(AppCatalog::of(&be_host_stack::discovery::manifests()));
        let forwarded = self
            .served
            .entry(instance)
            .or_insert_with(|| Forwarded::new(&app));
        // The session's own editor is the shell, as be-host's own UI makes it (`set_shell`):
        // the dialogs editors ask for show in it.
        if Some(block.id) == showing {
            forwarded.set_shell(opened);
        }
        let frames = forwarded.open(
            opened,
            InstanceRole::Editor(editor, block),
            client,
            &catalog,
        );
        Some(Ok(OpenedEditor {
            editor: opened.0,
            frames,
            name: app.identity.name.clone(),
        }))
    }

    fn tell_shell(&mut self, instance: u64, editor: u64, messages: Vec<u8>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        // A root that encodes what no editor can read has nothing to relay.
        let Some(messages) = be_sdk_api::ops::decode::<Vec<ShellMessage>>(&messages) else {
            return;
        };
        let editor = EditorInstanceId(editor);
        // Whether a block's editor presents, which the root shows and its editor is told, and
        // what it copied; the rest only a dialog's placer hears, and the stack runs no dialogs.
        let for_any_editor: Vec<ShellMessage> = messages
            .into_iter()
            .filter(|message| matches!(message, ShellMessage::Present(_) | ShellMessage::Copy(_)))
            .collect();
        if !for_any_editor.is_empty() {
            forwarded.shell_told(editor, for_any_editor);
        }
    }

    fn close_editor(&mut self, instance: u64, editor: u64) {
        if let Some(forwarded) = self.served.get_mut(&instance) {
            forwarded.close(EditorInstanceId(editor));
        }
        if let Some(block) = self.opened.remove(&(instance, editor)) {
            self.reveals.closed(block);
        }
        self.forget(|key| *key == (instance, editor));
    }

    fn let_go(&mut self, instance: u64) {
        if let Some(mut forwarded) = self.served.remove(&instance) {
            forwarded.close_all();
        }
        self.opened.retain(|(of, _), _| *of != instance);
        self.forget(|(of, _)| *of == instance);
    }

    fn forward(&mut self, instance: u64, frames: Vec<Vec<u8>>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        match forwarded.receive(frames) {
            Ok(frames) => self.relayed.push(RelayedFrames { instance, frames }),
            // It broke the app protocol: its editors are served no more.
            Err(why) => {
                eprintln!(
                    "be-host-stack: the root's instance {instance} broke the app protocol: {why}"
                );
                self.let_go(instance);
            }
        }
    }

    fn show_children(&mut self, instance: u64, editor: u64, _: u64, children: Vec<ShownChild>) {
        // Which editor places which, as an editor's show request goes to the nearest placing it
        // that shows blocks (`open_block`). The statuses of the children are be-host's to word
        // (`child_status`) until the stack words them.
        let placer = (instance, editor);
        self.placers.retain(|_, held| *held != placer);
        for child in children {
            if let Some(opened) = child.shown_in {
                self.placers
                    .insert((opened.instance, opened.editor), placer);
            }
        }
    }

    fn open_block(
        &mut self,
        from: Option<(u64, u64)>,
        block: be_wasm_stack_api::OpenableBlock,
        showing: Option<Uuid>,
    ) {
        // A root that encodes what no host can read opens the block where it opens.
        let at = be_sdk_api::ops::decode::<be_sdk_api::SearchLocation>(&block.at);
        let request = be_sdk_api::blocks::OpenRequest {
            block_id: block.block,
            block_type: block.block_type,
            via: None,
            editor: None,
            at,
        };
        self.show_block(from, request, showing);
    }

    fn take_leaving(&mut self) -> Vec<Uuid> {
        std::mem::take(&mut self.leaving)
    }

    fn tell_editor(&mut self, instance: u64, editor: u64, event: Vec<u8>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        // A root that encodes what no editor can read has nothing to tell it.
        if let Some(event) = be_sdk_api::ops::decode::<be_sdk_api::app::EditorEvent>(&event) {
            forwarded.tell(EditorInstanceId(editor), event);
        }
    }

    fn show_panel(&mut self, instance: u64, editor: u64, panel: Vec<u8>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        // A root that encodes what no editor can read asks for nothing.
        if let Some(panel) = be_sdk_api::ops::decode::<be_sdk_api::HostPanel>(&panel) {
            forwarded.show_panel(EditorInstanceId(editor), panel);
        }
    }

    fn assign_size(&mut self, instance: u64, editor: u64, size: ViewSize) {
        if let Some(forwarded) = self.served.get_mut(&instance) {
            forwarded.resized(
                EditorInstanceId(editor),
                be_lib_geometry::vec2(size.width, size.height),
            );
        }
    }

    fn dock(&mut self, instance: u64, editor: u64, updates: Vec<u8>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        // A root that encodes what no editor can read has nothing to hand it.
        if let Some(updates) = be_sdk_api::ops::decode::<Vec<be_sdk_api::DockUpdate>>(&updates) {
            forwarded.dock(EditorInstanceId(editor), updates);
        }
    }

    fn changed_block_types(&mut self) -> Option<be_wasm_stack_api::BlockCatalog> {
        let apps = be_host_stack::discovery::apps();
        if !self.catalog_of.changed(&apps) {
            return None;
        }
        let manifests = apps.manifests();
        let types = crate::serving::AppCatalog::of(&manifests);
        let catalog = be_wasm_stack_api::BlockCatalog {
            generation: 0,
            catalog: be_sdk_api::ops::encode(&types.catalog),
            debug_templates: be_sdk_api::ops::encode(&types.debug_templates),
            apps: manifests
                .iter()
                .map(|manifest| be_wasm_stack_api::FoundApp {
                    id: manifest.identity.id.clone(),
                    version: manifest.identity.version.clone(),
                    name: manifest.identity.name.clone(),
                })
                .collect(),
        };
        Some(catalog)
    }

    fn find_blocks(&mut self, text: &str) -> Option<Vec<be_wasm_stack_api::OpenableBlock>> {
        if !crate::quick_open::ready(text) {
            self.searching.push(text.to_owned());
            return None;
        }
        let types =
            be_host_stack::discovery::block_types(be_host_stack::discovery::apps().manifests());
        let type_name = |block_type: Uuid| {
            types
                .get(&block_type)
                .map(|descriptor| descriptor.display_name.clone())
        };
        // The blocks the root shows in an editor, which it lists first.
        let open: Vec<Uuid> = self.opened.values().copied().collect();
        let blocks = crate::quick_open::graph_blocks(&open, type_name);
        let found = crate::quick_open::quick_open(&blocks, text, type_name);
        Some(
            found
                .into_iter()
                .map(|block| be_wasm_stack_api::OpenableBlock {
                    block: block.id.into_bytes(),
                    block_type: block.block_type.into_bytes(),
                    name: block.name,
                    detail: block.detail,
                    at: block
                        .at
                        .as_ref()
                        .map(be_sdk_api::ops::encode)
                        .unwrap_or_default(),
                })
                .collect(),
        )
    }

    fn step(&mut self, showing: Option<Uuid>) -> Vec<RelayedFrames> {
        self.act_on_raised(showing);
        self.reveal_opened();
        // What quick open waits on the search index for, asked again each step until answered.
        let searching: Vec<be_host_stack::SearchAsk> = std::mem::take(&mut self.searching)
            .iter()
            .filter_map(|text| crate::quick_open::search_ask(text))
            .collect();
        be_host_stack::want_searches(be_host_stack::Owner::Root, searching);
        // The stack lists what was asked after and every block an editor it opened shows, as
        // it lists the blocks be-host's own editors show.
        let mut wanted: Vec<Uuid> = std::mem::take(&mut self.asked)
            .into_iter()
            .chain(self.opened.values().copied())
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        be_host_stack::want(
            be_host_stack::Owner::Root,
            wanted
                .into_iter()
                .map(be_host_stack::Query::Block)
                .collect(),
        );
        let mut relayed = std::mem::take(&mut self.relayed);
        let mut instances: Vec<u64> = self.served.keys().copied().collect();
        instances.sort_unstable();
        for instance in instances {
            if let Some(forwarded) = self.served.get_mut(&instance) {
                relayed.push(RelayedFrames {
                    instance,
                    frames: forwarded.step(),
                });
            }
        }
        relayed.retain(|app| !app.frames.is_empty());
        relayed
    }
}

impl Drop for StackEditors {
    fn drop(&mut self) {
        // Each `Forwarded` leaves closed, as be-host's do.
        for forwarded in self.served.values_mut() {
            forwarded.close_all();
        }
    }
}

/// Whether an ask for an editor of `block` waits: the stack does not list it, but may yet, while
/// it has yet to read the block's listing, which `StackEditors::step` asks it for.
fn unlisted_yet(block: Uuid) -> bool {
    let query = be_host_stack::Query::Block(block);
    let reading = !be_host_stack::ready(query) && be_host_stack::failure(query).is_none();
    reading && be_host_stack::node(block).is_none()
}

/// The app and editor that show `shown`'s block, and the block as it opens: the editor its
/// placement names if that edits it, else its type's default. Why not, when the block is not
/// listed, the person may neither view nor join it, or no app edits its type.
fn editor_of(shown: &ShownBlock) -> Result<(Arc<AppManifest>, Uuid, EditorBlock), String> {
    let block = Uuid::from_bytes(shown.block);
    let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
    // A block this account may only join opens its editor as a Join member, with no content,
    // as under be-host's own UI (guides/blocks/hosted.md).
    if !be_host_stack::access(block).can_join() {
        return Err("the person may neither view nor join the block".to_owned());
    }
    let opened = EditorBlock {
        id: block,
        block_type: node.content_type,
        view_block: shown.view_block.map(Uuid::from_bytes),
    };
    let (app, editor) = crate::apps::editor_app(
        &be_host_stack::discovery::manifests(),
        opened,
        shown.editor.map(Uuid::from_bytes),
    )
    .ok_or("no app edits the block's type")?;
    Ok((app, editor, opened))
}

/// What the stack's instance reaches of a host for the editors it serves: the focus they set;
/// nothing it would show the person (a link, a file picker, the clipboard),
/// which reaches the root only through the root (plans/host_as_platform_adapter.md, 5f).
#[derive(Default)]
pub struct InstanceHost {
    focus: RefCell<Focus>,
}

impl ServingHost for InstanceHost {
    fn emit(&self, _: &str, instance: EditorInstanceId, event: ServedEvent) {
        RAISED.with_borrow_mut(|raised| raised.push((instance, event)));
    }

    fn copy(&self, _: &str, _: EditorInstanceId, _: be_sdk_api::shell_types::ClipOffer) {}

    fn paste(&self, _: &str, _: EditorInstanceId) {}

    fn report_failure(&self, message: String) {
        eprintln!("be-host-stack: {message}");
    }

    fn pick_file(&self, _: be_sdk_api::FileFilter, deliver: Box<dyn FnOnce(be_sdk_api::FilePick)>) {
        deliver(Err("the block stack's instance picks no files".to_owned()));
    }

    fn file_saver(&self) -> FileSaver {
        Box::new(|_, deliver| {
            deliver(be_sdk_api::FileSave::Failed(
                "the block stack's instance saves no files".to_owned(),
            ))
        })
    }

    fn open_link(&self, _: &str) -> Result<(), String> {
        Err("the block stack's instance opens no links".to_owned())
    }

    fn picker(&self, _: EditorInstanceId) -> be_sdk_api::OpenPicker {
        // Asked only of a picker, which the stack opens none of.
        be_sdk_api::OpenPicker {
            filter: Default::default(),
            parent: be_sdk_api::BlockLocation::Root,
            sheet: false,
        }
    }

    fn export_request(&self, _: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
        None
    }

    fn page_origin(&self) -> String {
        String::new()
    }

    fn host_draws_palette(&self) -> bool {
        false
    }

    fn hosting(&self, _: Uuid) -> be_sdk_api::blocks::HostingHere {
        be_sdk_api::blocks::HostingHere::No
    }

    fn ask_phone_layout(&self, _: &str, _: EditorInstanceId, _: bool) {}

    fn presence_wanted(&self, _: EditorInstanceId) -> bool {
        false
    }

    fn want_presence(&self, _: EditorInstanceId, _: bool) {}

    fn focus(&self) -> Focus {
        self.focus.borrow().clone()
    }

    fn set_focus(&self, focus: Focus) {
        *self.focus.borrow_mut() = focus;
    }
}
