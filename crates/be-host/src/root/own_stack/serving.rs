//! What be-host serves the root from its own block stack on the page (`?root=`) each frame:
//! the registry's catalog, and the editors the root's apps open, their blocks,
//! children, quick open and the windows they show, which do not depend on where the root's
//! frames are drawn.

use super::*;

/// The catalog a root was handed: the registry's block types.
#[derive(Default)]
pub(super) struct HandedTypes(Option<std::sync::Arc<be_host_blocks::serving::AppCatalog>>);

/// Hands the root the host's catalog once it changed since it was `handed` (`host.block-types`):
/// the registry's block types, templates and editors, as be-host-runtime tells its own apps,
/// which name and draw block types from it, and the apps it found staged, which the root's
/// Running Apps lists.
pub(super) fn show_block_types(core: &crate::HostCore, root: &mut Root, handed: &mut HandedTypes) {
    let types = core.registry.app_block_types();
    let same = (handed.0.as_ref()).is_some_and(|handed| std::sync::Arc::ptr_eq(handed, types));
    if same {
        return;
    }
    let apps = be_host_stack::discovery::apps()
        .manifests()
        .iter()
        .map(|manifest| be_wasm_root_api::FoundApp {
            id: manifest.identity.id.clone(),
            version: manifest.identity.version.clone(),
            name: manifest.identity.name.clone(),
        })
        .collect();
    root.show_block_types(
        be_sdk_api::ops::encode(&types.catalog),
        be_sdk_api::ops::encode(&types.debug_templates),
        apps,
    );
    handed.0 = Some(std::sync::Arc::clone(types));
}

/// Serves the root the editors of the blocks it shows
/// (decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md): names the app that edits each block it asks of (`host.editor-of`), opens the
/// editor in the app it spawned for it (`host.open-editor`) with be-host-runtime's
/// `Forwarded`, one for each of the root's instances, and serves what each app's editors ask
/// through the root (`host.forward`, `host.forwarded`) as be-host serves its own apps. An
/// instance the root let go of, or that stopped, it stops serving.
pub(super) fn serve_editors(core: &mut crate::HostCore, root: &mut Root, editors: &mut Editors) {
    hear_closes(core, editors);
    root.show_editor_asks(be_wasm_root_api::EditorAsks {
        generation: 0,
        session_closes: editors.session_closes,
        phone_layout: editors
            .served
            .values()
            .any(be_host_runtime::Forwarded::phone_layout),
        editors: editors
            .closing
            .iter()
            .map(|(instance, editor)| be_wasm_root_api::OpenedIn {
                instance: *instance,
                editor: *editor,
            })
            .collect(),
    });
    let opens = std::mem::take(&mut core.root_opens);
    let served = &mut editors.served;
    // What editors asked the shell to show, which the session's editor the root embeds shows
    // as be-host's own shell does; with no shell open yet, nothing shows it.
    for (block, dialog) in std::mem::take(&mut core.root_dialogs) {
        let shown = served
            .iter_mut()
            .any(|(_, forwarded)| forwarded.show_dialog(block, dialog.clone()));
        if !shown {
            eprintln!(
                "be-host: no shell the root embeds is open to show {dialog:?} for block {block}"
            );
        }
    }
    let asks: Vec<_> = std::mem::take(&mut editors.asks)
        .into_iter()
        .chain(root.take_editor_of_asks())
        .collect();
    let openings: Vec<_> = std::mem::take(&mut editors.openings)
        .into_iter()
        .chain(root.take_openings())
        .collect();
    // The stack lists what the root asks for and every block whose editor it serves the root,
    // as it lists the blocks be-host's own editors show: it may not have them yet once it
    // starts on the data it kept, and keeps them while they show.
    let shown_block = |shown: &be_wasm_root_api::Shown| match shown {
        be_wasm_root_api::Shown::Block(shown) => Some(shown.block),
        be_wasm_root_api::Shown::Dialog(_) => None,
    };
    let mut wanted: Vec<[u8; 16]> = asks
        .iter()
        .filter_map(|(_, shown)| shown_block(shown))
        .chain(
            openings
                .iter()
                .filter_map(|opening| shown_block(&opening.shown)),
        )
        .chain(
            editors
                .opened
                .values()
                .filter_map(|opened| opened.block.map(Uuid::into_bytes)),
        )
        // The session's block from the frame the host chose it, before the root asks for its
        // editor: listed only by what is open meanwhile, a change to that would drop it.
        .chain(core.stack.showing.map(Uuid::into_bytes))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    be_host_stack::want(
        be_host_stack::Owner::Root,
        wanted
            .into_iter()
            .map(|block| be_host_stack::Query::Block(Uuid::from_bytes(block)))
            .collect(),
    );
    for (id, shown) in asks {
        // While the stack does not list the session's block (yet, or again for a moment), or
        // has yet to read the listing of the block asked for, an ask for a block it does not
        // list waits for it rather than failing.
        if waits_for_listing(core, &shown) {
            editors.asks.push((id, shown));
            continue;
        }
        let editor = shown_editor(core, &shown).map(|(app, editor, _)| {
            // The desktop shell's windows float on the desktop, as be-host's own UI floats them
            // (`compositor/desktop.rs`).
            let hosts_windows = core.desktop && editor == be_block::DESKTOP_EDITOR;
            be_host_blocks::apps::to_spawn(&app, editor, hosts_windows)
        });
        root.answer_editor(id, editor);
    }
    for opening in openings {
        if waits_for_listing(core, &opening.shown) {
            editors.openings.push(opening);
            continue;
        }
        let opened = open_editor(core, &opening, served, &mut editors.opened);
        root.answer_opening(opening.id, opened);
    }
    for (instance, frames) in root.take_forwarded() {
        let Some(forwarded) = served.get_mut(&instance) else {
            continue;
        };
        match forwarded.receive(frames) {
            Ok(frames) => root.relay(instance, frames),
            Err(why) => {
                // The root stops its app, as it does when the stack's instance serves it.
                served.remove(&instance);
                root.relay_broken(instance, why);
            }
        }
    }
    served.retain(|instance, _| root.app_of(*instance).is_some());
    // What the instances gone were asked to close goes with them.
    editors
        .closing
        .retain(|(instance, _)| root.app_of(*instance).is_some());
    editors.opened.retain(|(instance, editor), opened| {
        let kept = served.contains_key(instance);
        if !kept {
            forget_opened(core, *editor, opened);
        }
        kept
    });
    // What the root's dialogs told the shell, which their placers' statuses say: those of
    // every view the root showed are worded again with it.
    let mut told = false;
    for (instance, editor, messages) in root.take_shell_tells() {
        // A root that encodes what no editor can read has nothing to relay.
        let Some(messages) = be_sdk_api::ops::decode::<Vec<ShellMessage>>(&messages) else {
            continue;
        };
        let Some(forwarded) = served.get_mut(&instance) else {
            continue;
        };
        let dialog = editors
            .opened
            .get(&(instance, editor))
            .is_some_and(|opened| opened.block.is_none());
        let Some(commit) = be_host_blocks::child_status::relay_shell_tell(
            forwarded,
            EditorInstanceId(editor),
            messages,
            dialog,
        ) else {
            continue;
        };
        told = true;
        let Some(commit) = commit else {
            continue;
        };
        let Some(opened) = editors.opened.get_mut(&(instance, editor)) else {
            continue;
        };
        // The commit of a creation its placer sent, which makes its block.
        if let Some(root) = opened.creation.as_mut() {
            root.creation.commit = Some(commit);
        }
        // Accepted artifact settings its placer committed, which the host applies.
        if let Some(artifact) = opened.artifact
            && let Some(draft) = forwarded.artifact_draft(EditorInstanceId(editor))
        {
            editors.artifact_applies.push((artifact, draft));
        }
    }
    told |= step_creations(&mut editors.opened, served);
    let mut views: Vec<_> = root
        .take_shown_children()
        .into_iter()
        .map(|shown| {
            editors
                .placed
                .show((shown.instance, shown.editor, shown.view), shown.children)
        })
        .collect();
    editors
        .placed
        .shown
        .retain(|(instance, ..), _| served.contains_key(instance));
    if told {
        views = editors.placed.shown.keys().copied().collect();
    }
    let opened = &editors.opened;
    let mut statuses = Vec::new();
    editors.placed.word(
        views,
        |(instance, editor, _), child| {
            let by_shell = served
                .get(&instance)
                .is_some_and(|forwarded| forwarded.is_shell(EditorInstanceId(editor)));
            child_status(core, opened, served, child, by_shell)
        },
        |view, worded| statuses.push((view, worded)),
    );
    for ((instance, editor, view), worded) in statuses {
        if let Some(forwarded) = served.get_mut(&instance) {
            forwarded.show_children(EditorInstanceId(editor), ViewId(view), worded);
        }
    }
    for (instance, editor, event) in root.take_editor_events() {
        let Some(forwarded) = served.get_mut(&instance) else {
            continue;
        };
        // A root that encodes what no editor can read has nothing to tell it.
        if let Some(event) = be_sdk_api::ops::decode::<EditorEvent>(&event) {
            forwarded.tell(EditorInstanceId(editor), event);
        }
    }
    for (instance, editor, panel) in root.take_panel_shows() {
        let Some(forwarded) = served.get_mut(&instance) else {
            continue;
        };
        // A root that encodes what no editor can read asks for nothing.
        if let Some(panel) = be_sdk_api::ops::decode::<be_sdk_api::HostPanel>(&panel) {
            forwarded.show_panel(EditorInstanceId(editor), panel);
        }
    }
    for (instance, editor, updates) in root.take_dock_updates() {
        let Some(forwarded) = served.get_mut(&instance) else {
            continue;
        };
        // A root that encodes what no editor can read has nothing to hand it.
        if let Some(updates) = be_sdk_api::ops::decode::<Vec<be_sdk_api::DockUpdate>>(&updates) {
            forwarded.dock(EditorInstanceId(editor), updates);
        }
    }
    for (instance, editor) in root.take_closed_editors() {
        editors.closing.retain(|key| *key != (instance, editor));
        if let Some(forwarded) = editors.served.get_mut(&instance) {
            forwarded.close(EditorInstanceId(editor));
        }
        if let Some(opened) = editors.opened.remove(&(instance, editor)) {
            forget_opened(core, editor, &opened);
        }
    }
    for (instance, editor, size) in root.take_assigned_sizes() {
        if let Some(forwarded) = editors.served.get_mut(&instance) {
            forwarded.resized(
                EditorInstanceId(editor),
                beui::vec2(size.width, size.height),
            );
        }
    }
    editors
        .placed
        .placers
        .retain(|child, _| editors.opened.contains_key(child));
    open_blocks(core, opens, editors);
    quick_open(core, root, editors);
    reveal_opened(editors);
    // The names of the blocks the root asks after, as the graph holds them.
    for (id, blocks) in root.take_name_asks() {
        let names = blocks
            .into_iter()
            .map(|block| {
                be_host_stack::node(Uuid::from_bytes(block))?
                    .metadata
                    .name()
            })
            .collect();
        root.answer_names(id, names);
    }
    show_artifact_states(core, editors);
    for (instance, forwarded) in editors.served.iter_mut() {
        root.relay(*instance, forwarded.step());
    }
}

/// Hands each editor of the root's apps that watches artifacts their states as be-host made
/// them for every editor watching (`HostCore::poll_artifacts`), as it hands its own.
pub(super) fn show_artifact_states(core: &crate::HostCore, editors: &mut Editors) {
    let Editors { served, opened, .. } = editors;
    for ((instance, editor), opened) in opened.iter() {
        let editor = EditorInstanceId(*editor);
        let watches = core
            .artifacts
            .watches(&(opened.app.identity.id.clone(), editor));
        if let (true, Some(forwarded)) = (watches, served.get_mut(instance)) {
            forwarded.set_artifact_states(editor, core.artifacts.states().to_vec());
        }
    }
}

/// Hands each block the root's editors asked to open (`opens`, by the app and instance that
/// asked) to the editor that handles show requests, as be-host's `show_block` does: the nearest
/// of the asking editor and those that place it whose manifest accepts them, else the editor
/// showing the session's block, which be-host's own shell is. An ask from an editor the root
/// no longer shows goes to the editor showing the session's block, as be-host hands one from
/// no editor it knows to its shell; with no session shown, it is dropped.
pub(super) fn open_blocks(
    core: &crate::HostCore,
    opens: Vec<(String, EditorInstanceId, be_host_runtime::BlockOpen)>,
    editors: &mut Editors,
) {
    for (app, instance, open) in opens {
        let from = editors
            .opened
            .iter()
            .find(|((_, editor), opened)| *editor == instance.0 && opened.app.identity.id == app)
            .map(|(key, _)| *key);
        open_block(core, editors, from, open);
    }
}

/// Opens `open` as the editor `from` (the root's instance and the editor) asked to, or as the
/// session's editor would for none: the nearest editor placing it that shows blocks shows it.
pub(super) fn open_block(
    core: &crate::HostCore,
    editors: &mut Editors,
    from: Option<(u64, u64)>,
    open: be_host_runtime::BlockOpen,
) {
    let shell = editors
        .opened
        .iter()
        .find(|(key, opened)| {
            opened
                .block
                .is_some_and(|block| Some(block) == core.stack.showing)
                && !editors.placed.placers.contains_key(key)
        })
        .map(|(key, _)| *key);
    let Some(handler) = handler(from, shell, editors) else {
        return;
    };
    // Where it is opened at (a search hit), which its editor is told once it opens, as be-host
    // tells its own (`HostCore::show_block`).
    editors
        .reveals
        .opened(open.id, open.at.clone(), be_host_base::host::now());
    if let Some(forwarded) = editors.served.get_mut(&handler.0) {
        forwarded.show_block(EditorInstanceId(handler.1), open.into());
    }
}

/// Tells each block opened at a place (a search hit's) that place (`editor-event.reveal`) once
/// an editor the root shows it in is open, as be-host tells its own (`HostCore::reveal_opened`).
pub(super) fn reveal_opened(editors: &mut Editors) {
    if editors.reveals.is_empty() {
        return;
    }
    let mut reveals = std::mem::take(&mut editors.reveals);
    reveals.deliver(be_host_base::host::now(), |block, at| {
        let showing: Vec<(u64, u64)> = editors
            .opened
            .iter()
            .filter(|(_, opened)| opened.block == Some(block))
            .map(|(key, _)| *key)
            .collect();
        let mut delivery = be_host_blocks::reveals::Delivery::NoEditor;
        for (instance, editor) in showing {
            let Some(forwarded) = editors.served.get_mut(&instance) else {
                continue;
            };
            if forwarded.reveal(EditorInstanceId(editor), at.clone()) {
                return be_host_blocks::reveals::Delivery::Told;
            }
            delivery = be_host_blocks::reveals::Delivery::Opening;
        }
        delivery
    });
    editors.reveals = reveals;
}

/// Answers the root's quick open (`host.find-blocks`) as be-host's own palette finds blocks
/// (`compositor::quick_open`): at once for no text, else once the search index answered what is
/// typed, which is wanted until then; and opens the blocks it chose (`host.open-block`) as the
/// editor it opened from asked to.
pub(super) fn quick_open(core: &crate::HostCore, root: &mut Root, editors: &mut Editors) {
    // Those the root stopped waiting for go first, and their searches with them.
    let cancelled = root.take_cancelled_finds();
    editors.finds.retain(|(id, _)| !cancelled.contains(id));
    editors.finds.extend(root.take_block_finds());
    let wanted: Vec<be_host_stack::SearchAsk> = editors
        .finds
        .iter()
        .filter_map(|(_, text)| be_host_blocks::quick_open::search_ask(text))
        .collect();
    be_host_stack::want_searches(be_host_stack::Owner::Root, wanted);
    let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut editors.finds)
        .into_iter()
        .partition(|(_, text)| be_host_blocks::quick_open::ready(text));
    editors.finds = waiting;
    if !ready.is_empty() {
        // The blocks the root shows in an editor, which it lists first; read once for them all.
        let open: Vec<Uuid> = editors
            .opened
            .values()
            .filter_map(|opened| opened.block)
            .collect();
        let blocks = quick_open_blocks(&open);
        for (id, text) in ready {
            let found = blocks_found(&blocks, &text);
            root.answer_block_find(id, found.into_iter().map(openable).collect());
        }
    }
    for (from, block) in root.take_block_opens() {
        let open = be_host_runtime::BlockOpen {
            id: Uuid::from_bytes(block.block),
            block_type: Uuid::from_bytes(block.block_type),
            via: None,
            editor: None,
            // A root that encodes what no host can read opens the block where it opens.
            at: be_sdk_api::ops::decode(&block.at),
        };
        open_block(
            core,
            editors,
            from.map(|from| (from.instance, from.editor)),
            open,
        );
    }
}

/// A block quick open offers, as the root hears it.
pub(super) fn openable(
    block: crate::compositor::palette::OpenableBlock,
) -> be_wasm_root_api::OpenableBlock {
    be_wasm_root_api::OpenableBlock {
        block: block.id.into_bytes(),
        block_type: block.block_type.into_bytes(),
        name: block.name,
        detail: block.detail,
        at: block
            .at
            .as_ref()
            .map(be_sdk_api::ops::encode)
            .unwrap_or_default(),
    }
}

/// The editor that handles a show request from `from` (be-host-blocks' `placing::handler`):
/// the nearest of it and the editors placing it, up to the `shell`, whose manifest accepts show
/// requests, else the shell.
pub(super) fn handler(
    from: Option<(u64, u64)>,
    shell: Option<(u64, u64)>,
    editors: &Editors,
) -> Option<(u64, u64)> {
    let accepts = |key: &(u64, u64)| {
        editors.opened.get(key).is_some_and(|opened| {
            opened
                .app
                .editor(opened.editor.into_bytes())
                .is_some_and(|editor| editor.accepts(be_sdk_manifest::ShellRequest::ShowBlock))
        })
    };
    be_host_blocks::placing::handler(from, shell, accepts, |key| {
        editors.placed.placers.get(key).copied()
    })
}

/// Whether an ask naming `shown` waits for the stack to list its block (`unlisted_yet`): a
/// dialog names none.
pub(super) fn waits_for_listing(core: &crate::HostCore, shown: &be_wasm_root_api::Shown) -> bool {
    match shown {
        be_wasm_root_api::Shown::Block(shown) => unlisted_yet(core, shown.block),
        be_wasm_root_api::Shown::Dialog(_) => false,
    }
}

/// What a child the root opens an editor for shows, as the host opens it (`shown_editor`).
pub(super) enum Shows {
    Block(crate::editors::Opened),
    /// A dialog an editor placed, as be-host-blocks' `dialogs` chose its editor.
    Dialog(be_host_blocks::dialogs::Dialog),
    Creation(be_host_blocks::creations::CreationTarget),
}

/// The app and editor that run what the root's child shows, and how it is opened: a block's
/// editor (`HostCore::editor_of`), a creation's from be-host's templates, or the editor that runs
/// a dialog an editor placed (be-host-blocks' `dialog_editor`).
pub(super) fn shown_editor(
    core: &crate::HostCore,
    shown: &be_wasm_root_api::Shown,
) -> Result<(std::sync::Arc<be_sdk_manifest::AppManifest>, Uuid, Shows), String> {
    let (content, sheet) = match shown {
        be_wasm_root_api::Shown::Block(shown) => {
            return core
                .editor_of(shown)
                .map(|(app, editor, opened)| (app, editor, Shows::Block(opened)));
        }
        be_wasm_root_api::Shown::Dialog(dialog) => (
            be_sdk_api::ops::decode::<be_sdk_api::ChildContent>(&dialog.content)
                .ok_or("the root named a dialog the host cannot read")?,
            dialog.sheet,
        ),
    };
    if let be_sdk_api::ChildContent::Creation { editor, template } = content {
        let (app, target) = core
            .registry
            .creation_app(Uuid::from_bytes(editor), &template)
            .ok_or("no app makes blocks from that template")?;
        return Ok((app, target.editor, Shows::Creation(target)));
    }
    let (app, editor, dialog) =
        be_host_blocks::dialogs::dialog_editor(core.registry.manifests(), content, sheet)?;
    Ok((app, editor, Shows::Dialog(dialog)))
}

/// Whether an ask for an editor of `block` waits: the stack does not list it, but may yet, while
/// the session's block is not listed or the stack has yet to read the block's listing, which
/// `serve_editors` asks it for.
pub(super) fn unlisted_yet(core: &crate::HostCore, block: [u8; 16]) -> bool {
    let block = Uuid::from_bytes(block);
    let query = be_host_stack::Query::Block(block);
    let reading = !be_host_stack::ready(query) && be_host_stack::failure(query).is_none();
    (core.root_session_pending || reading) && be_host_stack::node(block).is_none()
}

/// The `Forwarded` be-host serves for each of the root's instances. Each leaves only by being
/// closed (`Forwarded::close_all`), which an app that goes with its editors open must do before
/// it is dropped, so this has no way to let one go without: `remove`, `retain` and `close_all`
/// close what they let go of, and dropping the whole is left to `close_all` alone.
#[derive(Default)]
pub(super) struct Served(HashMap<u64, Forwarded>);

impl Served {
    pub(super) fn get_or_insert_with(
        &mut self,
        instance: u64,
        make: impl FnOnce() -> Forwarded,
    ) -> &mut Forwarded {
        self.0.entry(instance).or_insert_with(make)
    }

    pub(super) fn get_mut(&mut self, instance: &u64) -> Option<&mut Forwarded> {
        self.0.get_mut(instance)
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = (&u64, &mut Forwarded)> {
        self.0.iter_mut()
    }

    /// Stops serving `instance`, closing its editors first.
    pub(super) fn remove(&mut self, instance: &u64) {
        if let Some(mut forwarded) = self.0.remove(instance) {
            forwarded.close_all();
        }
    }

    /// Stops serving the instances `keep` says no to, closing their editors first.
    pub(super) fn retain(&mut self, mut keep: impl FnMut(&u64, &Forwarded) -> bool) {
        self.0.retain(|instance, forwarded| {
            let kept = keep(instance, forwarded);
            if !kept {
                forwarded.close_all();
            }
            kept
        });
    }

    /// Stops serving every instance, closing their editors first.
    pub(super) fn close_all(&mut self) {
        self.retain(|_, _| false);
    }
}

impl std::ops::Deref for Served {
    type Target = HashMap<u64, Forwarded>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The editors be-host serves the root's apps, by the root's instance each runs in, and the
/// root's asks for editors of blocks the stack does not list yet, which wait until it does.
#[derive(Default)]
pub(super) struct Editors {
    pub(super) served: Served,
    /// How many times the session's editor closed itself (`host.editor-asks`).
    session_closes: u64,
    /// The editors the shell or a placer closed, until the root closed them (`close-editor`).
    pub(super) closing: Vec<(u64, u64)>,
    /// Each editor opened, by the root's instance and the editor: what its app's manifest says
    /// of it, for the statuses of the children it shows.
    pub(super) opened: HashMap<(u64, u64), OpenedFor>,
    pub(super) asks: Vec<(u64, be_wasm_root_api::Shown)>,
    pub(super) openings: Vec<EditorOpening>,
    /// What the root's quick open asked to find (`host.find-blocks`) that waits for the search
    /// index, by the id it is answered by.
    pub(super) finds: Vec<(u64, String)>,
    /// The children each view of the editors the root shows placed, and the editor placing
    /// each, as the root last said (`host.show-children`): what their statuses are worded from
    /// again once a dialog among them told the shell something, and what a show request climbs
    /// to find its handler.
    pub(super) placed: be_host_blocks::child_status::Placed,
    /// The settings artifact settings children accepted, by the artifact, for the host to apply
    /// (`HostCore::store_artifact_settings`).
    pub(super) artifact_applies: Vec<(Uuid, Vec<u8>)>,
    /// Places blocks were opened at (a search hit's), held until an editor showing the block
    /// is open.
    pub(super) reveals: be_host_blocks::reveals::Reveals,
}

/// Each editor the root opened, as drive's `running` lists it.
pub(super) fn running(editors: &Editors) -> Vec<String> {
    be_host_blocks::child_status::running(
        editors
            .opened
            .iter()
            .map(|((instance, _), opened)| (*instance, &*opened.app, opened.block)),
    )
}

/// Takes in the editors the root's editors asked to close (`HostCore::root_closes`), as the
/// stack's instance takes them in (be-host-blocks' `instance_host::act`): the session's editor
/// closing itself is a close of the host, and an editor closing one it placed, or the shell
/// any, has the root let go of its place (`host.editor-asks`). An editor other than the session's
/// closing itself is asked about by what places it, which be-host's editors cannot be yet.
fn hear_closes(core: &mut crate::HostCore, editors: &mut Editors) {
    let shell = editors
        .opened
        .iter()
        .find(|(key, opened)| {
            opened
                .block
                .is_some_and(|block| Some(block) == core.stack.showing)
                && !editors.placed.placers.contains_key(key)
        })
        .map(|(key, _)| *key);
    for (app, asker, block) in std::mem::take(&mut core.root_closes) {
        let from = editors
            .opened
            .iter()
            .find(|((_, editor), opened)| *editor == asker.0 && opened.app.identity.id == app)
            .map(|(key, opened)| (*key, opened.block));
        let Some((from, shows)) = from else {
            continue;
        };
        if shows == Some(block) {
            if Some(from) == shell {
                editors.session_closes += 1;
            } else {
                eprintln!(
                    "be-host: the root's editor {from:?} asked to close itself, which only what \
                     places it may ask about; be-host's root serving cannot ask that yet"
                );
            }
            continue;
        }
        let closed = be_host_blocks::placing::closed_by(
            from,
            shell,
            &Some(block),
            // One already closing is passed over, so a second close of a block shown twice
            // closes its other editor.
            editors
                .opened
                .iter()
                .filter(|(key, _)| !editors.closing.contains(key))
                .map(|(key, opened)| (*key, opened.block)),
            |key| editors.placed.placers.get(key).copied(),
        );
        match closed {
            Some(closed) => editors.closing.push(closed),
            None => eprintln!(
                "be-host: no editor of block {block} is one the root's editor {from:?} may close"
            ),
        }
    }
}

/// Forgets what the editor `editor` watched and, for a dialog, what it was opened to run
/// (`ask_picker`, `ask_export`) once it closes, as be-host does when its own close.
pub(super) fn forget_opened(core: &mut crate::HostCore, editor: u64, opened: &OpenedFor) {
    core.forget_artifact_watch(opened.app.identity.id.clone(), EditorInstanceId(editor));
    if opened.block.is_none() {
        be_host_runtime::forget_picker(EditorInstanceId(editor));
        be_host_runtime::forget_export(EditorInstanceId(editor));
    }
}

/// An editor be-host opened in an app the root spawned: the app's manifest, the editor it opened
/// and its block, none for a dialog (a picker, a rename form, an Export dialog).
pub(super) struct OpenedFor {
    app: std::sync::Arc<be_sdk_manifest::AppManifest>,
    editor: Uuid,
    block: Option<Uuid>,
    /// For a creation dialog (`InstanceRole::Creation`), how its block is being made.
    creation: Option<RootCreation>,
    /// For an artifact's settings, the artifact.
    artifact: Option<Uuid>,
}

/// A creation a root's child runs (be-host-blocks' `Creation`), with the block its editor made,
/// or why not, as it answered (`InstanceEvent::Created`).
pub(super) struct RootCreation {
    creation: be_host_blocks::creations::Creation,
    created: crate::editors::app::Inbox<Result<Uuid, String>>,
}

/// Steps each creation a root's child runs as be-host steps its own (`step_creation`): once
/// its editor is open (and a dialog accepted), asks it to make the block. Answers whether any
/// changed how far it got, which its placer's status says.
pub(super) fn step_creations(
    opened: &mut HashMap<(u64, u64), OpenedFor>,
    served: &mut Served,
) -> bool {
    let mut changed = false;
    for ((instance, editor), opened) in opened.iter_mut() {
        let Some(RootCreation { creation, created }) = opened.creation.as_mut() else {
            continue;
        };
        let Some(forwarded) = served.get_mut(instance) else {
            continue;
        };
        changed |= creation.step(forwarded, EditorInstanceId(*editor), created.take_latest());
    }
    changed
}

/// The status of a child an editor the root embeds placed (`host.show-children`), as
/// be-host-blocks' `child_status` words it from what be-host knows of it: the editor showing it
/// once open, the one that will until then, and how far a creation's block got.
pub(super) fn child_status(
    core: &crate::HostCore,
    opened: &HashMap<(u64, u64), OpenedFor>,
    served: &Served,
    child: &be_wasm_root_api::ShownChild,
    by_shell: bool,
) -> HostChildStatus {
    let shown_in = child.shown_in.as_ref();
    let open = shown_in.and_then(|shown| {
        let opened = opened.get(&(shown.instance, shown.editor))?;
        let forwarded = served.get(&shown.instance)?;
        let manifest = opened.app.editor(opened.editor.into_bytes())?;
        Some((
            manifest,
            opened.block,
            forwarded,
            EditorInstanceId(shown.editor),
        ))
    });
    // Until its editor is open, the editor that will show it says how it is placed.
    let edits = child
        .shows
        .as_ref()
        .filter(|_| open.is_none())
        .and_then(|shows| shown_editor(core, shows).ok());
    let creation = be_host_blocks::creations::creation_status(
        shown_in
            .and_then(|shown| opened.get(&(shown.instance, shown.editor)))
            .and_then(|opened| opened.creation.as_ref())
            .map(|root| &root.creation),
        child.error.as_ref(),
        match &edits {
            Some((_, _, Shows::Creation(target))) => Some(target),
            _ => None,
        },
    );
    be_host_blocks::child_status::child_status(
        child,
        be_host_blocks::child_status::ChildFacts {
            shown: open,
            will_show: edits
                .as_ref()
                .and_then(|(app, editor, _)| app.editor(editor.into_bytes())),
            creation,
            by_shell,
            desktop: core.desktop,
        },
    )
}

/// Opens the editor `opening` asks for in the app the root's instance runs, which must be the
/// one that edits the block.
pub(super) fn open_editor(
    core: &crate::HostCore,
    opening: &EditorOpening,
    served: &mut Served,
    opened_for: &mut HashMap<(u64, u64), OpenedFor>,
) -> Result<OpenedEditor, String> {
    let (app, editor, shows) = shown_editor(core, &opening.shown)?;
    if opening.app.as_deref() != Some(app.identity.id.as_str()) {
        return Err(format!(
            "{} runs it, which the root's instance does not run",
            app.identity.id
        ));
    }
    let instance = crate::editors::app::next_instance();
    let creation =
        match &shows {
            Shows::Creation(target) => Some(RootCreation {
                creation: be_host_blocks::creations::Creation::new(*target),
                created: crate::editors::app::Inbox::new(&app.identity.id, instance, |event| {
                    match event {
                        be_host_runtime::InstanceEvent::Created(created) => Some(created),
                        _ => None,
                    }
                }),
            }),
            _ => None,
        };
    let mut artifact = None;
    let (role, block) = match shows {
        Shows::Block(opened) => (
            InstanceRole::Editor(
                editor,
                EditorBlock {
                    id: opened.id,
                    block_type: opened.block_type,
                    view_block: opened.view_block,
                },
            ),
            Some(opened.id),
        ),
        Shows::Creation(target) => (InstanceRole::Creation(target.editor, target.template), None),
        Shows::Dialog(dialog) => {
            let role = dialog.role(editor);
            match dialog {
                be_host_blocks::dialogs::Dialog::Picker(picker) => be_host_runtime::ask_picker(
                    instance,
                    be_host_runtime::PickerRequest {
                        filter: picker.filter,
                        parent: picker.parent,
                        sheet: picker.sheet,
                    },
                ),
                be_host_blocks::dialogs::Dialog::Export(_, request) => {
                    be_host_runtime::ask_export(instance, request);
                }
                be_host_blocks::dialogs::Dialog::ArtifactSettings(block, _, exporter, data) => {
                    artifact = Some((block.id, exporter, data));
                }
                be_host_blocks::dialogs::Dialog::Rename(..) => {}
            }
            (role, None)
        }
    };
    opened_for.insert(
        (opening.instance, instance.0),
        OpenedFor {
            app: std::sync::Arc::clone(&app),
            editor,
            block,
            creation,
            artifact: artifact.as_ref().map(|(id, ..)| *id),
        },
    );
    let forwarded = served.get_or_insert_with(opening.instance, || Forwarded::new(&app));
    // The session's own editor is the shell, as be-host's own UI makes it (`set_shell`): what
    // only the shell hears (be3:desktop's windows, contacts, the screen's input) is its.
    if block.is_some() && block == core.stack.showing {
        forwarded.set_shell(instance);
    }
    let frames = match &artifact {
        Some((_, exporter, data)) => forwarded.open_artifact(
            instance,
            role,
            exporter,
            data,
            core.stack.client,
            core.registry.app_block_types(),
        ),
        None => forwarded.open(
            instance,
            role,
            core.stack.client,
            core.registry.app_block_types(),
        ),
    };
    Ok(OpenedEditor {
        editor: instance.0,
        frames,
        name: app.identity.name.clone(),
    })
}

/// The blocks quick open offers by name before anything is typed, those `open` in an editor
/// first.
pub(super) fn quick_open_blocks(open: &[Uuid]) -> Vec<crate::compositor::palette::OpenableBlock> {
    be_host_blocks::quick_open::graph_blocks(open, crate::compositor::palette::type_name)
}

/// Quick open's blocks for what is `typed`, as be-host's own palette finds them (`found_blocks`),
/// for an ask that cannot watch them (a root's `host.find-blocks`).
pub(super) fn blocks_found(
    blocks: &[crate::compositor::palette::OpenableBlock],
    typed: &str,
) -> Vec<crate::compositor::palette::OpenableBlock> {
    be_host_blocks::quick_open::quick_open(blocks, typed, crate::compositor::palette::type_name)
}
