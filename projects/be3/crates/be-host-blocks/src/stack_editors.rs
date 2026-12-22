//! The editors the block stack's instance opens in apps the root spawned (`be3:stack`'s editor
//! calls): one `Forwarded` for each of the root's
//! instances, which serves what each app's editors ask through the root as be-host serves the
//! root's (be-host's `root/own_stack/serving.rs`), with what the instance reaches of a host
//! (`InstanceHost`).

use std::{rc::Rc, sync::Arc};

use be_lib_stable_hash::HashMap;
use be_sdk_api::{EditorInstanceId, shell_types::ShellMessage};
use be_sdk_manifest::AppManifest;
use be_wasm_host_types::ViewSize;
use be_wasm_stack_api::{EditorApp, OpenedEditor, RelayedFrames, Shown, ShownBlock, ShownChild};
use uuid::Uuid;

use crate::child_status::{OpenedEditor as Opened, Placed, PlacingView};
use crate::dialogs::Dialog;
use crate::forwarded::Forwarded;
use crate::instance_host::{InstanceHost, Raised, RaisedTargets};
use crate::serving::{AppCatalog, EditorBlock, InstanceRole};

/// The editors the stack's instance serves (be-host-stack's `instance::Editors`).
#[derive(Default)]
pub struct StackEditors {
    /// The `Forwarded` of each of the root's instances it opened an editor in.
    served: HashMap<u64, Forwarded<InstanceHost>>,
    /// Each editor it opened, by the root's instance and the editor: its app and editor, what it
    /// accepts of what editors ask the shell and what its placer's status of it says, and the
    /// block it shows, which the stack keeps listed while it shows; none for a dialog.
    opened: HashMap<(u64, u64), Opened>,
    /// The blocks asked after since the last step, which the stack lists.
    asked: Vec<Uuid>,
    /// The last editor it opened, whose instance ids it counts up from.
    last_editor: u64,
    /// What the editors answered the frames the root forwarded, for the next step to hand on.
    relayed: Vec<RelayedFrames>,
    /// The children each view of an editor places and the editor placing each, as the root
    /// last showed them (`show_children`).
    placed: Placed,
    /// Whether the session's editor is the desktop shell (`StartConfig`'s `desktop`), which
    /// alone shows program windows.
    desktop: bool,
    /// What the `InstanceHost` of each app it serves shares: the person's focus, and what each
    /// dialog it opened runs.
    shared: crate::instance_host::Shared,
    /// Whether an editor said something its placer hears since the last step, which every view's
    /// statuses are worded again for.
    told: bool,
    /// The revision error (`be_host_stack::revisions::error`) of each block a child the root
    /// shows edits, as its placer's status last said it: a view whose child's changes is worded
    /// again as it changes, as be-host words its own children each frame.
    revision_errors: std::collections::HashMap<Uuid, Option<String>>,
    /// The templates of the apps staged, read again once they are others, which a creation's
    /// dialog is chosen from.
    templates: crate::creations::Templates,
    templates_of: crate::read_from::ReadFrom<be_host_stack::apps::Apps>,
    /// Each creation it opened, by the root's instance and the editor.
    creations: HashMap<(u64, u64), crate::creations::Creation>,
    /// The block each creation's editor made, or why not, as it last answered, until its
    /// creation's next step.
    created: HashMap<(u64, u64), Result<Uuid, String>>,
    /// How many times the session's editor closed itself (`EditorAsks::session_closes`).
    session_closes: u64,
    /// The editors the shell or a placer closed, until the root closed them (`close_editor`).
    closing: Vec<(u64, u64)>,
    /// Places blocks were opened at (a search hit's), until the editor showing them is open.
    reveals: crate::reveals::Reveals,
    /// What quick open was asked to find since the last step (`find_blocks`) that the search
    /// index has not answered yet, which the step wants searched.
    searching: Vec<String>,
    /// What its editors raised since the last step, which the `InstanceHost` of each app it
    /// serves hands it.
    raised: Raised,
    /// The blocks its editors asked to leave since the instance last took them
    /// (`take_leaving`).
    leaving: Vec<Uuid>,
    /// The apps staged the catalog was last read from: read again only once they are others
    /// (`changed_block_types`).
    catalog_of: crate::read_from::ReadFrom<be_host_stack::apps::Apps>,
    /// The host components this device runs (projects/be3/guides/blocks/hosted.md, "Hosting"), which the root
    /// runs as headless editors (`headless`).
    hosts: crate::hosting::Hosts,
    /// The host component of each block type, read again once the apps staged are others.
    hosted: crate::hosting::HostedTypes,
    hosted_of: crate::read_from::ReadFrom<be_host_stack::apps::Apps>,
    /// The headless editors it wants the root to run (`headless`).
    headless: crate::instance_host::Headless,
    /// Which blocks this device hosts, which its editors are told (`InstanceHost::hosting`).
    hosting: crate::instance_host::Hosting,
    /// What its editors asked of the platform, which it asks its root for (`be3:stack`'s `services`).
    services: crate::instance_services::Services,
    /// What changed in the stack since the hosts last looked (the account's access).
    changes: Option<be_host_stack::ChangeWatch>,
    /// The artifacts its editors watch, each with its session, whose exporter the root runs
    /// as a headless editor (projects/be3/guides/blocks/host.md, "Artifacts").
    artifacts: crate::artifacts::Artifacts<crate::instance_host::InstanceArtifact>,
    /// What its editors said they watch since the artifacts last heard (`artifact-watch`).
    watches: Vec<(crate::artifacts::Watcher, Vec<Uuid>)>,
    /// What its editors watch and call of the published interfaces the stack publishes itself
    /// (an account's storage), which the stack reads as be-host reads its own editors'.
    served_watching: crate::forwarded::ServedWatching,
    /// How many of its `services` calls of its root wait for their answer.
    asking: Rc<std::cell::Cell<usize>>,
    /// The transfers of blocks between containers its editors asked for, under way.
    transfers: crate::transfers::Transfers,
    /// The types its editors' transfers named their blocks by, before the stack lists them.
    transfer_types: HashMap<Uuid, Uuid>,
}

/// What an editor the stack's instance opens shows: a block, a dialog an editor placed, or a
/// creation from a template.
enum Opening {
    Block(EditorBlock),
    Dialog(Dialog),
    Creation(crate::creations::CreationTarget),
}

impl StackEditors {
    /// The app and editor that show `shown`, and what it opens on (a block, or a dialog an
    /// editor placed), or why none does; none while the stack may yet list its block.
    fn chosen(
        &mut self,
        shown: &Shown,
        shell: Option<be_host_stack::instance::Shell>,
    ) -> Option<Result<(Arc<AppManifest>, Uuid, Opening), String>> {
        if let Shown::Block(shown) = shown {
            let block = Uuid::from_bytes(shown.block);
            self.asked.push(block);
            if unlisted_yet(block) {
                return None;
            }
        }
        Some(self.opening_of(shown, shell))
    }

    /// The app and editor that show `shown`, and what it opens on, as `chosen`, its block
    /// listed or not (`opening`), from the templates of the apps staged now.
    fn opening_of(
        &mut self,
        shown: &Shown,
        shell: Option<be_host_stack::instance::Shell>,
    ) -> Result<(Arc<AppManifest>, Uuid, Opening), String> {
        self.read_templates();
        opening(&self.templates, shown, shell)
    }

    /// Steps each creation it opened (be-host-blocks' `Creation`): once its editor is open (and
    /// its dialog accepted), asks it to make the block. One whose progress changed has every
    /// view's statuses worded again, as a dialog's telling does.
    fn step_creations(&mut self) {
        for (key, creation) in &mut self.creations {
            let Some(forwarded) = self.served.get_mut(&key.0) else {
                continue;
            };
            let created = self.created.remove(key);
            self.told |= creation.step(forwarded, EditorInstanceId(key.1), created);
        }
    }

    /// Reads the templates again once the apps staged are others.
    fn read_templates(&mut self) {
        let apps = be_host_stack::apps::apps();
        if self.templates_of.changed(&apps) {
            self.templates = crate::creations::Templates::of(apps.manifests());
        }
    }
}

/// The app and editor that show `shown`, and what it opens on: a block's editor (`editor_of`), a
/// creation's from `templates`, or a dialog's (be-host-blocks' `dialogs`).
fn opening(
    templates: &crate::creations::Templates,
    shown: &Shown,
    shell: Option<be_host_stack::instance::Shell>,
) -> Result<(Arc<AppManifest>, Uuid, Opening), String> {
    let dialog = match shown {
        Shown::Block(shown) => {
            return editor_of(shown, shell)
                .map(|(app, editor, block)| (app, editor, Opening::Block(block)));
        }
        Shown::Dialog(dialog) => dialog,
    };
    let content = be_sdk_api::ops::decode::<be_sdk_api::ChildContent>(&dialog.content)
        .ok_or("the root named a dialog the stack cannot read")?;
    if let be_sdk_api::ChildContent::Creation { editor, template } = content {
        let (app, target) = templates
            .find(Uuid::from_bytes(editor), &template)
            .ok_or("no app makes blocks from that template")?;
        return Ok((app, target.editor, Opening::Creation(target)));
    }
    let manifests = be_host_stack::apps::manifests();
    crate::dialogs::dialog_editor(&manifests, content, dialog.sheet)
        .map(|(app, editor, dialog)| (app, editor, Opening::Dialog(dialog)))
}

impl StackEditors {
    /// The root's instance the editor `editor` runs in, which it was opened in.
    fn instance_of(&self, editor: EditorInstanceId) -> Option<u64> {
        self.opened
            .keys()
            .find(|(_, opened)| *opened == editor.0)
            .map(|(instance, _)| *instance)
    }

    /// The block a file picked for the editor `key` is stored in (`services.pick-file`), as one
    /// dropped on it is: its own, or for an editor of no block (a creation's dialog) the
    /// nearest of its placers' that has one, which the block it makes goes into.
    fn staging_block(&self, mut key: (u64, u64)) -> Option<Uuid> {
        for _ in 0..=self.placed.placers.len() {
            if let Some(block) = self.opened.get(&key).and_then(|opened| opened.block) {
                return Some(block);
            }
            key = *self.placed.placers.get(&key)?;
        }
        None
    }

    /// Has the editor that copied since render each representation it offered without a body,
    /// so the root is handed the copy whole (`Services::copying`).
    fn render_copy(&mut self) {
        let Some((editor, offer)) = self.services.take_offer() else {
            return;
        };
        let Some(forwarded) = self
            .instance_of(editor)
            .and_then(|instance| self.served.get_mut(&instance))
        else {
            return;
        };
        let renders: Vec<(u64, usize)> = offer
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.body.is_none())
            .filter_map(|(place, item)| {
                let request = forwarded.render_clip(editor, offer.serial, item.format.clone())?;
                Some((request, place))
            })
            .collect();
        self.services.copying(editor, offer.items, renders);
    }

    /// Lets go of what it kept of the editors `gone` names, which closed.
    fn forget(&mut self, gone: impl Fn(&(u64, u64)) -> bool) {
        self.placed.forget(gone);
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
        let shell = self.shell(showing);
        let placers = &self.placed.placers;
        let Some((instance, editor)) = crate::placing::handler(
            from,
            shell,
            |key| self.accepts_request(key, be_sdk_manifest::ShellRequest::ShowBlock),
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

    /// The views showing a child whose block's revision error changed since its placer was last
    /// told (`revision_errors`), which keeps each block's as it is now.
    fn revision_errors_changed(&mut self) -> Vec<PlacingView> {
        let opened = &self.opened;
        let (changed, errors) = self.placed.errors_changed(
            &self.revision_errors,
            |shown| opened.get(&(shown.instance, shown.editor))?.block,
            be_host_stack::revisions::error,
        );
        self.revision_errors = errors;
        changed
    }

    /// Whether the editor `key` accepts `request` of what editors ask the shell.
    fn accepts_request(&self, key: &(u64, u64), request: be_sdk_manifest::ShellRequest) -> bool {
        self.opened
            .get(key)
            .and_then(Opened::manifest)
            .is_some_and(|manifest| manifest.accepts.contains(&request))
    }

    /// Tells the editors placing `views` how each child they place is, from what the root last
    /// showed of them (be-host-blocks' `child_status`); the `shell` is the session's editor.
    fn word_children(
        &mut self,
        views: Vec<PlacingView>,
        shell: Option<be_host_stack::instance::Shell>,
    ) {
        self.read_templates();
        let (opened, served, desktop) = (&self.opened, &self.served, self.desktop);
        let (templates, creations) = (&self.templates, &self.creations);
        let opening_of = |shows: &Shown| opening(templates, shows, shell);
        let mut worded = Vec::new();
        self.placed.word(
            views,
            |view @ (instance, editor, _), child| {
                let by_shell = served
                    .get(&instance)
                    .is_some_and(|forwarded| forwarded.is_shell(EditorInstanceId(editor)));
                let shown = child.shown_in.as_ref().and_then(|shown| {
                    let opened = opened.get(&(shown.instance, shown.editor))?;
                    let forwarded = served.get(&shown.instance)?;
                    Some((
                        opened.manifest()?,
                        opened.block,
                        forwarded,
                        EditorInstanceId(shown.editor),
                    ))
                });
                // Until its editor is open, the editor that will show it.
                let will_show = match (&shown, &child.shows) {
                    (None, Some(shows)) => opening_of(shows).ok(),
                    _ => None,
                };
                let creation = crate::creations::creation_status(
                    child
                        .shown_in
                        .as_ref()
                        .and_then(|shown| creations.get(&(shown.instance, shown.editor))),
                    child.error.as_ref(),
                    match &will_show {
                        Some((_, _, Opening::Creation(target))) => Some(target),
                        _ => None,
                    },
                );
                crate::child_status::child_status(
                    view,
                    child,
                    crate::child_status::ChildFacts {
                        shown,
                        will_show: will_show
                            .as_ref()
                            .and_then(|(app, id, _)| app.editor(id.into_bytes())),
                        creation,
                        by_shell,
                        desktop,
                    },
                )
            },
            |view, statuses| worded.push((view, statuses)),
        );
        for ((instance, editor, view), statuses) in worded {
            if let Some(forwarded) = self.served.get_mut(&instance) {
                forwarded.show_children(
                    EditorInstanceId(editor),
                    be_sdk_api::ViewId(view),
                    statuses,
                );
            }
        }
    }

    /// The session's editor, the one showing `showing` that nothing places.
    fn shell(&self, showing: Option<Uuid>) -> Option<(u64, u64)> {
        self.opened
            .iter()
            .find(|(key, opened)| {
                opened.block.is_some()
                    && opened.block == showing
                    && !self.placed.placers.contains_key(key)
            })
            .map(|(key, _)| *key)
    }

    /// Works out again, from what its editors say of themselves and how they are placed, what
    /// those say of the rest: each editor that shows within one that presents is presented, and
    /// the focus is where the shell says, on into the child it places showing that block that
    /// says a block of its own, the innermost such.
    fn follow_states(&mut self) {
        let (served, placed) = (&self.served, &self.placed);
        let said =
            |(instance, editor): (u64, u64)| served.get(&instance)?.said(EditorInstanceId(editor));
        let presents = |key| said(key).is_some_and(|said| said.presents);
        let presented: Vec<((u64, u64), bool)> = self
            .opened
            .keys()
            .map(|key| (*key, placed.around(*key).any(presents)))
            .collect();
        let shell = self.opened.keys().copied().find(|(instance, editor)| {
            served
                .get(instance)
                .is_some_and(|forwarded| forwarded.is_shell(EditorInstanceId(*editor)))
        });
        let mut placer = shell;
        let mut focus = shell.and_then(|shell| said(shell)?.focus.clone());
        while let (Some(within), Some(block)) =
            (placer, focus.as_ref().and_then(|focus| focus.block_id))
        {
            let inner = placed.within(within).into_iter().find_map(|child| {
                let shows = self.opened.get(&child)?.block?;
                let says = said(child)?.focus.as_ref()?;
                (shows.into_bytes() == block && says.block_id.is_some())
                    .then(|| (child, says.clone()))
            });
            placer = inner.as_ref().map(|(child, _)| *child);
            focus = inner.map(|(_, says)| says).or(focus);
        }
        *self.shared.focus.borrow_mut() = focus;
        for ((instance, editor), presented) in presented {
            if let Some(forwarded) = self.served.get_mut(&instance) {
                forwarded.set_presented(EditorInstanceId(editor), presented);
            }
        }
    }

    /// Starts and stops the host components of the blocks this device hosts now, which the
    /// root runs as headless editors: those of the blocks its editors show, and those kept.
    fn step_hosts(&mut self) {
        let apps = be_host_stack::apps::apps();
        if self.hosted_of.changed(&apps) {
            self.hosted = crate::hosting::HostedTypes::of(apps.manifests());
        }
        let graph_changed = self
            .changes
            .get_or_insert_with(be_host_stack::ChangeWatch::new)
            .take()
            .graph;
        let mut runner = crate::instance_host::Runner {
            editing: self
                .opened
                .values()
                .filter_map(|opened| opened.block)
                .collect(),
            headless: &mut self.headless,
            served: &mut self.served,
            last_editor: &mut self.last_editor,
            hosting: &self.hosting,
        };
        self.hosts.step(&self.hosted, &mut runner, graph_changed);
    }

    /// Keeps the artifacts its editors watch made: a session of each, whose exporter the root
    /// runs as a headless editor, polled for the states the watching editors are told.
    fn step_artifacts(&mut self) {
        self.artifacts.hear(std::mem::take(&mut self.watches));
        let manifests = be_host_stack::apps::manifests();
        let next = std::cell::Cell::new(self.last_editor);
        let cx = crate::instance_host::ArtifactCx {
            headless: &self.headless,
            served: &self.served,
        };
        self.artifacts.poll(&cx, |id, descriptor| {
            let (app, editor) = crate::artifacts::artifact_editor(
                &manifests,
                descriptor.source_type,
                &descriptor.exporter,
            )?;
            let block_type = be_host_stack::node(id)
                .map(|node| node.content_type)
                .ok_or("the artifact is not listed")?;
            next.set(next.get() + 1);
            Ok(crate::instance_host::InstanceArtifact::new(
                next.get(),
                app,
                crate::instance_host::Exporter {
                    editor,
                    block: EditorBlock {
                        id,
                        block_type,
                        view_block: None,
                    },
                    source: *descriptor.source,
                    exporter: descriptor.exporter.clone(),
                    data: descriptor.settings.clone(),
                },
            ))
        });
        self.last_editor = next.get();
        crate::instance_host::serve_exporters(
            &mut self.artifacts,
            &mut self.headless,
            &mut self.served,
        );
        // Every watching editor is told the states, as be-host tells its own.
        let states = self.artifacts.states().to_vec();
        for (instance, editor) in self.opened.keys() {
            let Some(forwarded) = self.served.get_mut(instance) else {
                continue;
            };
            let watcher = (forwarded.app_id().to_owned(), EditorInstanceId(*editor));
            if self.artifacts.watches(&watcher) {
                forwarded.set_artifact_states(EditorInstanceId(*editor), states.clone());
            }
        }
    }

    /// Acts on what its editors raised since the last step (`instance_host::act`), the
    /// session's editor being the one showing `showing`.
    fn act_on_raised(&mut self, showing: Option<Uuid>) {
        let raised = std::mem::take(&mut *self.raised.borrow_mut());
        for (editor, event) in raised {
            // Each editor it opened has an id of its own, whichever of the root's instances: one
            // it shows, or a headless one (an artifact's exporter).
            let from = self
                .opened
                .keys()
                .find(|(_, opened)| *opened == editor.0)
                .copied()
                .or_else(|| {
                    let (instance, _) = self.headless.state(editor.0)?;
                    Some((instance?, editor.0))
                });
            // The block a creation's editor made, or why not, which its creation's next step
            // hears.
            if let crate::serving::ServedEvent::Created(created) = event {
                if let Some(from) = from {
                    self.created.insert(from, created);
                }
                continue;
            }
            crate::instance_host::act(
                from,
                event,
                &mut Acting {
                    editors: self,
                    showing,
                },
            );
        }
    }

    /// Asks its root (`be3:stack`'s `services`) for what its editors asked of the platform since,
    /// each a call of its own answered when done: a pick or save answers the editor that asked
    /// (`Services::answer`), or that it failed. One whose editor the root no longer shows is
    /// answered as closed. At most `MAX_SERVICE_REQUESTS` calls wait at once; what is asked past
    /// that waits in the editors' queue (`Services::take`), bounded there.
    fn ask_platform(&mut self) {
        use crate::instance_services::Asked;
        use be_wasm_stack_api::services::guest as services;
        let free = be_wasm_stack_api::MAX_SERVICE_REQUESTS.saturating_sub(self.asking.get());
        for (id, editor, asked) in self.services.take(free) {
            let Some((instance, app)) = self.instance_of(editor).and_then(|instance| {
                let app = self.served.get(&instance)?.app_id().to_owned();
                Some((instance, app))
            }) else {
                self.services.closed(editor);
                continue;
            };
            let block = self.staging_block((instance, editor.0));
            let (asking, answered) = (Rc::clone(&self.asking), self.services.clone());
            asking.set(asking.get() + 1);
            be_wasm_ops::guest::spawn(async move {
                let answer = match asked {
                    Asked::PickFile(filter) => Some(match block {
                        Some(block) => {
                            let filter = be_sdk_api::ops::encode(&filter);
                            services::pick_file(instance, app, block.into_bytes(), filter).await
                        }
                        None => Ok(be_sdk_api::ops::encode::<be_sdk_api::StoredPick>(&Err(
                            "a file is picked for an editor placed in a block".to_owned(),
                        ))),
                    }),
                    Asked::SaveFile(file) => Some(
                        services::save_file(instance, app, be_sdk_api::ops::encode(&file)).await,
                    ),
                    Asked::OpenLink(url) => {
                        let _ = services::open_link(instance, app, url).await;
                        None
                    }
                    Asked::Copy(items) => {
                        let items = items.iter().map(be_sdk_api::ops::encode).collect();
                        let _ = services::copy(instance, app, items).await;
                        None
                    }
                    Asked::SetPushDevice(on) => {
                        let set = services::set_push_device(instance, app, on).await;
                        answered.answer_push(
                            id,
                            set.unwrap_or_else(|error| Err(format!("the root answered {error:?}"))),
                        );
                        None
                    }
                };
                asking.set(asking.get() - 1);
                match answer {
                    Some(Ok(answer)) => {
                        answered.answer(id, &answer);
                    }
                    Some(Err(error)) => answered.fail(id, &format!("the root answered {error:?}")),
                    None => {}
                }
                be_host_base::host::wake();
            });
        }
    }

    /// Does `act` with its transfers, run on its editors and the stack (`Acting`) for the
    /// session showing `showing`.
    fn transfer(
        &mut self,
        showing: Option<Uuid>,
        act: impl FnOnce(&mut crate::transfers::Transfers, &mut Acting<'_>),
    ) {
        self.hold_transfers();
        let mut transfers = std::mem::take(&mut self.transfers);
        act(
            &mut transfers,
            &mut Acting {
                editors: self,
                showing,
            },
        );
        self.transfers = transfers;
        // The types are kept only for the blocks still under way.
        let under_way: std::collections::HashSet<Uuid> = self.transfers.blocks().collect();
        self.transfer_types
            .retain(|block, _| under_way.contains(block));
    }

    /// Holds its transfers for the account and organization open now: what was queued for
    /// another (or before signing out) is forgotten, with the types it was told of, as be-host
    /// forgets its own (`account_switched`).
    fn hold_transfers(&mut self) {
        if self.transfers.hold_for(be_host_stack::identity()) {
            self.transfer_types.clear();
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
                .filter(|(_, opened)| opened.block == Some(block))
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
    fn busy(&self) -> Vec<String> {
        use crate::artifacts::ArtifactSession;
        // An artifact asked to be made again (its settings applied, say) is made by its
        // exporter, which nothing else waits on until it answers.
        let remaking = self
            .artifacts
            .sessions()
            .any(|session| session.regenerating());
        self.transfers
            .busy()
            .into_iter()
            .chain([(remaking, "an artifact is being made again")])
            .filter_map(|(busy, reason)| busy.then(|| reason.to_owned()))
            .collect()
    }

    fn start(&mut self, desktop: bool) {
        self.desktop = desktop;
    }

    fn running(&self) -> Vec<String> {
        crate::child_status::running(
            self.opened
                .iter()
                .map(|((instance, _), opened)| (*instance, &*opened.app, opened.block)),
        )
    }

    fn editor_of(
        &mut self,
        shown: &Shown,
        shell: Option<be_host_stack::instance::Shell>,
    ) -> Option<Result<EditorApp, String>> {
        let chosen = self.chosen(shown, shell)?;
        // The desktop shell's windows float on the desktop.
        let desktop = self.desktop;
        Some(chosen.map(|(app, editor, _)| {
            crate::apps::to_spawn(
                &app,
                editor,
                desktop && editor == be_sdk_manifest::DESKTOP_EDITOR,
            )
        }))
    }

    fn open_editor(
        &mut self,
        instance: u64,
        shown: &Shown,
        client: Uuid,
        shell: Option<be_host_stack::instance::Shell>,
    ) -> Option<Result<OpenedEditor, String>> {
        let (app, editor, opening) = match self.chosen(shown, shell)? {
            Ok(chosen) => chosen,
            Err(why) => return Some(Err(why)),
        };
        self.last_editor += 1;
        let opened = EditorInstanceId(self.last_editor);
        let block = match &opening {
            Opening::Block(block) => Some(block.id),
            Opening::Dialog(_) | Opening::Creation(_) => None,
        };
        self.opened.insert(
            (instance, opened.0),
            Opened {
                app: Arc::clone(&app),
                editor,
                block,
            },
        );
        let catalog = Arc::new(AppCatalog::of(&be_host_stack::apps::manifests()));
        let forwarded = self.served.entry(instance).or_insert_with(|| {
            Forwarded::with_host(
                &app,
                InstanceHost::new(
                    instance,
                    Rc::clone(&self.raised),
                    Rc::clone(&self.hosting),
                    self.services.clone(),
                    self.shared.clone(),
                ),
            )
        });
        // The session's own editor is the shell (`set_shell`): the dialogs editors ask for show
        // in it.
        if block.is_some() && shell.map(|shell| shell.session) == block {
            forwarded.set_shell(opened);
        }
        let frames = match opening {
            Opening::Block(block) => forwarded.open(
                opened,
                InstanceRole::Editor(editor, block),
                client,
                &catalog,
            ),
            Opening::Creation(target) => {
                let role = InstanceRole::Creation(target.editor, Arc::clone(&target.template));
                self.creations.insert(
                    (instance, opened.0),
                    crate::creations::Creation::new(target),
                );
                forwarded.open(opened, role, client, &catalog)
            }
            Opening::Dialog(dialog) => {
                let role = dialog.role(editor);
                let artifact = match &dialog {
                    Dialog::ArtifactSettings(_, _, exporter, data) => {
                        Some((exporter.clone(), data.clone()))
                    }
                    _ => None,
                };
                // What it runs, which its host answers as it opens (a picker's picks, an
                // Export dialog's request) and a commit applies (an artifact's settings).
                self.shared.dialogs.borrow_mut().insert(opened, dialog);
                match artifact {
                    Some((exporter, data)) => {
                        forwarded.open_artifact(opened, role, &exporter, &data, client, &catalog)
                    }
                    None => forwarded.open(opened, role, client, &catalog),
                }
            }
        };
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
        let key = (instance, editor);
        let editor = EditorInstanceId(editor);
        // The last commit replaces those before.
        let commit = messages.iter().rev().find_map(|message| match message {
            ShellMessage::CommitChild(commit) => Some(commit.clone()),
            _ => None,
        });
        forwarded.shell_told(editor, messages);
        self.told = true;
        // The commit of a creation its placer sent, which makes its block.
        if let Some(creation) = self.creations.get_mut(&key)
            && let Some(commit) = &commit
        {
            creation.commit = Some(commit.clone());
        }
        // Accepted artifact settings its placer committed, which the stack applies.
        let artifact = match self.shared.dialogs.borrow().get(&editor) {
            Some(Dialog::ArtifactSettings(block, ..)) => Some(block.id),
            _ => None,
        };
        if commit.is_some()
            && let Some(artifact) = artifact
            && let Some(draft) = forwarded
                .said(editor)
                .and_then(|said| said.artifact_draft.clone())
        {
            self.artifacts
                .store_settings::<crate::instance_host::ArtifactCx<'static>>(artifact, draft);
        }
    }

    fn report_editor(&mut self, instance: u64, editor: u64, state: Vec<u8>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        // A root that encodes what no editor can read has nothing to relay.
        let Some(state) = be_sdk_api::ops::wire::decode::<
            be_sdk_api::ops::wire::Schema,
            be_sdk_api::EditorState,
        >(&state) else {
            return;
        };
        let id = EditorInstanceId(editor);
        let said = |forwarded: &Forwarded<InstanceHost>| {
            forwarded
                .said(id)
                .map(|said| (said.presents, said.focus.clone()))
        };
        let before = said(forwarded);
        forwarded.report(id, state);
        self.told = true;
        // Those of the rest go by these alone.
        if said(forwarded) != before {
            self.follow_states();
        }
    }

    fn close_editor(&mut self, instance: u64, editor: u64) {
        if let Some(forwarded) = self.served.get_mut(&instance) {
            // What it watched of artifacts goes with it.
            let watcher = (forwarded.app_id().to_owned(), EditorInstanceId(editor));
            self.artifacts.closed(watcher);
            forwarded.close(EditorInstanceId(editor));
        }
        self.services.closed(EditorInstanceId(editor));
        self.closing.retain(|key| *key != (instance, editor));
        self.shared
            .dialogs
            .borrow_mut()
            .remove(&EditorInstanceId(editor));
        self.creations.remove(&(instance, editor));
        self.created.remove(&(instance, editor));
        if let Some(block) = self
            .opened
            .remove(&(instance, editor))
            .and_then(|opened| opened.block)
        {
            self.reveals.closed(block);
            // What its editor simulated it at goes with the last that shows it, as be-host's
            // own goes with the editor of the block.
            if !self.opened.values().any(|shown| shown.block == Some(block)) {
                be_host_stack::simulate_access(block, None);
            }
        }
        self.forget(|key| *key == (instance, editor));
        self.follow_states();
    }

    fn let_go(&mut self, instance: u64) {
        // What it was asked to close goes with it.
        self.closing.retain(|(of, _)| *of != instance);
        if let Some(forwarded) = self.served.get(&instance) {
            let app = forwarded.app_id().to_owned();
            let editors: Vec<u64> = self
                .opened
                .keys()
                .filter(|(of, _)| *of == instance)
                .map(|(_, editor)| *editor)
                .collect();
            for editor in editors {
                self.artifacts
                    .closed((app.clone(), EditorInstanceId(editor)));
                self.services.closed(EditorInstanceId(editor));
            }
        }
        if let Some(mut forwarded) = self.served.remove(&instance) {
            forwarded.close_all();
        }
        {
            let mut dialogs = self.shared.dialogs.borrow_mut();
            for (_, editor) in self.opened.keys().filter(|(of, _)| *of == instance) {
                dialogs.remove(&EditorInstanceId(*editor));
            }
        }
        self.opened.retain(|(of, _), _| *of != instance);
        self.creations.retain(|(of, _), _| *of != instance);
        self.created.retain(|(of, _), _| *of != instance);
        self.forget(|(of, _)| *of == instance);
        self.follow_states();
        // Their host components ended with the app: the hosts start them again no more until
        // their blocks stop being this device's to host.
        self.headless.let_go(instance);
    }

    fn forward(&mut self, instance: u64, frames: Vec<Vec<u8>>) {
        let Some(forwarded) = self.served.get_mut(&instance) else {
            return;
        };
        match forwarded.receive(frames) {
            Ok(frames) => self.relayed.push(RelayedFrames {
                instance,
                frames,
                broke: None,
            }),
            // It broke the app protocol: its editors are served no more, and the root stops it.
            Err(why) => {
                self.let_go(instance);
                self.relayed.push(RelayedFrames {
                    instance,
                    frames: Vec::new(),
                    broke: Some(why),
                });
            }
        }
    }

    fn show_children(
        &mut self,
        instance: u64,
        editor: u64,
        view: u64,
        children: Vec<ShownChild>,
        shell: Option<be_host_stack::instance::Shell>,
    ) {
        let shown = self.placed.show((instance, editor, view), children);
        self.follow_states();
        self.word_children(vec![shown], shell);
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

    fn want_listed(&mut self, block: Uuid) {
        self.asked.push(block);
    }

    fn take_leaving(&mut self) -> Vec<Uuid> {
        std::mem::take(&mut self.leaving)
    }

    fn headless(&self) -> Vec<be_wasm_stack_api::HeadlessEditor> {
        self.headless.listed()
    }

    fn open_headless(
        &mut self,
        instance: u64,
        key: u64,
        client: Uuid,
    ) -> Result<OpenedEditor, String> {
        let catalog = Arc::new(AppCatalog::of(&be_host_stack::apps::manifests()));
        let (raised, hosting) = (Rc::clone(&self.raised), Rc::clone(&self.hosting));
        let (services, shared) = (self.services.clone(), self.shared.clone());
        self.headless
            .open(&mut self.served, instance, key, client, &catalog, |app| {
                Forwarded::with_host(
                    app,
                    InstanceHost::new(instance, raised, hosting, services, shared),
                )
            })
    }

    fn headless_failed(&mut self, key: u64, why: String) {
        eprintln!("be-host-stack: the host component {key} failed: {why}");
        self.headless.failed(key, why);
    }

    fn previewed(&self) -> std::collections::BTreeSet<Uuid> {
        self.placed.previewed()
    }

    fn editor_asks(&self) -> be_wasm_stack_api::EditorAsks {
        be_wasm_stack_api::EditorAsks {
            generation: 0,
            session_closes: self.session_closes,
            phone_layout: self.served.values().any(Forwarded::phone_layout),
            editors: self
                .closing
                .iter()
                .map(|(instance, editor)| be_wasm_stack_api::OpenedIn {
                    instance: *instance,
                    editor: *editor,
                })
                .collect(),
        }
    }

    fn kept_hosting(&self) -> Vec<be_wasm_stack_api::HostedBlock> {
        let mut kept: Vec<be_wasm_stack_api::HostedBlock> = self
            .hosts
            .kept()
            .into_iter()
            .map(|kept| {
                // Named after itself, else its type, as be-host names its own.
                let name = be_host_stack::node(kept.block)
                    .and_then(|node| node.metadata.name())
                    .or_else(|| {
                        be_host_stack::apps::block_type(kept.block_type)
                            .map(|block_type| block_type.display_name)
                    })
                    .unwrap_or_else(|| "Untitled".to_owned());
                be_wasm_stack_api::HostedBlock {
                    block: kept.block.into_bytes(),
                    name,
                    stands: kept.stands,
                }
            })
            .collect();
        kept.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then(left.block.cmp(&right.block))
        });
        kept
    }

    fn host(&mut self, block: Uuid, block_type: Uuid) {
        self.hosts.host(crate::serving::EditorBlock {
            id: block,
            block_type,
            view_block: None,
        });
    }

    fn stop_hosting(&mut self, block: Uuid) {
        self.hosts.keep(block, false);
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
        let apps = be_host_stack::apps::apps();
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
        let types = be_host_stack::apps::block_types(be_host_stack::apps::apps().manifests());
        let type_name = |block_type: Uuid| {
            types
                .get(&block_type)
                .map(|descriptor| descriptor.display_name.clone())
        };
        // The blocks the root shows in an editor, which it lists first.
        let open: Vec<Uuid> = self
            .opened
            .values()
            .filter_map(|opened| opened.block)
            .collect();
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

    fn step(
        &mut self,
        showing: Option<Uuid>,
        shell: Option<be_host_stack::instance::Shell>,
    ) -> Vec<RelayedFrames> {
        self.act_on_raised(showing);
        self.step_creations();
        // What a dialog told its placer since, which every view's statuses say.
        if std::mem::take(&mut self.told) {
            let views = self.placed.shown.keys().copied().collect();
            self.word_children(views, shell);
        }
        let changed = self.revision_errors_changed();
        if !changed.is_empty() {
            self.word_children(changed, shell);
        }
        self.transfer(showing, |transfers, host| transfers.step(host));
        self.served_watching.gather(self.served.iter_mut());
        self.ask_platform();
        self.render_copy();
        self.step_hosts();
        self.step_artifacts();
        self.reveal_opened();
        // What quick open waits on the search index for, asked again each step until answered.
        let searching: Vec<be_host_stack::SearchAsk> = std::mem::take(&mut self.searching)
            .iter()
            .filter_map(|text| crate::quick_open::search_ask(text))
            .collect();
        be_host_stack::want_searches(be_host_stack::Owner::Root, searching);
        // The stack lists what was asked after, every block an editor it opened shows, and those
        // kept hosting, whose access says whether they may be.
        let mut wanted: Vec<Uuid> = std::mem::take(&mut self.asked)
            .into_iter()
            .chain(self.opened.values().filter_map(|opened| opened.block))
            .chain(self.hosts.kept().into_iter().map(|kept| kept.block))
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
                    broke: None,
                });
            }
        }
        relayed.retain(|app| !app.frames.is_empty() || app.broke.is_some());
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
/// placement names if that edits it, else the `shell` for the session's block, which views
/// itself, else its type's default. Why not, when the block is not listed, the person may
/// neither view nor join it, or no app edits its type.
fn editor_of(
    shown: &ShownBlock,
    shell: Option<be_host_stack::instance::Shell>,
) -> Result<(Arc<AppManifest>, Uuid, EditorBlock), String> {
    let block = Uuid::from_bytes(shown.block);
    let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
    // A block this account may only join opens its editor as a Join member, with no content
    // (projects/be3/guides/blocks/hosted.md).
    if !be_host_stack::access(block).can_join() {
        return Err("the person may neither view nor join the block".to_owned());
    }
    let shell = shell
        .filter(|shell| shell.session == block)
        .map(|shell| shell.editor);
    let opened = EditorBlock {
        id: block,
        block_type: node.content_type,
        view_block: shown
            .view_block
            .map(Uuid::from_bytes)
            .or(shell.map(|_| block)),
    };
    let (app, editor) = crate::apps::editor_app(
        &be_host_stack::apps::manifests(),
        opened,
        shown.editor.map(Uuid::from_bytes).or(shell),
    )
    .ok_or("no app edits the block's type")?;
    Ok((app, editor, opened))
}

/// The stack's instance's editors and block stack, as acting on what an editor raised reaches
/// them.
struct Acting<'a> {
    editors: &'a mut StackEditors,
    /// The session's block, whose editor is the shell.
    showing: Option<Uuid>,
}

impl RaisedTargets for Acting<'_> {
    fn show_block(&mut self, from: Option<(u64, u64)>, request: be_sdk_api::blocks::OpenRequest) {
        self.editors.show_block(from, request, self.showing);
    }

    fn show_dialog(
        &mut self,
        from: Option<u64>,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> bool {
        crate::instance_host::first_that(&mut self.editors.served, from, |forwarded| {
            forwarded.show_dialog(block, dialog.clone())
        })
    }

    fn show_history(&mut self, from: Option<u64>, block: Uuid, commit: Option<[u8; 32]>) -> bool {
        crate::instance_host::first_that(&mut self.editors.served, from, |forwarded| {
            forwarded.show_history(block, commit)
        })
    }

    fn may_edit(&self, block: Uuid) -> bool {
        crate::artifacts::editor_access(block).can_edit()
    }

    fn undo(&mut self, block: Uuid) {
        be_host_stack::undo(block);
    }

    fn redo(&mut self, block: Uuid) {
        be_host_stack::redo(block);
    }

    fn leave(&mut self, block: Uuid) {
        self.editors.leaving.push(block);
    }

    fn keep_hosting(&mut self, block: Uuid, keep: bool) {
        self.editors.hosts.keep(block, keep);
    }

    fn watch_artifacts(&mut self, from: (u64, u64), blocks: Vec<Uuid>) {
        if let Some(forwarded) = self.editors.served.get(&from.0) {
            let watcher = (forwarded.app_id().to_owned(), EditorInstanceId(from.1));
            self.editors.watches.push((watcher, blocks));
        }
    }

    fn artifact_outcome(&mut self, from: (u64, u64), outcome: Result<(), String>) {
        if let Some(session) = self
            .editors
            .artifacts
            .sessions_mut()
            .find(|session| session.key() == from.1)
        {
            session.heard(outcome);
        }
    }

    fn rendered(
        &mut self,
        from: (u64, u64),
        request: u64,
        body: Option<be_sdk_api::clipboard::ClipBody>,
    ) {
        self.editors
            .services
            .rendered(EditorInstanceId(from.1), request, body);
    }

    fn artifact(&mut self, block: Uuid, action: be_sdk_api::ArtifactAction) {
        match action {
            be_sdk_api::ArtifactAction::Regenerate => {
                self.editors
                    .artifacts
                    .regenerate::<crate::instance_host::ArtifactCx<'static>>(block)
            }
            be_sdk_api::ArtifactAction::Unlink => self.editors.artifacts.unlink(block),
        }
    }

    fn block_of(&self, editor: (u64, u64)) -> Option<Uuid> {
        self.editors
            .opened
            .get(&editor)
            .and_then(|opened| opened.block)
    }

    fn transfer(&mut self, block: Uuid, command: be_sdk_api::BlockCommand) {
        self.editors.hold_transfers();
        let mut transfers = std::mem::take(&mut self.editors.transfers);
        transfers.queue(self, block, command);
        self.editors.transfers = transfers;
    }

    fn is_shell(&self, editor: (u64, u64)) -> bool {
        self.editors.shell(self.showing) == Some(editor)
    }

    fn close_session(&mut self) {
        self.editors.session_closes += 1;
    }

    fn close_placed(&mut self, from: (u64, u64), block: Uuid) -> bool {
        let editors = &mut *self.editors;
        let shell = editors.shell(self.showing);
        let closed = crate::placing::closed_by(
            from,
            shell,
            &Some(block),
            // One already closing is passed over, so a second close of a block shown twice
            // closes its other editor.
            editors
                .opened
                .iter()
                .filter(|(key, _)| !editors.closing.contains(key) && !editors.placed.previews(key))
                .map(|(key, shown)| (*key, shown.block)),
            |key| editors.placed.placers.get(key).copied(),
        );
        let Some(closed) = closed else {
            return false;
        };
        editors.closing.push(closed);
        true
    }

    fn ask_to_close(&mut self, editor: (u64, u64)) -> bool {
        let editors = &mut *self.editors;
        let shell = editors.shell(self.showing);
        let Some(block) = editors.opened.get(&editor).and_then(|opened| opened.block) else {
            return false;
        };
        if shell == Some(editor) {
            return false;
        }
        let handler = crate::placing::handler(
            editors.placed.placers.get(&editor).copied(),
            shell,
            |key| editors.accepts_request(key, be_sdk_manifest::ShellRequest::Dialog),
            |key| editors.placed.placers.get(key).copied(),
        );
        let Some((instance, handler)) = handler.filter(|handler| *handler != editor) else {
            return false;
        };
        editors.served.get_mut(&instance).is_some_and(|forwarded| {
            forwarded.show_dialog_in(
                EditorInstanceId(handler),
                block,
                be_sdk_api::ShellDialog::Close,
            )
        })
    }
}

/// The stack's instance runs its transfers on the types the stack lists its blocks by, and
/// shows an Unlink's copy from an editor of its container, as be-host does.
impl crate::transfers::TransferHost for Acting<'_> {
    fn block_type_of(&self, block: Uuid) -> Option<Uuid> {
        self.editors
            .transfer_types
            .get(&block)
            .copied()
            .or_else(|| be_host_stack::node(block).map(|node| node.content_type))
    }

    fn remember_type(&mut self, block: Uuid, block_type: Uuid) {
        self.editors.transfer_types.insert(block, block_type);
    }

    fn show_copy(&mut self, container: Uuid, copy: Uuid, block_type: Uuid) {
        let from = self
            .editors
            .opened
            .iter()
            .filter(|(_, opened)| opened.block == Some(container))
            .map(|(key, _)| *key)
            .min();
        self.editors.show_block(
            from,
            be_sdk_api::blocks::OpenRequest {
                block_id: copy.into_bytes(),
                block_type: block_type.into_bytes(),
                via: Some(container.into_bytes()),
                editor: None,
                at: None,
            },
            self.showing,
        );
    }
}

#[cfg(test)]
mod tests;
