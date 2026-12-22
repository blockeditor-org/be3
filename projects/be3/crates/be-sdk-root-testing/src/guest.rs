//! The root itself, built for the apps' platform alone.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::{Pin, pin},
    rc::Rc,
    task::Poll,
    time::Duration,
};

use be_lib_geometry::pos2;
use be_lib_layers::{Area, LayerId, LayerInput, LayerList, Surface, WindowLayers};
use be_lib_ui_types::input::{Input, Key, KeyChord, Modifiers, TouchPhase};
use be_sdk_api::{
    EditorInstanceId, Fonts, OpenBlock, Opening, OpeningKind, ParentView, Pos2 as ViewPos2,
    ScreenRequest, SurfaceFormat, SurfaceSpec, Vec2 as ViewVec2, ViewId, ViewPlacement,
    ViewportMetrics,
};
use be_sdk_beui_root::{BeuiRoot, BeuiSurface};
use be_sdk_root::{Delivery, Embedded, Embedding, OwnSurface, Spawn};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_host_types::Notice;
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_password::Password;
use be_wasm_root_api::{
    FrameDone, FrameRequest, HostStatistics, LockState, frames, host::guest as host, input,
    paintings, stack_state,
};
use be_wasm_stack_api::{CoreCommand, NewAccount, OrganizationsListed, StartConfig};
use beui::native::painting::{Frame as PaintFrame, Painting, ScreenPaintings};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align2, Direction, KeyPhase, NodeId, Pos2, Rect, vec2};

use crate::{
    APP, APP_ENTRY, CATALOG_TOLD, CLOSES, CORE_SHOWS, DESCRIBES_AN_INVALID_TREE, DIALOG_LAYER,
    DIALOG_ORIGIN, DIALOG_SIZE, DIALOG_SURFACE, DIALOG_TITLE, LATE_LAYER, LATER, LATER_TEXT,
    LOCK_LAYER, LOCK_SURFACE, LOCKS_SESSION, LOSES_STACK, NOTICE_GONE, NOTICE_SHOWN,
    OFFSCREEN_COLOR, OFFSCREEN_LAYER, OFFSCREEN_ORIGIN, OFFSCREEN_SHOWN, OFFSCREEN_SIZE,
    OFFSCREEN_WINDOW, OPENS_DIALOG, OPENS_MAIN_WINDOW, OPENS_STATISTICS, OPENS_WINDOW, ORIGIN,
    PICKED, PICKS_FILE, RASTER, RESIZED, RESIZES, RESPAWNS_STACK, ROOT_COLOR, ROOT_LAYER,
    ROOT_SURFACE, SAVED, SAVED_FILE, SAVED_TEXT, SAVES_FILE, SCREEN, SCREEN_SIZE, SCRIM_COLOR,
    SCRIM_LAYER, SCRIM_SURFACE, SECOND_COLOR, SECOND_CURSOR, SECOND_LAYER, SECOND_PRESSED,
    SECOND_SIZE, SECOND_WINDOW, SESSION_NAMED, SESSION_SHOWN, SETTINGS_REFUSED, SIZE,
    STACK_ACCOUNT, STACK_LET_GO, STARTS_STACK, STATISTICS_AREA, STATISTICS_LAYER,
    STATISTICS_ORIGIN, STATISTICS_SURFACE, STATISTICS_TITLE, STRAY_PASSWORD, TEXT, TEXT_LAYER,
    TEXT_STRIP, TEXT_SURFACE, TOAST_AREA, TOAST_LAYER, TOAST_SURFACE, UNLOCKS_TWICE,
    UNPRESENTED_SURFACE, WINDOW_CLOSED,
};

/// The triangle's editor, by its manifest's id.
const EDITOR: [u8; 16] = [
    0x52, 0x54, 0xd0, 0xa5, 0xae, 0x87, 0x4a, 0xfe, 0x84, 0x58, 0x50, 0xfd, 0xe9, 0xcc, 0x0d, 0x2b,
];

/// The triangle's block type, by its manifest's id.
const BLOCK_TYPE: [u8; 16] = [
    0x77, 0x67, 0x70, 0x75, 0x2d, 0x74, 0x72, 0x69, 0x61, 0x6e, 0x67, 0x6c, 0x65, 0x30, 0x30, 0x31,
];

#[derive(Clone)]
struct Root {
    embedding: Rc<RefCell<Embedding>>,
    app: Rc<RefCell<Option<Embedded>>>,
    /// The fonts its host gave, which it tells the app it spawns, had on its first frame.
    fonts: Rc<RefCell<Option<Rc<Fonts>>>>,
    /// What its surfaces drawn with beui share, made on its first frame.
    beui: Rc<RefCell<Option<BeuiRoot>>>,
    /// Its own surface, filled with `ROOT_COLOR` on its first frame.
    own: Rc<RefCell<Option<OwnSurface>>>,
    /// The strip of text over it, which beui draws, made on its first frame.
    text: Rc<RefCell<Option<BeuiSurface>>>,
    /// Its host's notices as toasts, which beui draws, made on its first frame.
    toasts: Rc<RefCell<Option<BeuiSurface>>>,
    /// The toasts that document shows, which the host's notices set.
    shown: Rc<Cell<Option<Signal<Vec<Notice>>>>>,
    /// The surface a `RESIZES` frame configures and never presents.
    unpresented: Rc<RefCell<Option<OwnSurface>>>,
    /// The scrim under its dialog, filled with `SCRIM_COLOR` on its first frame.
    scrim: Rc<RefCell<Option<OwnSurface>>>,
    /// Its dialog, while it is open.
    dialog: Rc<RefCell<Option<Dialog>>>,
    /// What its input asked of the dialog, done with the next frame.
    asked: Rc<Cell<Option<Asked>>>,
    /// The name the strip shows in place of `TEXT` once the dialog renamed it, which its
    /// document sets.
    named: Rc<Cell<Option<Signal<Option<String>>>>>,
    /// Its panel of the host's statistics, while it is open.
    statistics: Rc<RefCell<Option<BeuiSurface>>>,
    /// The statistics that panel shows, which the host's answers set.
    shown_statistics: Rc<Cell<Option<Signal<HostStatistics>>>>,
    /// Counts the panel's openings, so a watch begun for an earlier one stops.
    statistics_opened: Rc<Cell<u64>>,
    /// Whether `DESCRIBES_AN_INVALID_TREE` asked its next frame to describe a tree that is not
    /// one.
    invalid_tree: Rc<Cell<bool>>,
    /// The session's screen lock as the host said last, until a frame shows it.
    lock_state: Rc<RefCell<Option<LockState>>>,
    /// Its lock screen, while the session is locked.
    lock: Rc<RefCell<Option<Locked>>>,
    /// The block stack's instance, once `STARTS_STACK` spawned it.
    stack: Rc<RefCell<Option<be_sdk_root::stack::Stack>>>,
    /// The instance the root reached before the one it reaches now, until it is dropped
    /// (`STACK_LET_GO`).
    let_go: Rc<RefCell<Option<be_sdk_root::stack::WeakStack>>>,
    /// Whether it says each catalog it tells its apps (`CATALOG_TOLD`): once it started the
    /// stack's instance, so a host that never has it start one is opened no such page.
    reports_catalog: Rc<std::cell::Cell<bool>>,
    /// Its second window, while `OPENS_WINDOW` has it open.
    windows: Rc<RefCell<be_sdk_root::OpenedWindows>>,
    /// Wakes the root, and so its host, for a frame its beui document wants.
    waker: Waker,
}

/// The root's dialog while it is open.
struct Dialog {
    surface: BeuiSurface,
    /// How the person closed it from inside, which its document sets: with a name, or none.
    closed: Rc<RefCell<Option<Option<String>>>>,
    /// The layer focused when it opened, which gets the focus back when it closes.
    had: Option<LayerId>,
    /// Whether it took the focus yet: once it has been drawn.
    focused: bool,
}

/// The root's lock screen while the session is locked.
struct Locked {
    surface: BeuiSurface,
    /// The lock as its document shows it.
    shown: Signal<LockState>,
    /// The layer focused when it locked, which gets the focus back once unlocked.
    had: Option<LayerId>,
    /// Whether it took the focus yet: once it has been drawn.
    focused: bool,
}

/// What the root's input asked of its dialog, or of its statistics panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Open,
    Close,
    ToggleStatistics,
}

impl Root {
    fn new(waker: Waker) -> Self {
        // Each catalog told its apps the root says through its host, which a test reads.
        let told = std::cell::Cell::new(0);
        let reports_catalog = Rc::new(std::cell::Cell::new(false));
        let reports = Rc::clone(&reports_catalog);
        be_sdk_root::when_apps_change(move || {
            if !reports.get() {
                return;
            }
            let Some((generation, _)) = be_sdk_root::told_catalog() else {
                return;
            };
            if told.replace(generation) == generation {
                return;
            }
            be_wasm_ops::guest::spawn(async move {
                let page = format!("{CATALOG_TOLD}{generation}");
                let _ = say(page).await;
            });
        });
        Self {
            embedding: Rc::new(RefCell::new(Embedding::new(ROOT_LAYER))),
            app: Rc::default(),
            fonts: Rc::default(),
            beui: Rc::default(),
            own: Rc::default(),
            text: Rc::default(),
            toasts: Rc::default(),
            shown: Rc::default(),
            unpresented: Rc::default(),
            scrim: Rc::default(),
            dialog: Rc::default(),
            asked: Rc::default(),
            named: Rc::default(),
            statistics: Rc::default(),
            shown_statistics: Rc::default(),
            statistics_opened: Rc::default(),
            invalid_tree: Rc::default(),
            lock_state: Rc::default(),
            lock: Rc::default(),
            stack: Rc::default(),
            let_go: Rc::default(),
            reports_catalog,
            windows: Rc::default(),
            waker,
        }
    }

    /// Opens its second window, or closes it while it is open: drawn from the next frame.
    fn toggle_window(&self) {
        let second = be_lib_ui_types::WindowId::from_raw(SECOND_WINDOW);
        let mut windows = self.windows.borrow_mut();
        match windows.is_open(second) {
            true => windows.close(second),
            false => windows.open(
                second,
                be_lib_ui_types::WindowPlacement::AtPointer,
                vec2(SECOND_SIZE.0, SECOND_SIZE.1),
            ),
        }
        self.waker.wake();
    }

    /// Opens its offscreen window, or closes it while it is open: drawn from the next frame.
    fn toggle_offscreen(&self) {
        let offscreen = be_lib_ui_types::WindowId::from_raw(OFFSCREEN_WINDOW);
        let mut windows = self.windows.borrow_mut();
        match windows.is_open(offscreen) {
            true => windows.close(offscreen),
            false => windows.open(
                offscreen,
                be_lib_ui_types::WindowPlacement::Offscreen,
                vec2(OFFSCREEN_SIZE.0, OFFSCREEN_SIZE.1),
            ),
        }
        self.waker.wake();
    }

    /// Spawns the block stack's instance with its grants, once, and starts it for a local
    /// account with no apps.
    fn start_stack(&self) {
        if self.stack.borrow().is_some() {
            return;
        }
        let stack = be_sdk_root::stack::Stack::spawn_staged();
        *self.stack.borrow_mut() = Some(stack.clone());
        self.reports_catalog.set(true);
        // The host's writes go to whichever instance the root reaches, for its life.
        be_sdk_root::stack::relay_lifecycle();
        be_sdk_root::stack::relay_push();
        be_sdk_root::stack::relay_push_sync();
        be_sdk_root::stack::relay_settings_writes(settings_refused);
        be_wasm_ops::guest::spawn(async move {
            stack
                .start(stack_config().await)
                .await
                .expect("the stack starts");
            // The root reaches the stack through the instance from now on: the account it adds
            // is kept in the instance's directory, not its host's.
            be_sdk_root::stack::reach_through(stack.clone());
            // The settings the host applies itself go between it and the instance.
            be_sdk_root::stack::relay_settings(&stack);
            let added = be_sdk_root::stack::reached(|stack| {
                stack.ask_core(CoreCommand::AddAccount(NewAccount::Local(
                    STACK_ACCOUNT.to_owned(),
                )))
            });
            added.await.expect("the stack takes the account");
            // What the instance shows reaches the root (`Stack::core`): once it lists the
            // account, the root says so through its host, which a test reads.
            let mut seen = 0;
            loop {
                let view = be_sdk_root::stack::reached(|stack| stack.core(seen))
                    .await
                    .expect("the stack shows its view");
                seen = view.generation;
                if view.accounts.iter().any(|row| row.name == STACK_ACCOUNT) {
                    break;
                }
            }
            let shown = say(format!("{CORE_SHOWS}{STACK_ACCOUNT}"));
            let _ = shown.await;
            // The account's organization, once listed, opens: the instance starts its block
            // stack itself, the account's secrets staying with it.
            let mut seen = 0;
            let organization = loop {
                let view = be_sdk_root::stack::reached(|stack| stack.core(seen))
                    .await
                    .expect("the stack shows its view");
                seen = view.generation;
                if let OrganizationsListed::Loaded(listed) = view.organizations.listed
                    && let Some(first) = listed.into_iter().next()
                {
                    break first.id;
                }
            };
            let opened = be_sdk_root::stack::reached(|stack| {
                stack.ask_core(CoreCommand::OpenOrganization(organization))
            });
            opened.await.expect("the stack takes the command");
            // The instance makes the account's files, a device profile and a session for this
            // device, and shows the session once its stack lists the session's block.
            let mut seen = 0;
            let showing = loop {
                let view = be_sdk_root::stack::reached(|stack| stack.core(seen))
                    .await
                    .expect("the stack shows its view");
                seen = view.generation;
                let sessions = &view.sessions;
                if let Some(showing) = view.showing
                    && sessions.loaded
                    && !sessions.sessions.is_empty()
                    && !sessions.profiles.is_empty()
                {
                    break showing;
                }
            };
            let _ = say(SESSION_SHOWN.to_owned()).await;
            // The instance names the session's block, as the graph holds it.
            let names = be_sdk_root::stack::reached(|stack| stack.block_names(vec![showing]))
                .await
                .expect("the stack names blocks");
            if let [Some(name)] = names.as_slice() {
                let _ = say(format!("{SESSION_NAMED}{name}")).await;
            }

            // A contact link on an account with no server is refused with a notice of the
            // instance's, which reaches the root (`Stack::notices`); once dismissed, it goes.
            let link = Password::from("a contact link".to_owned());
            let asked = be_sdk_root::stack::reached(|stack| {
                stack.ask_core(CoreCommand::OpenContactLink(link))
            });
            asked.await.expect("the stack takes the command");
            let mut seen = 0;
            let notice = loop {
                let notices = be_sdk_root::stack::reached(|stack| stack.notices(seen))
                    .await
                    .expect("the stack shows its notices");
                seen = notices.generation;
                if let Some(notice) = notices.shown.into_iter().next() {
                    break notice;
                }
            };
            let _ = say(NOTICE_SHOWN.to_owned()).await;
            let dismissed = be_sdk_root::stack::reached(|stack| stack.dismiss_notice(notice.id));
            dismissed.await.expect("the stack lets the notice go");
            loop {
                let notices = be_sdk_root::stack::reached(|stack| stack.notices(seen))
                    .await
                    .expect("the stack shows its notices");
                seen = notices.generation;
                if notices.shown.is_empty() {
                    break;
                }
            }
            let _ = say(NOTICE_GONE.to_owned()).await;
        });
    }

    /// Reaches the stack through an instance of `module` spawned in place of the one it
    /// reaches, which it lets go of, relaying the settings through the new one.
    fn respawn_stack(&self, module: &str) -> be_sdk_root::stack::Stack {
        let stack = be_sdk_root::stack::Stack::spawn(be_wasm_stack_api::STAGED_APP, module);
        let before = self.stack.borrow_mut().replace(stack.clone());
        *self.let_go.borrow_mut() = before.map(|before| before.downgrade());
        be_sdk_root::stack::reach_through(stack.clone());
        be_sdk_root::stack::relay_settings(&stack);
        stack
    }

    /// Hands beui the host's clocks for the frame, and makes its surfaces the first time: its
    /// own, filled with `ROOT_COLOR`, and the strip of text beui draws in the host's fonts.
    async fn own(&self, time: Duration, wall_clock: Duration) -> Result<(), String> {
        if let Some(beui) = &*self.beui.borrow() {
            beui.set_clock(time, wall_clock);
            return Ok(());
        }
        let own = OwnSurface::new(ROOT_SURFACE, SIZE);
        own.fill(ROOT_COLOR)?;
        let fonts = host::fonts()
            .await
            .map_err(|error| format!("the host gave no fonts: {error:?}"))?;
        // It filled its own surface on the device just now, so its host draws.
        let beui = BeuiRoot::new(&fonts, true, time, wall_clock)?;
        // A host that cannot answer it delivers no paste of its own, so its documents ask, and
        // the root asks for the apps' screens.
        let delivers = host::paste_shortcut().await.unwrap_or(false);
        beui.set_paste_shortcut(delivers);
        self.embedding.borrow_mut().set_paste_shortcut(delivers);
        beui.set_share_sheet(host::share_sheet().await.unwrap_or(false));
        let fonts: Fonts = be_wasm_ops::decode(&fonts).ok_or("the host's fonts cannot be read")?;
        *self.fonts.borrow_mut() = Some(Rc::new(fonts));
        let waker = self.waker.clone();
        let named = Rc::clone(&self.named);
        let text = BeuiSurface::new(
            &beui,
            OwnSurface::new(TEXT_SURFACE, TEXT_STRIP),
            1.0,
            move || waker.wake(),
            move || {
                let name = create_signal(None::<String>);
                named.set(Some(name));
                view! {
                    <Root clear_color=ColorRole::None>
                        <Strip name={name} />
                    </Root>
                }
            },
        )?;
        let waker = self.waker.clone();
        let shown = Rc::clone(&self.shown);
        let toasts = BeuiSurface::new(
            &beui,
            OwnSurface::new(TOAST_SURFACE, TOAST_AREA),
            1.0,
            move || waker.wake(),
            move || {
                let toasts = create_signal(Vec::<Notice>::new());
                shown.set(Some(toasts));
                view! {
                    <Root clear_color=ColorRole::None>
                        <Notices notices={toasts} />
                    </Root>
                }
            },
        )?;
        let scrim = OwnSurface::new(SCRIM_SURFACE, SIZE);
        scrim.fill(SCRIM_COLOR)?;
        // F2 opens the dialog, wherever the focus is.
        self.embedding.borrow_mut().intercept(chords(false));
        *self.own.borrow_mut() = Some(own);
        *self.scrim.borrow_mut() = Some(scrim);
        *self.beui.borrow_mut() = Some(beui);
        *self.text.borrow_mut() = Some(text);
        *self.toasts.borrow_mut() = Some(toasts);
        be_wasm_ops::guest::spawn(self.clone().hear_notices());
        be_wasm_ops::guest::spawn(self.clone().hear_lock());
        // Asked to close, it closes its host at once: it asks the person about nothing.
        be_wasm_ops::guest::spawn(async {
            let mut seen = 0;
            while let Ok(asked) = host::close_asked(seen).await {
                seen = asked;
                let _ = host::ask_host(be_wasm_root_api::HostCommand::Close).await;
            }
        });
        Ok(())
    }

    /// Shows its host's notices as toasts as each change of them comes, until the host stops
    /// answering.
    async fn hear_notices(self) {
        let mut seen = 0;
        while let Ok(notices) = host::notices(seen).await {
            seen = notices.generation;
            let toasts = notices.shown;
            if let (Some(surface), Some(shown)) = (&mut *self.toasts.borrow_mut(), self.shown.get())
            {
                surface.enter(|| shown.set(toasts));
            }
        }
    }

    /// Keeps the session's screen lock as each change of it comes, for the next frame to show,
    /// until the host stops answering.
    async fn hear_lock(self) {
        let mut seen = 0;
        while let Ok(lock) = host::lock(seen).await {
            seen = lock.generation;
            *self.lock_state.borrow_mut() = Some(lock);
            self.waker.wake();
        }
    }

    /// Shows the lock as the host said last: the lock screen while the session is locked, made
    /// when it locks and gone once it is unlocked, giving the focus back to the layer that had
    /// it.
    fn settle_lock(&self) -> Result<(), String> {
        let Some(state) = self.lock_state.borrow_mut().take() else {
            return Ok(());
        };
        if !state.locked {
            let unlocked = self.lock.borrow_mut().take();
            if let Some(locked) = unlocked {
                let told = self.embedding.borrow_mut().focus(None, locked.had);
                self.heard(&told);
            }
            return Ok(());
        }
        if let Some(locked) = &mut *self.lock.borrow_mut() {
            let shown = locked.shown;
            locked.surface.enter(|| shown.set(state));
            return Ok(());
        }
        let Some(beui) = self.beui.borrow().clone() else {
            return Ok(());
        };
        let shown = Rc::new(Cell::new(None));
        let made = Rc::clone(&shown);
        let waker = self.waker.clone();
        let surface = BeuiSurface::new(
            &beui,
            OwnSurface::new(LOCK_SURFACE, SIZE),
            1.0,
            move || waker.wake(),
            move || {
                let state = create_signal(state);
                made.set(Some(state));
                view! {
                    <Root>
                        <LockScreen state={state} />
                    </Root>
                }
            },
        )?;
        let shown = shown
            .get()
            .ok_or("the lock screen's document made its state")?;
        let had = self.embedding.borrow().focused(None).map(|layer| layer.id);
        *self.lock.borrow_mut() = Some(Locked {
            surface,
            shown,
            had,
            focused: false,
        });
        Ok(())
    }

    /// The triangle, spawned the first time.
    fn app(&self, now: Duration) -> Embedded {
        let mut app = self.app.borrow_mut();
        let app = app.get_or_insert_with(|| {
            let app = Embedded::spawn(
                Spawn {
                    app: APP.to_owned(),
                    module: APP_ENTRY.to_owned(),
                    opening: opening(),
                    screens: vec![screen()],
                    surface: SurfaceSpec {
                        format: SurfaceFormat::Rgba8Unorm,
                        render: true,
                    },
                    fonts: self.fonts.borrow().clone().unwrap_or_default(),
                },
                now,
            );
            self.embedding.borrow_mut().embed(app.clone());
            app
        });
        app.clone()
    }

    /// The instance the triangle runs in, once it was spawned, for which it asks its host's file
    /// dialogs as an editor's are asked for.
    fn app_instance(&self) -> Option<u64> {
        self.app.borrow().as_ref().map(Embedded::instance)
    }

    /// Asks its host to pick a file for the triangle (`PICKS_FILE`) and says what was picked
    /// (`PICKED`).
    fn pick_file(&self) {
        let instance = self.app_instance();
        be_wasm_ops::guest::spawn(async move {
            let said = match instance {
                None => "no app to pick for".to_owned(),
                Some(instance) => {
                    let filter = be_sdk_api::ops::encode(&be_lib_ui_types::FileFilter::default());
                    match host::pick_file(instance, filter).await {
                        Ok(Ok(Some(file))) => {
                            let _ = host::let_go_dropped(file.id).await;
                            format!("{}:{}", file.name, file.size)
                        }
                        Ok(Ok(None)) => "none".to_owned(),
                        Ok(Err(why)) => why,
                        Err(_) => "no answer".to_owned(),
                    }
                }
            };
            let _ = say(format!("{PICKED}{said}")).await;
        });
    }

    /// Asks its host where to save `SAVED_FILE` for the triangle (`SAVES_FILE`) and says how it
    /// went (`SAVED`).
    fn save_file(&self) {
        let instance = self.app_instance();
        be_wasm_ops::guest::spawn(async move {
            let said = match instance {
                None => "no app to save for".to_owned(),
                Some(instance) => {
                    let file = be_sdk_api::ops::encode(&be_lib_ui_types::SavedFile {
                        name: SAVED_FILE.to_owned(),
                        mime_type: "text/plain".to_owned(),
                        data: SAVED_TEXT.as_bytes().to_vec(),
                    });
                    let answer = host::save_file(instance, file).await.ok();
                    match answer
                        .as_deref()
                        .and_then(be_sdk_api::ops::decode::<be_lib_ui_types::FileSave>)
                    {
                        Some(be_lib_ui_types::FileSave::Saved) => "saved".to_owned(),
                        Some(be_lib_ui_types::FileSave::Cancelled) => "cancelled".to_owned(),
                        Some(be_lib_ui_types::FileSave::Failed(why)) => why,
                        None => "no answer".to_owned(),
                    }
                }
            };
            let _ = say(format!("{SAVED}{said}")).await;
        });
    }

    /// Hands its beui documents what landed on their surfaces: its strip of text, its toasts
    /// and its dialog. What landed on its own layer, the compositor, opens the dialog (F2,
    /// which it intercepts) or closes it (Escape, which it intercepts while the dialog is open,
    /// or a press the scrim captured), with the next frame.
    fn heard(&self, own: &[Delivery]) {
        // A press in its second window, which it says, by where it landed there.
        for delivery in own
            .iter()
            .filter(|delivery| delivery.target == SECOND_LAYER)
        {
            if let Input::PointerButton {
                pos, pressed: true, ..
            } = delivery.input
            {
                let said = format!("{SECOND_PRESSED}{},{}", pos.x.round(), pos.y.round());
                be_wasm_ops::guest::spawn(async move {
                    let _ = say(said).await;
                });
            }
        }
        let open = self.dialog.borrow().is_some();
        for delivery in own.iter().filter(|delivery| delivery.target == ROOT_LAYER) {
            let asked = match &delivery.input {
                Input::Key(stroke) if stroke.pressed && !stroke.repeat => match stroke.key {
                    Some(key) if key == OPENS_DIALOG && !open => Some(Asked::Open),
                    Some(key) if key == OPENS_STATISTICS => Some(Asked::ToggleStatistics),
                    Some(key) if key == UNLOCKS_TWICE => {
                        for _ in 0..2 {
                            let stray = Password::from(STRAY_PASSWORD.to_owned());
                            be_wasm_ops::guest::spawn(async move {
                                // A host that cannot hear it has stopped, which the root hears
                                // from its frames.
                                let _ = host::unlock(stray).await;
                            });
                        }
                        None
                    }
                    Some(key) if key == DESCRIBES_AN_INVALID_TREE => {
                        self.invalid_tree.set(true);
                        None
                    }
                    Some(key) if key == STARTS_STACK => {
                        self.start_stack();
                        None
                    }
                    Some(key) if key == LOSES_STACK => {
                        self.respawn_stack("not-staged");
                        None
                    }
                    Some(key) if key == RESPAWNS_STACK => {
                        // Replaced on purpose, the live instance stops first, ending its run
                        // cleanly, so the one spawned in its place opens the account it had open
                        // (`StackState::open`).
                        let before = self.stack.borrow().clone();
                        let root = self.clone();
                        be_wasm_ops::guest::spawn(async move {
                            if let Some(before) = before {
                                before.stop().await.expect("the live instance stops");
                            }
                            let stack = root.respawn_stack(be_wasm_stack_api::STAGED_ENTRY);
                            stack
                                .start(stack_config().await)
                                .await
                                .expect("the stack spawned again starts");
                        });
                        None
                    }
                    Some(key) if key == PICKS_FILE => {
                        self.pick_file();
                        None
                    }
                    Some(key) if key == OPENS_MAIN_WINDOW => {
                        self.windows.borrow_mut().open(
                            be_lib_ui_types::WindowId::MAIN,
                            be_lib_ui_types::WindowPlacement::AtPointer,
                            vec2(SECOND_SIZE.0, SECOND_SIZE.1),
                        );
                        self.waker.wake();
                        None
                    }
                    Some(key) if key == OPENS_WINDOW && delivery.modifiers.shift => {
                        self.toggle_offscreen();
                        None
                    }
                    Some(key) if key == OPENS_WINDOW => {
                        self.toggle_window();
                        None
                    }
                    Some(key) if key == SAVES_FILE => {
                        self.save_file();
                        None
                    }
                    Some(key) if key == LOCKS_SESSION => {
                        be_wasm_ops::guest::spawn(async {
                            // A host that cannot hear it has stopped, which the root hears from
                            // its frames.
                            let _ = host::lock_session().await;
                        });
                        None
                    }
                    Some(Key::Escape) if open => Some(Asked::Close),
                    _ => None,
                },
                Input::PointerButton { pressed: true, .. } if open => Some(Asked::Close),
                Input::Touch {
                    phase: TouchPhase::Start,
                    ..
                } if open => Some(Asked::Close),
                _ => None,
            };
            match asked {
                // Toggled at once: what it draws is the next frame's.
                Some(Asked::ToggleStatistics) => self.toggle_statistics(),
                Some(asked) => self.asked.set(Some(asked)),
                None => {}
            }
        }
        if let Some(text) = &mut *self.text.borrow_mut() {
            text.input(own);
        }
        if let Some(toasts) = &mut *self.toasts.borrow_mut() {
            toasts.input(own);
        }
        if let Some(dialog) = &mut *self.dialog.borrow_mut() {
            dialog.surface.input(own);
        }
        if let Some(statistics) = &mut *self.statistics.borrow_mut() {
            statistics.input(own);
        }
        if let Some(locked) = &mut *self.lock.borrow_mut() {
            locked.surface.input(own);
        }
    }

    /// Opens its panel of the host's statistics, watching them while it is open, or closes it,
    /// which stops the watch.
    fn toggle_statistics(&self) {
        let opened = self.statistics_opened.get() + 1;
        self.statistics_opened.set(opened);
        if self.statistics.borrow_mut().take().is_some() {
            be_wasm_ops::guest::spawn(async {
                // A host that cannot hear it has stopped, which the root hears from its frames.
                let _ = host::watch_statistics(false).await;
            });
            return;
        }
        let Some(beui) = self.beui.borrow().clone() else {
            return;
        };
        let waker = self.waker.clone();
        let shown = Rc::clone(&self.shown_statistics);
        let panel = BeuiSurface::new(
            &beui,
            OwnSurface::new(STATISTICS_SURFACE, STATISTICS_AREA),
            1.0,
            move || waker.wake(),
            move || {
                let statistics = create_signal(HostStatistics {
                    generation: 0,
                    performance: Vec::new(),
                    memory: Vec::new(),
                    memory_file: None,
                });
                shown.set(Some(statistics));
                view! {
                    <Root>
                        <StatisticRows statistics={statistics} />
                    </Root>
                }
            },
        );
        match panel {
            Ok(panel) => *self.statistics.borrow_mut() = Some(panel),
            // The panel is for debugging: one that cannot be drawn is left closed.
            Err(_) => return,
        }
        be_wasm_ops::guest::spawn(self.clone().hear_statistics(opened));
    }

    /// Watches the host's statistics and shows each change of them in the panel opened as the
    /// `opened`th, until it closes or the host stops answering.
    async fn hear_statistics(self, opened: u64) {
        if host::watch_statistics(true).await.is_err() {
            return;
        }
        let mut seen = 0;
        while let Ok(statistics) = host::statistics(seen).await {
            if self.statistics_opened.get() != opened {
                return;
            }
            seen = statistics.generation;
            if let (Some(panel), Some(shown)) = (
                &mut *self.statistics.borrow_mut(),
                self.shown_statistics.get(),
            ) {
                panel.enter(|| shown.set(statistics));
            }
        }
    }

    /// Opens or closes its dialog as its input asked, or as the person closed it from inside.
    /// It opens with its scrim, interception of Escape and, once drawn, the focus; it closes
    /// giving the focus back to the layer that had it, and Escape to whatever has the focus.
    fn settle_dialog(&self) -> Result<(), String> {
        let closed = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| dialog.closed.borrow_mut().take());
        let asked = self.asked.take();
        if let Some(named) = &closed
            && let Some(name) = named.clone()
            && let (Some(text), Some(shown)) = (&mut *self.text.borrow_mut(), self.named.get())
        {
            text.enter(|| shown.set(Some(name)));
        }
        if closed.is_some() || asked == Some(Asked::Close) {
            let Some(dialog) = self.dialog.borrow_mut().take() else {
                return Ok(());
            };
            let mut embedding = self.embedding.borrow_mut();
            embedding.intercept(chords(false));
            let told = embedding.focus(None, dialog.had);
            drop(embedding);
            self.heard(&told);
            return Ok(());
        }
        // No dialog opens while the session is locked, so the focus the lock gives back is the
        // one it took.
        let locked = self.lock.borrow().is_some()
            || self
                .lock_state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.locked);
        if asked != Some(Asked::Open) || self.dialog.borrow().is_some() || locked {
            return Ok(());
        }
        let Some(beui) = self.beui.borrow().clone() else {
            return Ok(());
        };
        let closed = Rc::<RefCell<Option<Option<String>>>>::default();
        let closing = Rc::clone(&closed);
        let waker = self.waker.clone();
        let surface = BeuiSurface::new(
            &beui,
            OwnSurface::new(DIALOG_SURFACE, DIALOG_SIZE),
            1.0,
            move || waker.wake(),
            move || {
                let done = Callback::new(move |name: Option<String>| {
                    *closing.borrow_mut() = Some(name);
                });
                view! {
                    <Root clear_color=ColorRole::None>
                        <RenameDialog done={done} />
                    </Root>
                }
            },
        )?;
        let mut embedding = self.embedding.borrow_mut();
        let had = embedding.focused(None).map(|layer| layer.id);
        // Until the dialog has the focus, Escape is the root's, wherever the focus is.
        embedding.intercept(chords(true));
        drop(embedding);
        *self.dialog.borrow_mut() = Some(Dialog {
            surface,
            closed,
            had,
            focused: false,
        });
        Ok(())
    }
}

/// What the stack the root starts starts with: what its host says (`host.stack-start`), as
/// be-root starts it, else no apps and no dev workspace.
async fn stack_config() -> StartConfig {
    match host::stack_start().await {
        Ok(Some(start)) => be_sdk_root::stack::start_config(start),
        _ => StartConfig {
            dev_workspace: None,
            device: be_wasm_stack_api::DeviceClass::Desktop,
            desktop: false,
            device_name: "Desktop".to_owned(),
            apps: Vec::new(),
            build: None,
            utc_offset: 0,
        },
    }
}

/// Says through its host why the host's writes to its settings were not written.
fn settings_refused(why: String) {
    be_wasm_ops::guest::spawn(async move {
        let _ = say(format!("{SETTINGS_REFUSED}{why}")).await;
    });
}

thread_local! {
    /// The markers it said through its host (`say`), in order, which its tree lists.
    static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// How many of them its host was last shown in its tree, while the host asks for it.
    static DESCRIBED: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Says `marker` through its host (`host.open-page`), which its tests read (`take_pages`), and
/// lists it in its accessibility tree, which a host test waits on (drive's `wait`).
fn say(marker: String) -> impl std::future::Future {
    SAID.with_borrow_mut(|said| said.push(marker.clone()));
    host::open_page(marker)
}

/// Its tree, a window listing each marker it said as a label, as `frame-done.accessibility`
/// carries it: while `describe` asks for it, whole whenever it said another or the host just
/// began asking, and otherwise none, as nothing changed.
fn said_tree(describe: bool) -> Option<Vec<u8>> {
    use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};
    if !describe {
        DESCRIBED.set(None);
        return None;
    }
    let said = SAID.with_borrow(Clone::clone);
    if DESCRIBED.get() == Some(said.len()) {
        return None;
    }
    DESCRIBED.set(Some(said.len()));
    let labels = (0..said.len()).map(|index| NodeId(2 + index as u64));
    let mut window = Node::new(Role::Window);
    window.set_children(labels.clone().collect::<Vec<_>>());
    let mut nodes = vec![(NodeId(1), window)];
    for (id, marker) in labels.zip(said) {
        let mut label = Node::new(Role::Label);
        label.set_label(marker);
        nodes.push((id, label));
    }
    Some(described(TreeUpdate {
        nodes,
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    }))
}

/// `tree` whole, encoded as `frame-done.accessibility` is.
fn described(tree: be_sdk_api::accesskit::TreeUpdate) -> Vec<u8> {
    be_wasm_ops::encode(&be_sdk_api::accessibility::Description::from(
        be_sdk_api::Description {
            tree: Some(tree),
            kept: Vec::new(),
        },
    ))
}

/// A window whose node lists its one child twice, encoded as `frame-done.accessibility` is.
fn invalid_tree() -> Vec<u8> {
    use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};
    let mut window = Node::new(Role::Window);
    window.set_children(vec![NodeId(2), NodeId(2)]);
    let tree = TreeUpdate {
        nodes: vec![(NodeId(1), window), (NodeId(2), Node::new(Role::Button))],
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    };
    described(tree)
}

/// The chords the root takes ahead of the focus, while the session is not locked: F2, which
/// opens the dialog, F3, which opens and closes the statistics panel, F4, which locks the
/// session, F6, which starts the block stack, F7, which describes an invalid tree, F8, which
/// loses the stack, F9, which spawns it again, F10 and F12, which ask for file dialogs, and
/// Escape while the dialog is open but the focus
/// is outside it. With the focus in the dialog, Escape is its document's, which closes it once
/// nothing in it (a popup) took the key first.
/// A layer `size` points across filled with `color`, taking no input: the one layer of each of
/// its windows.
fn filled(id: LayerId, size: (f32, f32), color: [u8; 4]) -> be_lib_layers::Layer {
    let (width, height) = size;
    be_lib_layers::Layer {
        id,
        surface: Surface::Fill,
        size: (width as u32, height as u32),
        transform: be_lib_layers::Affine::IDENTITY,
        clip: be_lib_geometry::Rect::from_min_size(
            pos2(0.0, 0.0),
            be_lib_geometry::vec2(width, height),
        ),
        corner_radius: 0.0,
        opacity: 1.0,
        fill: Some(color),
        shown: true,
        input: LayerInput {
            hit: Area::Nowhere,
            focuses: false,
            ..LayerInput::default()
        },
    }
}

/// The layer of its own window showing its offscreen window, shown at `size`: the texture its
/// host draws it into, in pixels at its pixels per point, at `OFFSCREEN_ORIGIN`.
fn offscreen_shown(size: be_wasm_root_api::WindowSize) -> be_lib_layers::Layer {
    let pixels = |points: f32| (points * size.pixels_per_point).ceil().max(1.0);
    let (width, height) = (pixels(size.width), pixels(size.height));
    let mut layer = filled(OFFSCREEN_SHOWN, (width, height), [0; 4]);
    layer.surface = Surface::Offscreen(OFFSCREEN_WINDOW);
    layer.fill = None;
    let scale = 1.0 / size.pixels_per_point;
    layer.transform = be_lib_layers::Affine::from_axes(
        be_lib_geometry::vec2(scale, 0.0),
        be_lib_geometry::vec2(0.0, scale),
        pos2(OFFSCREEN_ORIGIN.0, OFFSCREEN_ORIGIN.1),
    );
    layer
}

fn chords(escape: bool) -> Vec<KeyChord> {
    let mut chords = vec![
        KeyChord::new(OPENS_DIALOG, Modifiers::NONE),
        KeyChord::new(OPENS_STATISTICS, Modifiers::NONE),
        KeyChord::new(LOCKS_SESSION, Modifiers::NONE),
        KeyChord::new(UNLOCKS_TWICE, Modifiers::NONE),
        KeyChord::new(STARTS_STACK, Modifiers::NONE),
        KeyChord::new(DESCRIBES_AN_INVALID_TREE, Modifiers::NONE),
        KeyChord::new(LOSES_STACK, Modifiers::NONE),
        KeyChord::new(RESPAWNS_STACK, Modifiers::NONE),
        KeyChord::new(PICKS_FILE, Modifiers::NONE),
        KeyChord::new(SAVES_FILE, Modifiers::NONE),
        KeyChord::new(OPENS_WINDOW, Modifiers::NONE),
        KeyChord::new(OPENS_WINDOW, Modifiers::SHIFT),
        KeyChord::new(OPENS_MAIN_WINDOW, Modifiers::NONE),
    ];
    if escape {
        chords.push(KeyChord::new(Key::Escape, Modifiers::NONE));
    }
    chords
}

/// The dialog: a name, which it focuses, and Cancel, Share where its host has a share sheet
/// (which hands the name to it), and Rename, filling its surface. `done` hears how it closed:
/// with the name, or none.
#[component]
fn RenameDialog(done: Callback<Option<String>>) -> NodeId {
    let name = create_signal(String::new());
    let rename = move || done.call(Some(name.get()));
    let sheet = use_share_sheet();
    let share_name = move || share(be_lib_window_system::clip::Clip::text(name.get_untracked()));
    // Escape closes it once nothing inside it, such as a popup, took the key first.
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let closes = event
                .press()
                .is_some_and(|press| press.pressed && !press.repeat && press.key == Key::Escape);
            if closes {
                done.call(None);
            }
            closes
        },
    );
    view! {
        <Frame
            width=Length::FILL
            height=Length::FILL
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Lg
        >
            <DialogBody
                title=DIALOG_TITLE
                scrolls=false
                actions={vec![
                    DialogAction::cancel("Cancel"),
                    DialogAction::secondary("Share", share_name).shown(sheet),
                    DialogAction::primary("Rename", rename),
                ]}
                on_dismiss={move || done.call(None)}
            >
                <TextInput
                    value={name}
                    label="Name"
                    focused=true
                    on_submit={move |_: String| rename()}
                />
            </DialogBody>
        </Frame>
    }
}

/// A notice of its host's as a toast: one that says something failed is an alert, which stays
/// until it is answered; it offers to copy its report and to open its link.
fn toast(notice: &Notice) -> Toast {
    let report = notice.report.iter().map(|_| ToastAction {
        key: COPY_REPORT.to_owned(),
        label: "Copy report".to_owned(),
    });
    let link = notice.link.iter().map(|_| ToastAction {
        key: OPEN_LINK.to_owned(),
        label: "Open".to_owned(),
    });
    Toast {
        id: notice.id,
        message: notice.message.clone(),
        danger: notice.failure,
        actions: report.chain(link).collect(),
        ..Toast::default()
    }
}

/// The key of a toast's action that copies its notice's report.
const COPY_REPORT: &str = "copy-report";

/// The key of a toast's action that opens its notice's link.
const OPEN_LINK: &str = "open-link";

/// Does what the person chose of the notice `id`, with its own host (copying its report,
/// opening its link), or dismisses it with none, and tells its host it is gone.
fn answer(notices: Signal<Vec<Notice>>, id: u64, action: Option<String>) {
    let notice =
        notices.with_untracked(|notices| notices.iter().find(|notice| notice.id == id).cloned());
    let Some(notice) = notice else {
        return;
    };
    let item = |report: String| be_wasm_ops::encode(&be_lib_ui_types::ClipItem::text(report));
    match (action.as_deref(), notice.report, notice.link) {
        (None, _, _) => {}
        (Some(COPY_REPORT), Some(report), _) => {
            let copied = vec![item(report)];
            be_wasm_ops::guest::spawn(async move {
                let _ = host::copy(copied).await;
            });
        }
        (Some(OPEN_LINK), _, Some(link)) => {
            be_wasm_ops::guest::spawn(async move {
                let _ = host::open_page(link).await;
            });
        }
        // An action the notice does not offer changes nothing.
        (Some(_), _, _) => return,
    }
    notices.update(|notices| notices.retain(|notice| notice.id != id));
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = host::dismiss_notice(id).await;
    });
}

/// Its host's notices as toasts at the top right of its surface, each gone at once from here
/// when dismissed or done, as its host lets go of it.
#[component]
fn Notices(notices: Signal<Vec<Notice>>) -> NodeId {
    let (width, height) = TOAST_AREA;
    let area = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32));
    let toasts =
        create_memo(move || notices.with(|notices| notices.iter().map(toast).collect::<Vec<_>>()));
    view! {
        <Toasts
            anchor={OverlayAnchor::Rect(area)}
            edge=Edge::TopEnd
            toasts={toasts}
            on_dismiss={move |id: u64| answer(notices, id, None)}
            on_action={move |(id, key): (u64, String)| answer(notices, id, Some(key))}
        />
    }
}

/// The strip of text: `TEXT`, and `LATER_TEXT` from `LATER` on, or the `name` the dialog gave.
/// The fixture's statistics panel: its title and each row the host showed it, a line of text
/// apiece, which is all its tests check. be-root's is the one a person sees.
#[component]
fn StatisticRows(statistics: Signal<HostStatistics>) -> NodeId {
    let lines = create_memo(move || {
        statistics.with(|statistics| {
            statistics
                .performance
                .iter()
                .chain(&statistics.memory)
                .map(|row| {
                    [&row.name, &row.current, &row.average, &row.peak]
                        .into_iter()
                        .filter(|cell| !cell.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("  ")
                })
                .collect::<Vec<_>>()
        })
    });
    let keys = create_memo(move || (0..lines.with(Vec::len)).collect::<Vec<_>>());
    view! {
        <Frame width=Length::FILL height=Length::FILL padding=Space::Md>
            <List spacing=Space::Xs>
                <Text style=TextStyle::TITLE>{STATISTICS_TITLE}</Text>
                <ForEach value={keys}>|index: usize| {
                    let line = create_memo(move || {
                        lines.with(|lines| lines.get(index).cloned().unwrap_or_default())
                    });
                    view! {
                        <Text>{line}</Text>
                    }
                }</ForEach>
            </List>
        </Frame>
    }
}

/// The fixture's lock screen: a password field it focuses, which hands what was typed to its
/// host to check, the host's refusal, and a button for each power action the host offers,
/// which is all its tests check. be-root's is the one a person sees.
#[component]
fn LockScreen(state: Signal<LockState>) -> NodeId {
    let password = create_signal(String::new());
    let refused = create_memo(move || state.with(|state| state.refused.clone()));
    let powers = create_memo(move || state.with(|state| state.power.clone()));
    let slots = create_memo(move || (0..powers.with(Vec::len)).collect::<Vec<usize>>());
    let submit = move |typed: String| {
        password.set(String::new());
        let typed = Password::from(typed);
        be_wasm_ops::guest::spawn(async move {
            // A host that cannot hear it has stopped, which the root hears from its frames.
            let _ = host::unlock(typed).await;
        });
    };
    view! {
        <Frame width=Length::FILL height=Length::FILL padding=Space::Lg>
            <List spacing=Space::Md>
                <TextInput
                    value={password}
                    label="Password"
                    kind={InputKind::Password}
                    focused=true
                    on_submit={submit}
                />
                <Show value={refused}>|reason: ReadSignal<String>|
                    <Text>{reason}</Text>
                </Show>
                <List direction=Direction::Horizontal spacing=Space::Xs>
                    <ForEach value={slots}>|index: usize| {
                        let action = create_memo(move || {
                            powers.with(|powers| powers.get(index).copied())
                        });
                        let label = create_memo(move || {
                            action.get().map(|action| format!("{action:?}")).unwrap_or_default()
                        });
                        view! {
                            <Button
                                label
                                on_click={move || {
                                    if let Some(action) = action.get_untracked() {
                                        be_wasm_ops::guest::spawn(async move {
                                            // A host that cannot hear it has stopped, which the
                                            // root hears from its frames.
                                            let _ = host::lock_power(action).await;
                                        });
                                    }
                                }}
                            />
                        }
                    }</ForEach>
                </List>
            </List>
        </Frame>
    }
}

#[component]
fn Strip(name: Signal<Option<String>>) -> NodeId {
    let later = create_signal(false);
    let timer = create_timer(move || {
        later.set(true);
        None
    });
    timer.start(LATER);
    let shown = create_memo(move || match (name.get(), later.get()) {
        (Some(name), _) => name,
        (None, true) => LATER_TEXT.to_owned(),
        (None, false) => TEXT.to_owned(),
    });
    view! {
        <Frame align=Align2::START padding=Space::Xs>
            <Text size=TextSize::Sm>{shown}</Text>
        </Frame>
    }
}

impl frames::exports::Guest for Root {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let root = self.clone();
        Box::pin(async move {
            let time = Duration::from_nanos(request.time);
            let closed = root
                .windows
                .borrow_mut()
                .heard(&request)
                .expect("the root's host tells it of its windows");
            for window in closed {
                be_wasm_ops::guest::spawn(async move {
                    let _ = say(format!("{WINDOW_CLOSED}{}", window.raw())).await;
                });
            }
            root.own(time, Duration::from_nanos(request.wall_clock))
                .await
                .expect("the root's host gives it fonts and a device to draw its own surface on");
            root.settle_dialog()
                .expect("the root draws its dialog with beui");
            root.settle_lock()
                .expect("the root draws its lock screen with beui");
            let dropped = root.let_go.borrow_mut().take_if(|before| before.dropped());
            if dropped.is_some() {
                be_wasm_ops::guest::spawn(async {
                    let _ = say(STACK_LET_GO.to_owned()).await;
                });
            }
            if request.time == RESIZES {
                if let Some(own) = &mut *root.own.borrow_mut() {
                    own.resize(RESIZED);
                }
                *root.unpresented.borrow_mut() = Some(OwnSurface::new(UNPRESENTED_SURFACE, SIZE));
            } else if let Some(text) = &mut *root.text.borrow_mut() {
                text.frame()
                    .expect("the root draws its strip of text with beui");
            }
            let own = root
                .own
                .borrow()
                .as_ref()
                .map(|own| own.layer(ROOT_LAYER, pos2(0.0, 0.0), 1.0))
                .expect("the root made its own surface");
            let text = root
                .text
                .borrow()
                .as_ref()
                .map(|text| text.layer(TEXT_LAYER, pos2(0.0, 0.0)))
                .expect("the root made its strip of text");
            if let Some(toasts) = &mut *root.toasts.borrow_mut() {
                toasts.frame().expect("the root draws its toasts with beui");
            }
            if let Some(dialog) = &mut *root.dialog.borrow_mut() {
                dialog
                    .surface
                    .frame()
                    .expect("the root draws its dialog with beui");
            }
            if let Some(statistics) = &mut *root.statistics.borrow_mut() {
                statistics
                    .frame()
                    .expect("the root draws its statistics with beui");
            }
            if let Some(locked) = &mut *root.lock.borrow_mut() {
                locked
                    .surface
                    .frame()
                    .expect("the root draws its lock screen with beui");
            }
            // The dialog's own actions closed it: gone from this frame already.
            root.settle_dialog()
                .expect("the root draws its dialog with beui");
            let mut layers = vec![own.clone(), text];
            if request.time == CLOSES {
                if let Some(app) = root.app.borrow_mut().take() {
                    root.embedding.borrow_mut().remove(app.instance());
                }
            } else if request.time != RESIZES {
                let app = root.app(time);
                let deadline = pin!(host::deadline());
                let drawn = pin!(app.frame(time));
                let late = !first(drawn, deadline).await;
                layers.extend(app.layer(SCREEN, pos2(ORIGIN.0, ORIGIN.1)));
                if late {
                    let mut marker = own;
                    marker.id = LATE_LAYER;
                    marker.surface = Surface::Root(1);
                    layers.push(marker);
                }
            }
            // Its statistics panel while it is open, over the app: it scrolls, so it takes
            // presses, but never the focus from what the person works in.
            if let Some(statistics) = &*root.statistics.borrow() {
                let mut layer = statistics.layer(
                    STATISTICS_LAYER,
                    pos2(STATISTICS_ORIGIN.0, STATISTICS_ORIGIN.1),
                );
                layer.input.focuses = false;
                layers.push(layer);
            }
            // While the dialog is open, over the rest: its scrim, which takes no press itself but
            // captures every one that misses the dialog for the root's own layer, which closes
            // it, and never takes the focus; and the dialog over it.
            if let Some(dialog) = &*root.dialog.borrow()
                && let Some(scrim) = &*root.scrim.borrow()
            {
                let mut layer = scrim.layer(SCRIM_LAYER, pos2(0.0, 0.0), 1.0);
                layer.input = LayerInput {
                    hit: Area::Nowhere,
                    captures: true,
                    focuses: false,
                    placer: Some(ROOT_LAYER),
                    ..LayerInput::default()
                };
                layers.push(layer);
                layers.push(
                    dialog
                        .surface
                        .layer(DIALOG_LAYER, pos2(DIALOG_ORIGIN.0, DIALOG_ORIGIN.1)),
                );
            }
            // While the session is locked, its lock screen over everything, taking every press,
            // with no toast over it: it shows nothing it would not show a stranger.
            let locked = root.lock.borrow().is_some();
            if let Some(locked) = &*root.lock.borrow() {
                let mut layer = locked.surface.layer(LOCK_LAYER, pos2(0.0, 0.0));
                layer.input = LayerInput {
                    hit: Area::Whole,
                    captures: true,
                    focuses: true,
                    ..LayerInput::default()
                };
                layers.push(layer);
            }
            // Over everything, while a toast shows: hit only where one is, and never taking the
            // focus from what the person works in.
            if let Some(toasts) = &*root.toasts.borrow()
                && !locked
                && let hit @ Area::Region(_) = toasts.overlay_area()
            {
                let mut layer = toasts.layer(TOAST_LAYER, pos2(0.0, 0.0));
                layer.input = LayerInput {
                    hit,
                    focuses: false,
                    ..LayerInput::default()
                };
                layers.push(layer);
            }
            let mut list = LayerList {
                windows: vec![WindowLayers {
                    window: None,
                    layers,
                }],
            };
            // Its offscreen window, drawn into a texture its own window shows.
            let offscreen = be_lib_ui_types::WindowId::from_raw(OFFSCREEN_WINDOW);
            if let Some(size) = root.windows.borrow().size(offscreen) {
                // Its fill, and over it the triangle's screen, as the root's own window shows it.
                let screen = root
                    .app
                    .borrow()
                    .as_ref()
                    .and_then(|app| app.layer(SCREEN, pos2(0.0, 0.0)));
                list.windows.push(WindowLayers {
                    window: Some(offscreen),
                    layers: std::iter::once(filled(
                        OFFSCREEN_LAYER,
                        OFFSCREEN_SIZE,
                        OFFSCREEN_COLOR,
                    ))
                    .chain(screen)
                    .collect(),
                });
                list.windows[0].layers.push(offscreen_shown(size));
            }
            let second = be_lib_ui_types::WindowId::from_raw(SECOND_WINDOW);
            if root.windows.borrow().is_open(second) {
                list.windows.push(WindowLayers {
                    window: Some(second),
                    layers: vec![{
                        // It takes presses, which it says.
                        let mut layer = filled(SECOND_LAYER, SECOND_SIZE, SECOND_COLOR);
                        layer.input.hit = Area::Whole;
                        layer
                    }],
                });
            }
            let mut embedding = root.embedding.borrow_mut();
            let wants = embedding.wants();
            let owes = embedding.owes();
            let drawn = embedding.drew(list);
            // The lock screen, or else the dialog, drawn for the first time takes the focus.
            let focus = match (&mut *root.lock.borrow_mut(), &mut *root.dialog.borrow_mut()) {
                (Some(locked), _) if !locked.focused => {
                    locked.focused = true;
                    embedding.focus(None, Some(LOCK_LAYER))
                }
                (None, Some(dialog)) if !dialog.focused => {
                    dialog.focused = true;
                    embedding.focus(None, Some(DIALOG_LAYER))
                }
                _ => Vec::new(),
            };
            // While locked, the root takes no key ahead of the lock screen. Otherwise Escape is
            // the root's while its dialog is open and the focus is outside it.
            let outside = root.dialog.borrow().is_some()
                && embedding.focused(None).map(|layer| layer.id) != Some(DIALOG_LAYER);
            embedding.intercept(match locked {
                true => vec![KeyChord::new(UNLOCKS_TWICE, Modifiers::NONE)],
                false => chords(outside),
            });
            drop(embedding);
            root.heard(&drawn.own);
            root.heard(&focus);
            let embedding = root.embedding.borrow();
            let requests = embedding.requests(None);
            // Its documents want a frame at once (one heard input or was woken) or later.
            let documents = [&root.text, &root.toasts]
                .into_iter()
                .filter_map(|surface| surface.borrow().as_ref().and_then(BeuiSurface::next));
            let dialog = root
                .dialog
                .borrow()
                .as_ref()
                .and_then(|dialog| dialog.surface.next());
            let statistics = root
                .statistics
                .borrow()
                .as_ref()
                .and_then(BeuiSurface::next);
            let lock = root
                .lock
                .borrow()
                .as_ref()
                .and_then(|locked| locked.surface.next());
            let next = wants
                .next
                .into_iter()
                .chain(documents)
                .chain(dialog)
                .chain(statistics)
                .chain(lock)
                .min();
            // The input method is where the focused surface edits: an app's screen, or the
            // field of its dialog.
            let ime = embedding.ime(None).or_else(|| {
                let focused = embedding.focused(None)?;
                let dialog = root.dialog.borrow();
                let lock = root.lock.borrow();
                match focused.id {
                    DIALOG_LAYER => dialog.as_ref()?.surface.ime(focused),
                    LOCK_LAYER => lock.as_ref()?.surface.ime(focused),
                    _ => None,
                }
            });
            // What a paste brings the focused surface: an app's screen's formats, or those its
            // dialog's or lock screen's focus takes.
            let pastes = embedding.pastes(None).unwrap_or_else(|| {
                let Some(focused) = embedding.focused(None) else {
                    return Vec::new();
                };
                let dialog = root.dialog.borrow();
                let lock = root.lock.borrow();
                let surface = match focused.id {
                    DIALOG_LAYER => dialog.as_ref().map(|dialog| &dialog.surface),
                    LOCK_LAYER => lock.as_ref().map(|locked| &locked.surface),
                    _ => None,
                };
                surface.map(BeuiSurface::pastes).unwrap_or_default()
            });
            // What it delivered to the host's surfaces, the last of this frame's input taken.
            drop(embedding);
            let host_input = root.embedding.borrow_mut().take_host_input();
            let mut windows = vec![be_wasm_root_api::AskedOfWindow {
                window: None,
                ime: match ime {
                    Some(area) => be_wasm_root_api::ImeShown::At(area.encode()),
                    None => be_wasm_root_api::ImeShown::Hidden,
                },
                pastes,
                every_sample: requests.every_sample,
                cursor: requests.cursor.name().to_owned(),
                cursor_window: requests.cursor_window,
                pointer_locked: requests.pointer_locked,
                fullscreen: false,
                accessibility: match root.invalid_tree.take() {
                    true => Some(invalid_tree()),
                    false => said_tree(request.describe),
                },
            }];
            // Its second window asks a cursor of its own, and every sample of the pointer's moves.
            if root
                .windows
                .borrow()
                .is_open(be_lib_ui_types::WindowId::from_raw(SECOND_WINDOW))
            {
                windows.push(be_wasm_root_api::AskedOfWindow {
                    cursor: SECOND_CURSOR.name().to_owned(),
                    every_sample: true,
                    ..be_wasm_root_api::AskedOfWindow::nothing(Some(SECOND_WINDOW))
                });
            }
            FrameDone {
                layers: Some(drawn.layers),
                next: next.map(|at| u64::try_from(at.as_nanos()).unwrap_or(u64::MAX)),
                owes,
                windows,
                host_input,
                apps_in_use: None,
                window_requests: root.windows.borrow_mut().take_requests(),
                locked: root.lock.borrow().is_some(),
            }
        })
    }
}

impl input::exports::Guest for Root {
    fn deliver(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let own = self
            .embedding
            .borrow_mut()
            .input(window, scale, &events)
            .unwrap_or_default()
            .own;
        self.heard(&own);
        // What it asked of the dialog is done with the next frame, which this asks for.
        if self.asked.get().is_some() {
            self.waker.wake();
        }
        Box::pin(async {})
    }

    fn drag_files(
        &self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> LocalFuture<()> {
        self.embedding.borrow_mut().drag_files(window, drag);
        Box::pin(async {})
    }
    /// An assistive technology's action on a node of its tree, done on the app's view showing
    /// it (`Embedding::act`). One on its own surface's strip (`Acted::Own`) is dropped: the
    /// strip takes no action, and the keyboard it would move there is left where it is, so it
    /// follows nothing (`follow_focus`).
    fn act(&self, window: Option<u64>, request: Vec<u8>) -> LocalFuture<()> {
        if let Some(request) =
            be_wasm_ops::decode::<be_sdk_api::accessibility::ActionRequest>(&request)
            && let be_sdk_root::Acted::App(told) =
                self.embedding.borrow_mut().act(window, request.into())
        {
            self.heard(&told);
        }
        Box::pin(async {})
    }
}

impl stack_state::exports::Guest for Root {
    /// Which block stack the root reaches and what drive waits on of its instance
    /// (`be_sdk_root::stack::in_step`).
    fn in_step(&self, seen: u64) -> LocalFuture<be_wasm_root_api::StackInStep> {
        be_sdk_root::stack::in_step(seen)
    }
}

impl paintings::exports::Guest for Root {
    /// Its own surface's painting, all `ROOT_COLOR`, and what beui painted of its strip and,
    /// while one shows, its toasts. After a `RESIZES` frame the painting has the surface's new
    /// size while the host still shows the first fill at the old one: the root never presents
    /// it again, which is what that frame tests (the host keeps a surface's last frame until it
    /// is presented anew).
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        let own = self.own.borrow().as_ref().map(|own| {
            let (width, height) = own.size();
            let painting = Painting {
                frame: PaintFrame {
                    size: [width, height],
                    pixels_per_point: 1.0,
                    background: ROOT_COLOR.map(|channel| (channel * 255.0).round() as u8),
                    primitives: Vec::new(),
                },
                textures: Default::default(),
            };
            (u64::from(own.id()), painting)
        });
        let painted = |surface: &BeuiSurface| Some((u64::from(surface.id()), surface.painting()?));
        let text = self.text.borrow().as_ref().and_then(painted);
        // Its toasts only while one shows, as its layer list shows them.
        let toasts = self
            .toasts
            .borrow()
            .as_ref()
            .filter(|toasts| toasts.overlay_area() != Area::Nowhere)
            .and_then(painted);
        // Its scrim and dialog only while the dialog is open, as its layer list shows them.
        let dialog = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| painted(&dialog.surface));
        let scrim = dialog.as_ref().and_then(|_| {
            let scrim = self.scrim.borrow();
            let scrim = scrim.as_ref()?;
            let (width, height) = scrim.size();
            let painting = Painting {
                frame: PaintFrame {
                    size: [width, height],
                    pixels_per_point: 1.0,
                    background: SCRIM_COLOR.map(|channel| (channel * 255.0).round() as u8),
                    primitives: Vec::new(),
                },
                textures: Default::default(),
            };
            Some((u64::from(scrim.id()), painting))
        });
        // Its statistics panel only while it is open, and its lock screen while locked.
        let statistics = self.statistics.borrow().as_ref().and_then(painted);
        let lock = self
            .lock
            .borrow()
            .as_ref()
            .and_then(|locked| painted(&locked.surface));
        let painted = ScreenPaintings {
            screens: own
                .into_iter()
                .chain(text)
                .chain(statistics)
                .chain(scrim)
                .chain(dialog)
                .chain(toasts)
                .chain(lock)
                .collect(),
            overflows: Vec::new(),
        };
        Box::pin(async move { painted.encode() })
    }

    /// The layer a press there reaches as its window's router routes it (`Embedding::reaches`).
    fn hit(&self, window: Option<u64>, x: f32, y: f32) -> LocalFuture<Option<u64>> {
        let reached = self
            .embedding
            .borrow()
            .reaches(window, be_lib_geometry::pos2(x, y))
            .map(|layer| layer.0);
        Box::pin(async move { reached })
    }
}

/// Waits for whichever of `left` and `right` finishes first: answers whether `left` did.
async fn first<A: Future, B: Future>(mut left: Pin<&mut A>, mut right: Pin<&mut B>) -> bool {
    std::future::poll_fn(|context| {
        if left.as_mut().poll(context).is_ready() {
            return Poll::Ready(true);
        }
        match right.as_mut().poll(context).is_ready() {
            true => Poll::Ready(false),
            false => Poll::Pending,
        }
    })
    .await
}

fn opening() -> Opening {
    Opening {
        instance: EditorInstanceId(1),
        editor: EDITOR,
        account_id: [3; 16],
        organization_id: [4; 16],
        client_id: [5; 16],
        offers_share: true,
        kind: OpeningKind::Block(OpenBlock {
            block_id: [1; 16],
            block_type: BLOCK_TYPE,
            view_block: None,
            editable: true,
            page_origin: String::new(),
            host_palette: false,
        }),
    }
}

fn screen() -> ScreenRequest {
    let (width, height) = SCREEN_SIZE;
    ScreenRequest {
        screen: SCREEN,
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: ViewVec2 {
                x: width as f32,
                y: height as f32,
            },
            visible: ViewPos2::ZERO,
            pixel_width: width * RASTER,
            pixel_height: height * RASTER,
            scale_factor: RASTER as f32,
            raster: RASTER as f32,
        },
        windows: false,
        host_place: None,
        docked: false,
        anchor_space: None,
        fit: false,
        origin: None,
        view_frame: None,
    }
}

pub struct Embedder {
    executor: Executor,
}

impl Guest for Embedder {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            executor: be_wasm_root_api::executor(Root::new(waker)),
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        // What the gpu settled since the last step, as be-sdk polls for an app.
        be_wasm_gpu_guest::poll();
        self.executor.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Embedder);
