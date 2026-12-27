//! The one command palette the root draws over every app, as be-host draws its own
//! (`open-block.host-palette`): Ctrl+Shift+P, or an editor asking for it
//! (`shell-message.open-palette`), lists the live actions of the editor whose view has the
//! keyboard and of each editor placing it, outward, each under its app's name, innermost first;
//! choosing one gives that view the keyboard back and runs it (`app.run-action`). An editor
//! asking for quick open (`PaletteMode::Blocks`, the workspace's Ctrl+P) gets it as a palette of
//! blocks, which the stack's instance finds for what is typed (`stack.find-blocks`) and opens the one chosen
//! as that editor asked to (`stack.open-block`).

use be_lib_ui_types::KeyChord;
use be_sdk_api::{EditorInstanceId, PaletteMode, ScreenId, ViewRef};
use be_sdk_root::Embedded;

use super::*;
use crate::PALETTE_SURFACE;

/// The chord that opens the palette, and closes it while it is open, as be-host's does.
pub(super) fn palette_chord() -> KeyChord {
    KeyChord::new(
        Key::P,
        Modifiers {
            shift: true,
            ..Modifiers::CTRL
        },
    )
}

/// One row: what it shows, and what choosing it does.
#[derive(Clone)]
struct Row {
    item: CommandPaletteItem,
    run: Run,
    /// The block of the editor whose action it runs, which names it once the host does.
    block: Option<[u8; 16]>,
}

/// What choosing a row does.
#[derive(Clone)]
enum Run {
    /// Runs the action `id` of the view of the app `app` that offers it.
    Action { app: u64, view: ViewRef, id: String },
    /// Opens the block (quick open, the settings).
    Open(OpenableBlock),
    /// Runs the action of this id of the root's dock.
    Dock(String),
    /// Asks the block stack to do one of its own (`stack.ask-core`), the command this makes.
    Core(fn() -> CoreCommand),
    /// Locks the session (`host.lock-session`), as Super+L does.
    Lock,
    /// Moves the person's theme on (`be_sdk_root::settings::cycle_theme`).
    Theme,
}

/// Quick open while the palette shows it: what is typed, the rows it shows, the editor it was
/// asked from, and the host's answers.
struct Blocks {
    /// What is typed, as it changed since the root last asked the host for it, which the
    /// palette document's search field sets.
    typed: Rc<RefCell<Option<String>>>,
    /// The editor that asked for it, which the block chosen opens as.
    from: Option<OpenedIn>,
    /// The host's answer to the find under way, once it answered, until shown.
    found: Rc<RefCell<Option<Vec<OpenableBlock>>>>,
    /// The find under way (`stack.find-blocks`), which stops, and with it the stack's instance's search, as
    /// what is typed changes or the palette closes.
    finding: Option<Rc<Stop>>,
}

impl Drop for Blocks {
    fn drop(&mut self) {
        if let Some(finding) = self.finding.take() {
            finding.stop();
        }
    }
}

/// Stops a find under way: its call to the host, dropped, is cancelled.
#[derive(Default)]
struct Stop {
    stopped: Cell<bool>,
    waker: RefCell<Option<std::task::Waker>>,
}

impl Stop {
    fn stop(&self) {
        self.stopped.set(true);
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

/// The action of the palette's row picked, `id` of the view `view` of `app`.
pub(super) struct Picked {
    pub(super) app: Embedded,
    pub(super) view: ViewRef,
    pub(super) id: String,
}

/// What the palette's document shows.
#[derive(Clone, Copy)]
struct Shown {
    items: Signal<Vec<CommandPaletteItem>>,
    /// Whether the host is still to find what is typed (quick open).
    pending: Signal<bool>,
}

/// The palette while it is open.
pub(super) struct Palette {
    surface: BeuiSurface,
    rows: Rc<Vec<Row>>,
    /// What it shows, the palette document's own, once it ran.
    shown: Rc<Cell<Option<Shown>>>,
    /// The names of the blocks of the editors it lists, once the stack's instance named them
    /// (`stack.block-names`), until its rows are named after them.
    names: Rc<RefCell<Option<Vec<([u8; 16], String)>>>>,
    /// Quick open, while it shows blocks.
    blocks: Option<Blocks>,
    /// The row picked, by its key, which its document sets.
    chosen: Rc<RefCell<Option<String>>>,
    /// Whether it closed with nothing picked (Escape, a press outside), which its document sets.
    closed: Rc<Cell<bool>>,
}

impl Root {
    /// Opens the palette over every app, or closes it while it is open, as Ctrl+Shift+P does:
    /// listing outward from the editor whose view has the keyboard.
    pub(super) fn toggle_palette(&self) {
        if self.palette.borrow_mut().take().is_some() {
            return;
        }
        if self.palette_barred() {
            return;
        }
        let from = self.embedding.borrow().focused_editor(None);
        self.open_palette(
            from.map(|(app, editor, screen)| (app, editor, Some(screen))),
            PaletteMode::Actions,
        );
    }

    /// Opens the palette an editor asked for (`shell-message.open-palette`): its actions, then
    /// those of each editor placing it, or quick open, its blocks.
    pub(super) fn ask_palette(&self) {
        let asked = self.embedding.borrow().take_palette_ask();
        let Some((app, editor, mode)) = asked else {
            return;
        };
        if self.palette.borrow().is_some() || self.palette_barred() {
            return;
        }
        self.open_palette(Some((app, editor, None)), mode);
    }

    /// Opens the palette listing outward from `from`, the editor and the screen of it that has
    /// the keyboard, if one has: its actions, or for quick open the blocks the host finds, the
    /// block chosen opening as that editor asked to.
    fn open_palette(
        &self,
        from: Option<(Embedded, EditorInstanceId, Option<ScreenId>)>,
        mode: PaletteMode,
    ) {
        let Some(beui) = self.beui.borrow().clone() else {
            return;
        };
        let blocks = (mode == PaletteMode::Blocks).then(|| Blocks {
            // Every block, by name, for nothing typed yet.
            typed: Rc::new(RefCell::new(Some(String::new()))),
            from: from.as_ref().map(|(app, editor, _)| OpenedIn {
                instance: app.instance(),
                editor: editor.0,
            }),
            found: Rc::default(),
            finding: None,
        });
        let rows = Rc::new(match mode {
            PaletteMode::Actions => self.palette_rows(from),
            PaletteMode::Blocks => Vec::new(),
        });
        let items: Vec<CommandPaletteItem> = rows.iter().map(|row| row.item.clone()).collect();
        let shown_in: Rc<Cell<Option<Shown>>> = Rc::default();
        let shown_out = Rc::clone(&shown_in);
        let typed_out = blocks.as_ref().map(|blocks| Rc::clone(&blocks.typed));
        // The rows are named after the blocks of the editors they run on once the host names
        // them, as be-host's palette names them.
        let names: Rc<RefCell<Option<Vec<([u8; 16], String)>>>> = Rc::default();
        let mut named: Vec<[u8; 16]> = rows.iter().filter_map(|row| row.block).collect();
        named.sort_unstable();
        named.dedup();
        if !named.is_empty() {
            let asked = be_sdk_root::stack::reached(|stack| stack.block_names(named.clone()));
            let names = Rc::clone(&names);
            let redraw = self.redraw.clone();
            be_wasm_ops::guest::spawn(async move {
                // A stack that stopped answering names none.
                if let Ok(answer) = asked.await {
                    *names.borrow_mut() = Some(
                        named
                            .into_iter()
                            .zip(answer)
                            .filter_map(|(block, name)| Some((block, name?)))
                            .collect(),
                    );
                    redraw.ask();
                }
            });
        }
        let (placeholder, label) = match mode {
            PaletteMode::Actions => ("Run a command", "Command palette"),
            PaletteMode::Blocks => ("Go to a file", "Quick open"),
        };
        let chosen: Rc<RefCell<Option<String>>> = Rc::default();
        let closed: Rc<Cell<bool>> = Rc::default();
        let (picks, closes) = (Rc::clone(&chosen), Rc::clone(&closed));
        let wakes = self.redraw.clone();
        let window = self.window.get();
        let surface = BeuiSurface::new(
            &beui,
            PALETTE_SURFACE,
            window.whole(),
            window.pixels_per_point,
            self.redraw.heeds(),
            move || {
                let open = create_signal(true);
                let query = create_signal(String::new());
                let shown = Shown {
                    items: create_signal(items.clone()),
                    pending: create_signal(false),
                };
                shown_out.set(Some(shown));
                if let Some(typed_out) = typed_out.clone() {
                    // Quick open asks the host again as what is typed changes.
                    let wakes_typed = wakes.clone();
                    create_effect_on(
                        move || query.get(),
                        move |typed, _| {
                            *typed_out.borrow_mut() = Some(typed.clone());
                            shown.pending.set(true);
                            wakes_typed.ask();
                        },
                    );
                }
                let items = create_memo(move || shown.items.get());
                let wakes_too = wakes.clone();
                create_effect(move || {
                    if !open.get() {
                        closes.set(true);
                        wakes_too.ask();
                    }
                });
                view! {
                    <Root clear_color=ColorRole::None>
                        <CommandPalette
                            open
                            items={CommandPaletteItems::list(items)}
                            query
                            pending={shown.pending}
                            placeholder={placeholder.to_owned()}
                            label={label.to_owned()}
                            id="root.palette"
                            on_select={move |key: String| {
                                *picks.borrow_mut() = Some(key);
                                wakes.ask();
                            }}
                        />
                    </Root>
                }
            },
        );
        let Ok(mut surface) = surface else {
            // The palette is a convenience: one that cannot be drawn stays closed.
            return;
        };
        window.fill(&mut surface);
        *self.palette.borrow_mut() = Some(Palette {
            surface,
            rows,
            shown: shown_in,
            names,
            blocks,
            chosen,
            closed,
        });
    }

    /// The rows outward from `from`: the live actions of its editor (those of the screen that
    /// has the keyboard first), then those of each editor placing it, each under its app's
    /// name, the disabled ones after the rest of each editor's, as be-host's palette lists them.
    fn palette_rows(
        &self,
        from: Option<(Embedded, EditorInstanceId, Option<ScreenId>)>,
    ) -> Vec<Row> {
        let mut rows = self.editor_rows(from);
        rows.extend(self.host_rows());
        rows
    }

    /// The host's own rows, after every editor's, as be-host's palette lists its own: what its
    /// dock does with the windows and tabs, switching account while a session shows, its theme,
    /// and locking the screen while the host can.
    fn host_rows(&self) -> Vec<Row> {
        // A session shows once nothing is waited for and one is chosen (`settle_session`).
        let shown = {
            let core = self.core.borrow();
            waits_for(&core).is_none() && core.stack.showing.is_some()
        };
        let row = |id: &str, title: &str, glyph, enabled: bool, run: Run| Row {
            item: CommandPaletteItem {
                key: format!("host/{id}"),
                title: title.to_owned(),
                detail: "be-host".to_owned(),
                glyph: Some(glyph),
                disabled: !enabled,
                ..CommandPaletteItem::default()
            },
            run,
            block: None,
        };
        let docked = match &mut *self.dock.borrow_mut() {
            Some(dock) => dock.surface().actions(),
            None => Vec::new(),
        };
        let docked = docked.into_iter().map(|action| Row {
            item: CommandPaletteItem {
                key: format!("host/{}", action.id),
                title: action.label,
                detail: "be-host".to_owned(),
                glyph: action.glyph.as_deref().and_then(beui::icons::named),
                shortcut: action
                    .shortcut
                    .map(|chord| chord.label())
                    .unwrap_or_default(),
                checked: action.checked,
                disabled: !action.enabled,
                ..CommandPaletteItem::default()
            },
            run: Run::Dock(action.id),
            block: None,
        });
        let mut rows: Vec<Row> = docked.collect();
        rows.extend([
            row(
                "host.switch-account",
                "Switch account",
                beui::icons::ICON_USERS,
                shown,
                Run::Core(|| CoreCommand::SwitchAccount),
            ),
            row(
                "host.theme",
                "Switch between system, light and dark theme",
                beui::icons::ICON_SUN_MOON,
                true,
                Run::Theme,
            ),
        ]);
        let settings = self.core.borrow().stack.settings.clone();
        rows.extend(settings.map(|settings| {
            row(
                "host.settings",
                "Settings",
                beui::icons::ICON_SETTINGS,
                true,
                Run::Open(settings),
            )
        }));
        if self.lockable.get() {
            rows.push(row(
                "host.lock",
                "Lock the screen",
                beui::icons::ICON_LOCK,
                true,
                Run::Lock,
            ));
        }
        rows.sort_by_key(|row| row.item.disabled);
        rows
    }

    /// The rows of the editors outward from `from` (`palette_rows`).
    fn editor_rows(
        &self,
        from: Option<(Embedded, EditorInstanceId, Option<ScreenId>)>,
    ) -> Vec<Row> {
        let Some((app, editor, screen)) = from else {
            return Vec::new();
        };
        let from = screen.and_then(|screen| app.view_of(screen));
        let around = match &*self.session.borrow() {
            Some(session) => session.editors_around(app.instance(), editor),
            None => vec![be_sdk_root::Around {
                app: app.instance(),
                editor,
                name: String::new(),
                block: None,
                placing: None,
            }],
        };
        let embedding = self.embedding.borrow();
        let mut rows = Vec::new();
        for be_sdk_root::Around {
            app: handle,
            editor: shown,
            name,
            block,
            placing,
        } in around
        {
            let Some(app) = embedding.app_of(handle) else {
                continue;
            };
            // The view that has the keyboard first, and for each placer the one placing the
            // editor listed before.
            let first = placing.or(from);
            let mut actions = app.actions_of(shown, first);
            actions.sort_by_key(|(_, action)| !action.enabled);
            for (view, action) in actions {
                rows.push(Row {
                    block,
                    run: Run::Action {
                        app: handle,
                        view,
                        id: action.id.clone(),
                    },
                    item: CommandPaletteItem {
                        key: format!("{handle}/{}/{}", view.view.0, action.id),
                        title: action.label,
                        detail: name.clone(),
                        glyph: beui::icons::named(&action.glyph),
                        shortcut: action
                            .shortcut
                            .map(|chord| chord.label())
                            .unwrap_or_default(),
                        checked: action.checked,
                        disabled: !action.enabled,
                        ..CommandPaletteItem::default()
                    },
                });
            }
        }
        rows
    }

    /// Finds the blocks the palette's search asks for, and names its rows.
    pub(super) fn settle_palette(&self) {
        self.find_blocks();
        self.name_rows();
    }

    /// Closes the palette once its document said it closed or a row was picked: the keyboard
    /// goes back to the layer that had it, or for a row picked to the layer showing the screen it
    /// runs on, as be-host focuses the chosen row's view. The row runs there once the frame is
    /// drawn without the palette, when that layer has heard it has the keyboard (`picked`).
    fn close_palette_when_done(&self) {
        let picked = {
            let palette = self.palette.borrow();
            let Some(palette) = palette.as_ref() else {
                return;
            };
            let picked = palette.chosen.borrow_mut().take();
            match (picked, palette.closed.get()) {
                (Some(key), _) => {
                    let mut rows = palette.rows.iter();
                    let row = rows.find(|row| row.item.key == key);
                    Some(row.map(|row| row.run.clone()))
                }
                (None, true) => Some(None),
                (None, false) => None,
            }
        };
        let Some(run) = picked else {
            return;
        };
        let closed = self.palette.borrow_mut().take();
        let from = closed
            .as_ref()
            .and_then(|palette| palette.blocks.as_ref())
            .and_then(|blocks| blocks.from);
        let action = match &run {
            Some(Run::Action { app, view, id }) => self
                .embedding
                .borrow()
                .app_of(*app)
                .map(|app| (app, *view, id.clone())),
            _ => None,
        };
        if let Some((app, view, id)) = action {
            if let Some(screen) = app.screen_of(view.instance, view.view) {
                let told = self
                    .embedding
                    .borrow_mut()
                    .focus(None, Some(app.layer_id(screen)));
                self.heard(&told);
            }
            *self.picked.borrow_mut() = Some(Picked { app, view, id });
        }
        match &run {
            Some(Run::Dock(id)) => {
                if let Some(dock) = &mut *self.dock.borrow_mut() {
                    dock.surface().run_action(id.clone());
                }
            }
            Some(Run::Core(command)) => ask_core(command()),
            Some(Run::Lock) => lock_session(),
            Some(Run::Theme) => self.cycle_theme(),
            _ => {}
        }
        // The block chosen opens as the editor that asked for quick open asked to.
        if let Some(Run::Open(block)) = run {
            open_block(from, block);
        }
    }

    /// Names each editor's rows after its block, once the host named the blocks.
    fn name_rows(&self) {
        let mut palette = self.palette.borrow_mut();
        let Some(palette) = palette.as_mut() else {
            return;
        };
        // Until the palette's document ran, the names wait for it.
        let Some(shown) = palette.shown.get() else {
            return;
        };
        let Some(names) = palette.names.borrow_mut().take() else {
            return;
        };
        let rows: Vec<Row> = palette
            .rows
            .iter()
            .cloned()
            .map(|mut row| {
                if let Some((_, name)) = row
                    .block
                    .and_then(|block| names.iter().find(|(named, _)| *named == block))
                {
                    row.item.detail = name.clone();
                }
                row
            })
            .collect();
        let items: Vec<CommandPaletteItem> = rows.iter().map(|row| row.item.clone()).collect();
        palette.rows = Rc::new(rows);
        palette.surface.enter(|| shown.items.set(items));
    }

    /// Keeps quick open's rows to what the stack's instance finds for what is typed: asks it again as that
    /// changes (`stack.find-blocks`), stopping the find under way, and shows the answer to the
    /// last, in the host's order.
    fn find_blocks(&self) {
        let mut palette = self.palette.borrow_mut();
        let Some(palette) = palette.as_mut() else {
            return;
        };
        let Some(blocks) = palette.blocks.as_mut() else {
            return;
        };
        let Some(shown) = palette.shown.get() else {
            return;
        };
        let typed = blocks.typed.borrow_mut().take();
        if let Some(typed) = typed {
            if let Some(finding) = blocks.finding.take() {
                finding.stop();
            }
            // An answer the last find gave that is not shown yet is for what was typed before.
            blocks.found.borrow_mut().take();
            let stop = Rc::new(Stop::default());
            blocks.finding = Some(Rc::clone(&stop));
            let finding = be_sdk_root::stack::reached(|stack| stack.find_blocks(typed));
            let found = Rc::clone(&blocks.found);
            let redraw = self.redraw.clone();
            be_wasm_ops::guest::spawn(async move {
                let mut finding = std::pin::pin!(finding);
                let answer = std::future::poll_fn(|context| {
                    if stop.stopped.get() {
                        return std::task::Poll::Ready(None);
                    }
                    *stop.waker.borrow_mut() = Some(context.waker().clone());
                    finding.as_mut().poll(context).map(Some)
                })
                .await;
                // Stopped, the find is dropped, which cancels it; a host that stopped answering
                // stops the root too.
                if let Some(Ok(answer)) = answer {
                    *found.borrow_mut() = Some(answer);
                    redraw.ask();
                }
            });
        }
        let Some(found) = blocks.found.borrow_mut().take() else {
            return;
        };
        let count = found.len();
        let rows: Vec<Row> = found
            .into_iter()
            .enumerate()
            .map(|(at, block)| Row {
                item: CommandPaletteItem {
                    key: block
                        .block
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                    title: block.name.clone(),
                    detail: block.detail.clone(),
                    glyph: Some(beui::icons::ICON_FILE),
                    // In the host's order, which a search answers in.
                    ranked: Some(u32::try_from(count - at).unwrap_or(u32::MAX)),
                    ..CommandPaletteItem::default()
                },
                run: Run::Open(block),
                block: None,
            })
            .collect();
        let items: Vec<CommandPaletteItem> = rows.iter().map(|row| row.item.clone()).collect();
        palette.rows = Rc::new(rows);
        palette.surface.enter(|| {
            shown.items.set(items);
            shown.pending.set(false);
        });
    }

    /// Whether the palette stays shut, as be-host's does: while the session is locked, and while
    /// the root's dialog or onboarding is up, each of which keeps the keyboard until it closes.
    fn palette_barred(&self) -> bool {
        self.lock.borrow().is_some()
            || self
                .lock_state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.locked)
            || self.dialog.borrow().is_some()
            || self.onboarding.borrow().is_some()
    }

    /// Shuts the palette, if it is open, as the lock screen, a dialog or onboarding comes up
    /// over it.
    pub(super) fn shut_palette(&self) {
        *self.palette.borrow_mut() = None;
    }

    /// Draws the palette's frame, which is gone from the root's at once if it closed.
    pub(super) fn palette_frame(&self) {
        if let Some(palette) = &mut *self.palette.borrow_mut() {
            palette.surface.frame();
        }
        self.close_palette_when_done();
    }

    /// The layer showing the palette while it is open: over everything but the lock screen,
    /// filling the window, its scrim taking every press and the keyboard.
    pub(super) fn palette_layer(&self) -> Option<be_lib_layers::Layer> {
        let palette = self.palette.borrow();
        let mut layer = palette
            .as_ref()?
            .surface
            .layer(PALETTE_LAYER, pos2(0.0, 0.0));
        layer.input = LayerInput {
            hit: Area::Whole,
            captures: true,
            focuses: true,
            ..LayerInput::default()
        };
        Some(layer)
    }

    /// Lays the palette out over the whole window as it is now.
    pub(super) fn palette_resize(&self, window: Window) {
        if let Some(palette) = &mut *self.palette.borrow_mut() {
            window.fill(&mut palette.surface);
        }
    }

    /// Hands the palette what the root's router delivered to it.
    pub(super) fn palette_heard(&self, own: &[Delivery]) {
        if let Some(palette) = &mut *self.palette.borrow_mut() {
            palette.surface.input(own);
        }
    }

    /// When the palette wants its next frame.
    pub(super) fn palette_next(&self) -> Option<Duration> {
        self.palette.borrow().as_ref()?.surface.next()
    }

    /// Runs `each` on the palette's surface, while it is open.
    pub(super) fn palette_surface(&self, each: &mut dyn FnMut(&mut BeuiSurface)) {
        if let Some(palette) = &mut *self.palette.borrow_mut() {
            each(&mut palette.surface);
        }
    }

    /// What the palette painted last, while it is open.
    pub(super) fn palette_painted(&self) -> Option<(u64, Painting)> {
        let palette = self.palette.borrow();
        let surface = &palette.as_ref()?.surface;
        surface.paintings().into_iter().next()
    }

    /// The input method area of the palette's search field, while it has the keyboard.
    pub(super) fn palette_ime(
        &self,
        focused: &be_lib_layers::Layer,
    ) -> Option<be_lib_ui_types::ImeArea> {
        self.palette.borrow().as_ref()?.surface.ime(focused)
    }
}
