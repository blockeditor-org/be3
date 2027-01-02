//! The handles `Context` gives on each of its concerns (`Context::windows`, `requests`, ...):
//! each borrows the context and holds all of its concern's methods, those that ask for a frame
//! included.

use super::*;

use crate::accessibility::Fragment;
use crate::pacing::FrameThreads;
use crate::screen_simulation::ScreenSimulation;
use crate::window::WindowHosting;
use be_lib_window_system::clip::Clip;
use be_lib_window_system::file_picker::FilePickId;
use be_lib_window_system::file_saver::FileSaveId;
use be_lib_window_system::window::Icon;
use beui_types::{
    ActionGroup, ClipItem, FileFilter, FilePick, FileSave, HostPlacement, PreferenceLayer,
    PreferenceSource, Preferences, SavedFile, Sides, WindowPlacement,
};
use beui_types::{FontId, TextLayout, WindowSpec};

/// How many pixels wide and high a window's icon is drawn: the size a phone lists apps at.
const ICON_SIDE: u32 = 96;

/// The clock a context's frames are timed by (`Context::clock`): the system's while it runs, or
/// one a host or test stops and moves on itself.
pub struct Clock<'a> {
    pub(super) context: &'a Context,
}

impl Clock<'_> {
    /// The time of the frame it is in, or of the last one.
    pub fn now(&self) -> Instant {
        self.context.inner.now.get()
    }

    /// Stops the clock where it is.
    pub fn stop(&self) {
        self.context.inner.clock.set(Some(self.now()));
    }

    /// Lets the clock run again.
    pub fn run(&self) {
        self.context.inner.clock.set(None);
    }

    pub fn stopped(&self) -> bool {
        self.context.inner.clock.get().is_some()
    }

    /// Stops the clock at `now`.
    pub fn set(&self, now: Instant) {
        self.context.inner.clock.set(Some(now));
        self.context.inner.now.set(now);
        crate::timer::set_frame_clock(now);
    }

    /// Stops the clock `by` later than it is.
    pub fn advance(&self, by: Duration) {
        let from = self.context.inner.clock.get();
        self.set(from.unwrap_or_else(|| self.now()) + by);
    }

    /// Has a running clock move on `step` each frame rather than read the system's: a program a
    /// test steps in process, whose frames run as fast as they can, sees time pass with its
    /// frames, the same every run. `advance` cannot stand in for it: it stops the clock, which
    /// such a program is to see running.
    pub fn run_in_steps(&self, step: Duration) {
        self.context.inner.running_step.set(Some(step));
    }

    /// The time a frame run now is at.
    pub fn frame_time(&self) -> Instant {
        let inner = &self.context.inner;
        match (inner.clock.get(), inner.running_step.get()) {
            (Some(stopped), _) => stopped,
            (None, Some(step)) => self.now() + step,
            (None, None) => Instant::now(),
        }
    }
}

/// The preferences a context gives the documents it shows (`Context::preferences`).
pub struct ContextPreferences<'a> {
    pub(super) context: &'a Context,
}

impl ContextPreferences<'_> {
    /// What its layers come to.
    pub fn current(&self) -> Preferences {
        self.layers().resolve()
    }

    pub fn layers(&self) -> PreferenceLayers {
        self.context.inner.preferences.get()
    }

    /// Sets the layer `source` chooses, asking for a frame when it changes.
    pub fn set_layer(&self, source: PreferenceSource, layer: PreferenceLayer) {
        let mut layers = self.layers();
        if layers.layer(source) == layer {
            return;
        }
        *layers.layer_mut(source) = layer;
        self.context.inner.preferences.set(layers);
        self.context.request_repaint();
    }
}

/// What the program asks of the platform's clipboard, share sheet and file dialogs, and what the
/// platform answers (`Context::requests`).
pub struct Requests<'a> {
    pub(super) context: &'a Context,
}

impl<'a> Requests<'a> {
    /// Puts `clip` on the clipboard at the end of the frame.
    pub fn copy(&self, clip: Clip) {
        self.context.inner.services.copy(clip)
    }

    /// Hands `clip` to the platform's share sheet at the end of the frame, where
    /// `has_share_sheet` says it has one.
    pub fn share(&self, clip: Clip) {
        self.context.inner.services.share(clip)
    }

    /// Opens `link` in the person's browser at the end of the frame, and answers it.
    pub fn open_link(&self, link: be_lib_window_system::links::LinkOpen) {
        self.context.inner.services.open_link(link)
    }

    /// Whether the platform has a share sheet, as its runner last said.
    pub fn has_share_sheet(&self) -> bool {
        self.context.inner.services.has_share_sheet()
    }

    /// Says whether the platform has a share sheet, as its runner finds.
    pub fn set_share_sheet(&self, sheet: bool) {
        self.context.inner.services.set_share_sheet(sheet)
    }

    /// Says something in the window goes back on the system's back.
    pub fn handle_back(&self) {
        self.context
            .inner
            .windows
            .window
            .borrow_mut()
            .requests
            .handles_back = true;
    }

    /// Says whether the document shows a field a secret is typed in.
    pub fn show_masked(&self, masked: bool) {
        let mut window = self.context.inner.windows.window.borrow_mut();
        window.requests.masked = be_lib_ui_types::Masked(masked);
    }

    /// Says which `formats` a paste may bring where the keyboard types.
    pub fn accept_pastes(&self, formats: &[String]) {
        let mut window = self.context.inner.windows.window.borrow_mut();
        window.requests.pastes = formats.to_vec();
    }

    /// Asks the platform to paste, unless a paste is asked already.
    pub fn request_paste(&self) {
        self.context.inner.services.request_paste()
    }

    /// Asks the platform for a paste the person typed (the platform's paste key).
    pub fn request_typed_paste(&self) {
        self.context.inner.services.request_typed_paste()
    }

    /// Ctrl+V, or Ctrl+Shift+V (`plain`), which pastes plain text only.
    pub fn paste_shortcut(&self, plain: bool) {
        self.context.inner.services.paste_shortcut(plain)
    }

    /// Reads the clipboard for the program itself, outside any focus: the first
    /// of `formats` it holds. Answered at the start of a later frame, `None`
    /// when it holds none of them.
    pub fn read_clipboard(
        &self,
        formats: Vec<String>,
        answer: impl FnOnce(Option<ClipItem>) + 'static,
    ) {
        self.context.inner.services.read_clipboard(formats, answer)
    }

    /// Calls `watcher` with each clip the program copies.
    pub fn watch_copies(&self, watcher: impl Fn(&Clip) + 'static) {
        self.context.inner.services.watch_copies(watcher)
    }

    /// A view asks the platform to pick a file matching `filter`; the answer comes as
    /// `file_picked`.
    pub fn pick_file(&self, filter: FileFilter) -> FilePickId {
        self.context.inner.services.pick_file(filter)
    }

    /// The platform answers the pick `id` asked for.
    pub fn file_picked(&self, id: FilePickId, pick: FilePick) {
        self.context.inner.services.file_picked(id, pick)
    }

    /// The runner takes the answer to the pick `id`, once it has come.
    pub fn take_file_pick(&self, id: FilePickId) -> Option<FilePick> {
        self.context.inner.services.take_file_pick(id)
    }

    /// A view asks the platform to save `file`; the answer comes as `file_saved`.
    pub fn save_file(&self, file: SavedFile) -> FileSaveId {
        self.context.inner.services.save_file(file)
    }

    /// The platform answers the save `id` asked for.
    pub fn file_saved(&self, id: FileSaveId, save: FileSave) {
        self.context.inner.services.file_saved(id, save)
    }

    /// The runner takes the answer to the save `id`, once it has come.
    pub fn take_file_save(&self, id: FileSaveId) -> Option<FileSave> {
        self.context.inner.services.take_file_save(id)
    }
}

/// A context's accessibility (`Context::accessibility`): the trees its documents publish, the
/// actions assistive technology asks of them, and the dump a driver keeps.
pub struct Accessibility<'a> {
    pub(super) context: &'a Context,
}

impl<'a> Accessibility<'a> {
    /// Queues an action assistive technology asked of a node and asks for a frame to run it.
    pub fn action(&self, request: ActionRequest) {
        self.context
            .inner
            .accessibility
            .actions
            .borrow_mut()
            .push(request);
        self.context.request_repaint();
    }

    /// Forgets which documents' trees were published, so each publishes its whole tree again.
    pub fn reset(&self) {
        self.context.inner.accessibility.reset()
    }

    /// Has the next frame tell the whole of `window`, and of the others only what changed: whoever
    /// holds that one's tree holds none of it yet.
    pub fn describe_whole(&self, window: WindowId) {
        self.context
            .inner
            .accessibility
            .asked
            .borrow_mut()
            .push(window);
    }

    /// The windows to tell the whole of this frame (`describe_whole`).
    pub(crate) fn asked(&self) -> Vec<WindowId> {
        self.context.inner.accessibility.asked.borrow().clone()
    }

    /// Whether `document`'s whole tree was published since the last reset.
    pub fn known(&self, document: u32) -> bool {
        self.context.inner.accessibility.known(document)
    }

    /// Describes the main window's documents, drawn on several surfaces, in a tree for each:
    /// `parts` is what each surface shows of the window, in its points, by a number the surface
    /// keeps while it stands, and the escaped tree of that number
    /// (`FrameOutput::escaped_accessibility_tree`) its tree. In the window's one tree
    /// again with none. Each overlay is whole in the part it shows most in, and so is each node
    /// that shows in one alone.
    pub fn set_parts(&self, parts: Rc<[(u64, Rect)]>) {
        self.context.inner.accessibility.set_parts(parts)
    }

    pub(crate) fn parts(&self) -> Rc<[(u64, Rect)]> {
        Rc::clone(&self.context.inner.accessibility.parts.borrow())
    }

    /// Adds `document`'s fragment to the window's tree this frame. A document is one fragment of
    /// it, published at most once a frame: published twice, its root would be listed twice, a
    /// duplicate child AccessKit rejects.
    pub fn publish(&self, document: u32, fragment: Fragment) {
        self.context.inner.accessibility.publish(document, fragment)
    }

    /// Takes the actions assistive technology asked of `document_id`'s nodes.
    pub fn take_actions(&self, document_id: u32) -> Vec<ActionRequest> {
        self.context.inner.accessibility.take_actions(document_id)
    }
}

/// What a context simulates for development and tests (`Context::simulation`): touch with the
/// mouse, the inspector's input simulation, and another screen's size and density.
pub struct Simulation<'a> {
    pub(super) context: &'a Context,
}

impl<'a> Simulation<'a> {
    /// Whether the mouse acts as a finger.
    pub fn touch_emulation(&self) -> bool {
        self.context.inner.simulation.touch_emulation()
    }

    /// Makes the mouse act as a finger, or stops.
    pub fn set_touch_emulation(&self, enabled: bool) {
        self.context.inner.simulation.set_touch_emulation(enabled)
    }

    /// Whether the inspector's input simulation is on.
    pub fn mouse_enabled(&self) -> bool {
        self.context.inner.simulation.mouse_enabled()
    }

    /// Installs the inspector's input simulation, measured for the area it was last given.
    pub fn set_input(&self, simulation: Box<dyn InputSimulation>) {
        self.context.inner.simulation.set_input(simulation)
    }

    /// Changes the installed input simulation, if one is.
    pub fn input_mut<R>(&self, change: impl FnOnce(&mut dyn InputSimulation) -> R) -> Option<R> {
        self.context.inner.simulation.input_mut(change)
    }

    /// Reads the installed input simulation as a `T`, if it is one.
    pub fn input_as<T: 'static, R>(&self, read: impl FnOnce(&T) -> R) -> Option<R> {
        self.context.inner.simulation.input_as(read)
    }

    /// Asks this frame to paint the input simulation's bars in `viewport`.
    pub fn show_mouse(&self, viewport: Rect) {
        self.context.inner.simulation.show_mouse(viewport)
    }

    /// Measures the input simulation for a document shown in `viewport`: the height its bars
    /// take at the bottom.
    pub fn measure_mouse(&self, viewport: Rect) -> f32 {
        let scale = self.context.native_pixels_per_point() / self.context.pixels_per_point();
        let state = &self.context.inner.simulation;
        state.simulation_area.set((viewport, scale));
        let mut simulation = state.input_simulation.borrow_mut();
        let Some(simulation) = simulation.as_mut() else {
            return 0.0;
        };
        simulation.measure(viewport, scale);
        simulation.reserved()
    }

    /// The density the simulated screen asks for, if it sets one.
    pub fn pixels_per_point(&self) -> Option<f32> {
        self.context.inner.simulation.pixels_per_point()
    }

    /// Sets the density the simulated screen asks for, or none.
    pub fn set_pixels_per_point(&self, pixels_per_point: Option<f32>) {
        self.context
            .inner
            .simulation
            .set_pixels_per_point(pixels_per_point)
    }

    /// The simulated screen documents are shown on, if any.
    pub fn screen(&self) -> Option<ScreenSimulation> {
        self.context.inner.simulation.screen()
    }

    /// Shows documents on `simulation`, or on the window itself.
    pub fn set_screen(&self, simulation: Option<ScreenSimulation>) {
        self.context.inner.simulation.set_screen(simulation)
    }

    /// The simulated screen's scale the inspector set; views read the one their document is
    /// shown at, `Document::screen_scale`.
    pub fn screen_scale(&self) -> f32 {
        self.context.inner.simulation.screen_scale()
    }

    /// Sets the scale the simulated screen is shown at.
    pub fn set_screen_scale(&self, scale: f32) {
        self.context.inner.simulation.set_screen_scale(scale)
    }
}

/// How a context's frames are paced (`Context::pacing`): whether its window is seen, the
/// display's refresh interval, and when the next present and the last prepared frame are.
pub struct Pacing<'a> {
    pub(super) context: &'a Context,
}

impl<'a> Pacing<'a> {
    /// Says whether the window is seen, so the frame will be drawn.
    pub fn set_seen(&self, seen: bool) {
        self.context.inner.pacing.set_seen(seen)
    }

    /// Whether the window is seen, so the frame will be drawn.
    pub fn seen(&self) -> bool {
        self.context.inner.pacing.seen()
    }

    /// Sets the display's refresh interval, as the platform learns it.
    pub fn set_refresh_interval(&self, interval: Option<Duration>) {
        self.context.inner.pacing.set_refresh_interval(interval)
    }

    /// The display's refresh interval, if the platform knows it.
    pub fn refresh_interval(&self) -> Option<Duration> {
        self.context.inner.pacing.refresh_interval()
    }

    /// Sets when the next frame will be presented, as the platform expects.
    pub fn set_next_present(&self, at: Option<Instant>) {
        self.context.inner.pacing.set_next_present(at)
    }

    /// When the next frame will be presented, if the platform knows.
    pub fn next_present(&self) -> Option<Instant> {
        self.context.inner.pacing.next_present()
    }

    /// Notes when the last frame was prepared.
    pub fn note_prepared(&self, at: Instant) {
        self.context.inner.pacing.note_prepared(at)
    }

    /// Notes that the display showed what was last presented `at`.
    pub fn note_shown(&self, at: Instant) {
        self.context.inner.pacing.shown.set(Some(at));
    }

    /// When the display last showed something anew, where the platform says so.
    pub fn last_shown(&self) -> Option<Instant> {
        self.context.inner.pacing.shown.get()
    }

    /// When the last frame was prepared.
    pub fn last_prepared(&self) -> Option<Instant> {
        self.context.inner.pacing.last_prepared()
    }

    /// The program's own `thread` (the system's id of it) worked for the next frame, which waits for
    /// it, `longest` at one go. The window's own thread needs none of this.
    pub fn waits_for(&self, thread: i32, longest: Duration) {
        let waited_for = &self.context.inner.pacing.waited_for;
        waited_for.borrow_mut().push((thread, longest));
    }

    /// The threads `waits_for` was told of since this was last asked.
    pub fn take_waited_for(&self) -> Vec<(i32, Duration)> {
        self.context.inner.pacing.waited_for.take()
    }

    /// The threads the last frame worked on.
    pub fn frame_threads(&self) -> FrameThreads {
        self.context.inner.pacing.frame_threads.borrow().clone()
    }

    /// Says which threads the last frame worked on.
    pub fn set_frame_threads(&self, threads: FrameThreads) {
        self.context.inner.pacing.frame_threads.replace(threads);
    }
}

/// A context's windows (`Context::windows`): how its host and platform configure them, the
/// layer spaces of the host's layers, what each window reports, and what is asked of them
/// (fullscreen, close, raise, requests of one window).
pub struct Windows<'a> {
    pub(super) context: &'a Context,
}

impl<'a> Windows<'a> {
    /// Sets the layer space a host gives `window` (its area and how it maps to the host's), asking
    /// for a frame when it changes. It lets the window's escaping overlays out of its rectangle
    /// (`beui_types::LayerSpace`); in the app protocol it is the view's anchor space.
    pub fn set_layer_space(&self, window: WindowId, space: Option<LayerSpace>) {
        if self.context.inner.windows.set_layer_space(window, space) {
            self.context.request_repaint();
        }
    }

    /// Asks an escaped layer to close as a press outside it does, with its nested layers.
    /// Heard after the frame's input, and not at all if that input already asked the layer
    /// to close, so a press on a popover's trigger toggles it closed once.
    pub fn dismiss_layer(&self, id: u64) {
        self.context.inner.windows.dismiss(id);
        self.context.request_repaint();
    }

    /// Asks the platform for the main window to fill its screen, or no longer to.
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.context.inner.windows.fullscreen.set(Some(fullscreen));
    }

    /// Whether the main window fills its screen, as the platform last said.
    pub fn fullscreen(&self) -> bool {
        self.context.inner.windows.fullscreen_shown.get()
    }

    /// Says whether the main window fills its screen, asking for a frame when it changes.
    pub fn fullscreen_changed(&self, fullscreen: bool) {
        let shown = &self.context.inner.windows.fullscreen_shown;
        if shown.replace(fullscreen) != fullscreen {
            self.context.request_repaint();
        }
    }

    /// Asks the platform to close the main window.
    pub fn close(&self) {
        self.context.inner.windows.close_requested.set(true);
    }

    /// Asks the platform to raise the main window.
    pub fn raise(&self) {
        self.context.inner.windows.raise_requested.set(true);
    }

    /// Asks something of one of the program's own windows.
    pub fn request(&self, request: WindowRequest) {
        let mut requests = self.context.inner.windows.window_requests.borrow_mut();
        requests.push(request);
    }

    /// Asks for every sample of the pointer over `window` this frame, not only the last.
    pub fn want_every_sample(&self, window: WindowId) {
        let mut windows = self.context.inner.windows.every_sample.borrow_mut();
        if !windows.contains(&window) {
            windows.push(window);
        }
    }

    /// Says that a drag under way in `window` keeps its finger this frame.
    pub fn keep_finger(&self, window: WindowId) {
        self.context
            .inner
            .windows
            .finger_kept
            .borrow_mut()
            .push(window);
    }

    /// Shows `painting` in the program's window `id` this frame.
    pub(crate) fn show(
        &self,
        id: WindowId,
        size: Vec2,
        painting: &[(Rc<Display>, Vec2)],
        damage: Region,
        moved: Option<Moved>,
        spec: Option<&WindowSpec>,
        appearance: Option<&Appearance>,
    ) {
        let layers = painting
            .iter()
            .map(|(display, at)| Layer::Display(*at, Rc::clone(display)))
            .collect();
        let icon = spec.and_then(|spec| self.icon(spec.icon?));
        let mut shown = self.context.inner.windows.shown_windows.borrow_mut();
        shown.push(ShownWindow {
            id,
            size,
            layers,
            damage,
            moved,
            title: spec.and_then(|spec| spec.title.clone()),
            icon,
            notice: spec.and_then(|spec| spec.notice.clone()),
            appearance: appearance.cloned(),
        });
    }

    /// The shape of `glyph`, as the system lists a window by it.
    fn icon(&self, glyph: beui_lucide::Glyph) -> Option<Icon> {
        let mut icons = self.context.inner.windows.icons.borrow_mut();
        let drawn = icons.entry(glyph);
        drawn.or_insert_with(|| self.draw_icon(glyph)).clone()
    }

    fn draw_icon(&self, glyph: beui_lucide::Glyph) -> Option<Icon> {
        let font = FontId::icons(ICON_SIDE as f32);
        let galley = self
            .context
            .layout_at(glyph.as_str(), font, TextLayout::DEFAULT, 1.0);
        let glyph = galley.glyphs().first()?;
        let (image, at) = (glyph.image()?, glyph.offset()?);
        let mut coverage = vec![0; (ICON_SIDE * ICON_SIDE) as usize];
        let (left, top) = (at.x.round() as i64, at.y.round() as i64);
        for (index, covered) in image.pixels.iter().enumerate() {
            let index = index as u32;
            let x = left + i64::from(index % image.width);
            let y = top + i64::from(index / image.width);
            let side = 0..i64::from(ICON_SIDE);
            if side.contains(&x) && side.contains(&y) {
                coverage[(y * i64::from(ICON_SIDE) + x) as usize] = *covered;
            }
        }
        Some(Icon {
            side: ICON_SIDE,
            coverage: coverage.into(),
        })
    }

    /// Whether a host opens every window the program asks for (a space).
    pub fn opens_windows(&self) -> bool {
        self.context.inner.windows.opens_windows()
    }

    /// How the platform hosts the program's windows.
    pub fn window_hosting(&self) -> WindowHosting {
        self.context.inner.windows.window_hosting()
    }

    /// Sets how the platform hosts the program's windows.
    pub fn set_window_hosting(&self, hosting: WindowHosting) {
        self.context.inner.windows.set_window_hosting(hosting)
    }

    /// The window its host last said the keyboard went to: the one the person is in, or was last
    /// while another program has it.
    pub fn front(&self) -> WindowId {
        self.context.inner.windows.front.get()
    }

    /// Where the program opens a window to be a top-level one, beside the main one: none where the
    /// platform opens none.
    pub fn top_level(&self) -> Option<WindowPlacement> {
        self.context.inner.windows.top_level()
    }

    /// Says that the platform opens top-level windows beside the main one, each window opened at
    /// `placement`, under `WindowHosting::Placed`.
    pub fn set_top_level(&self, placement: WindowPlacement) {
        self.context
            .inner
            .windows
            .top_level
            .replace(Some(placement));
    }

    /// Whether the platform shows a main window of its own.
    pub fn shows_main(&self) -> bool {
        self.context.inner.windows.shows_main()
    }

    /// Says whether the platform shows a main window of its own.
    pub fn set_shows_main(&self, shows: bool) {
        self.context.inner.windows.set_shows_main(shows)
    }

    /// Whether the software keyboard shows in a window of its own, where the person puts it.
    pub(crate) fn keyboard_stays(&self) -> bool {
        let windows = &self.context.inner.windows;
        windows.opens_windows() && windows.keyboard_in_a_window.get()
    }

    /// Says whether the software keyboard shows in a window of its own.
    pub fn set_keyboard_in_a_window(&self, own: bool) {
        self.context.inner.windows.set_keyboard_in_a_window(own)
    }

    /// The effect the host draws under `window` (`Document::effect_slabs`), by name.
    pub fn hosted_effect(&self, window: WindowId) -> Option<&'static str> {
        self.context.inner.windows.effect(window)
    }

    /// Says which effect the host draws under `window`. A frame there that is part of any other
    /// paints as if it were part of none. What is drawn under the layers that escape the window is
    /// for its `LayerSpace` to say.
    pub fn set_hosted_effect(&self, window: WindowId, name: Option<&'static str>) {
        if self.context.inner.windows.set_effect(window, name) {
            self.context.request_repaint();
        }
    }

    pub(crate) fn hosted_effects(&self) -> be_lib_stable_hash::HashMap<WindowId, &'static str> {
        self.context.inner.windows.effects()
    }

    /// The layer space a host gave `window`, if any; views read their document's,
    /// `Document::layer_space`.
    pub fn layer_space(&self, window: WindowId) -> Option<LayerSpace> {
        self.context.inner.windows.layer_space(window)
    }

    /// The window the keyboard types into.
    pub fn keyboard_window(&self) -> WindowId {
        self.context.inner.windows.keyboard_window()
    }

    /// Says which window the pointer is in and which the keyboard types into, for this frame: a
    /// program that takes its windows' input (`Program::input`) knows, where its document, which
    /// hears none, does not. The first shows the cursor and the pointer lock asked for, the second
    /// the input method.
    pub fn direct(&self, pointer: WindowId, keyboard: WindowId) {
        let windows = &self.context.inner.windows;
        windows.pointer_window.set(Some(pointer));
        windows.keyboard_window.set(keyboard);
    }

    /// Notes what the platform reports of a window, and queues the report when it changed
    /// what is known.
    pub fn report(&self, report: WindowReport) {
        self.context.inner.windows.report(report)
    }

    /// The size `window` last reported.
    pub fn size(&self, window: WindowId) -> Option<Vec2> {
        self.context.inner.windows.size(window)
    }

    /// How far in from each side of the program's own window the platform keeps it clear, in
    /// points: the system's bars, a notch, the soft keyboard.
    pub fn safe_area(&self) -> Sides {
        self.context.inner.windows.safe_area.get()
    }

    /// Sets `safe_area`, as the platform reports it.
    pub fn set_safe_area(&self, area: Sides) {
        self.context.inner.windows.safe_area.set(area)
    }

    /// How much higher the room the safe area leaves, or the program's own window, would be without
    /// the platform's soft keyboard, in points: 0 while none is up.
    pub fn keyboard_takes(&self) -> f32 {
        self.context.inner.windows.keyboard_takes.get()
    }

    /// Sets `keyboard_takes`, as the platform reports it.
    pub fn set_keyboard_takes(&self, height: f32) {
        self.context.inner.windows.keyboard_takes.set(height)
    }

    /// How far in from each side its platform keeps `window`, another than the program's own, clear.
    pub(crate) fn covered(&self, window: WindowId) -> Sides {
        self.context.inner.windows.covered(window)
    }

    /// Shows the program in its own window `rect`: what the safe area leaves of it, which
    /// `insets_beside` measures from.
    pub(crate) fn show_in(&self, rect: Rect) -> Rect {
        let clear = self.safe_area().inside(rect);
        self.context.inner.windows.cleared.set((rect, clear));
        clear
    }

    /// What the window keeps clear beside `rect`: on each side of it that lies at the edge of
    /// what `show_in` left.
    pub(crate) fn insets_beside(&self, rect: Rect) -> Sides {
        let (window, clear) = self.context.inner.windows.cleared.get();
        let beside = |at: f32, clear: f32, window: f32| match at == clear {
            true => (window - clear).abs(),
            false => 0.0,
        };
        Sides::new(
            beside(rect.left(), clear.left(), window.left()),
            beside(rect.top(), clear.top(), window.top()),
            beside(rect.right(), clear.right(), window.right()),
            beside(rect.bottom(), clear.bottom(), window.bottom()),
        )
    }

    /// Where the host last placed `window`.
    pub fn placement(&self, window: WindowId) -> Option<HostPlacement> {
        self.context.inner.windows.placement(window)
    }

    /// Says what `window` opens with, before its platform reports it: it is laid out and painted
    /// so from its first frame, and a report that repeats it changes nothing.
    pub fn expect(&self, window: WindowId, opening: WindowOpening) {
        self.context.inner.windows.expect(window, opening);
    }

    pub(crate) fn forget(&self, window: WindowId) {
        self.context.inner.windows.forget(window);
    }

    /// The pixels per point `window` is laid out at, where they are known to be its own.
    pub fn pixels_per_point(&self, window: WindowId) -> Option<f32> {
        self.context.inner.windows.known_scale(window)
    }

    /// Where `window` lies on the screen, as it last reported.
    pub fn origin(&self, window: WindowId) -> Option<Pos2> {
        self.context.inner.windows.origin(window)
    }

    /// Where `pos` of `from` is in `to`'s points: through the host the layers of both leave for
    /// (`set_layer_space`), else through where both lie on the screen. `None` where neither says.
    ///
    /// Origins are in the desktop's points, which are a window's own whatever its display's
    /// `pixels_per_point`: two windows on displays of different scales differ by their origins
    /// alone.
    pub fn point(&self, pos: Pos2, from: WindowId, to: WindowId) -> Option<Pos2> {
        if from == to {
            return Some(pos);
        }
        let hosted = || {
            let to = self.layer_space(to)?.to_host;
            Some(to.inverse_point(self.layer_space(from)?.to_host.point(pos)))
        };
        hosted().or_else(|| Some(pos + (self.origin(from)? - self.origin(to)?)))
    }

    /// The window an escaped layer is shown in, and how its points map to that window's host.
    pub fn layer_target(&self, id: u64) -> Option<(WindowId, HostTransform)> {
        self.context.inner.windows.layer_target(id)
    }
}

/// The cursor of the window the pointer is in (`Context::cursor`), and whether the pointer is
/// locked to it.
pub struct Cursor<'a> {
    pub(super) context: &'a Context,
}

impl Cursor<'_> {
    /// Shows `icon` as the cursor.
    pub fn set_icon(&self, icon: CursorIcon) {
        self.context
            .inner
            .windows
            .window
            .borrow_mut()
            .requests
            .cursor = icon;
    }

    pub(crate) fn icon(&self) -> CursorIcon {
        self.context.inner.windows.window.borrow().requests.cursor
    }

    /// Shows `image` as the cursor in place of its icon, as a program's own cursor shows over
    /// its window; `None` shows the icon.
    pub fn set_image(&self, image: Option<beui_types::CursorImage>) {
        self.context.inner.windows.window.borrow_mut().cursor_image =
            image.as_ref().map(Into::into);
    }

    /// Locks the pointer where it is, its motion alone reported, or lets it go; asks for a frame
    /// when that changes.
    pub fn set_locked(&self, locked: bool) {
        if self.locked() != locked {
            let mut window = self.context.inner.windows.window.borrow_mut();
            window.requests.pointer_locked = locked;
            self.context.request_repaint();
        }
    }

    pub(crate) fn locked(&self) -> bool {
        self.context
            .inner
            .windows
            .window
            .borrow()
            .requests
            .pointer_locked
    }
}

/// The typing the window with the keyboard takes (`Context::text_input`).
pub struct TextInput<'a> {
    pub(super) context: &'a Context,
}

impl TextInput<'_> {
    /// Says where text is composed, for an input method to show beside it; none while nothing
    /// takes text.
    pub fn set_ime_area(&self, area: Option<ImeArea>) {
        self.context.inner.windows.window.borrow_mut().requests.ime = area;
    }

    pub(crate) fn ime_area(&self) -> Option<ImeArea> {
        self.context
            .inner
            .windows
            .window
            .borrow()
            .requests
            .ime
            .clone()
    }

    /// Asks this frame for the keyboard's input though nothing takes text.
    pub fn want_keyboard(&self) {
        let mut window = self.context.inner.windows.window.borrow_mut();
        window.requests.wants_keyboard = true;
    }
}

/// What a driver asks of a context's program (`Context::drive`). The holds it sets (hurried,
/// presents late, held) are honoured only while automated.
pub struct Drive<'a> {
    pub(super) context: &'a Context,
}

impl Drive<'_> {
    /// Says whether the program's input comes from a driver, not a person.
    pub fn set_automated(&self, automated: bool) {
        self.context.inner.drive.automated.set(automated);
    }

    /// Whether the program's input comes from a driver, not a person.
    pub fn automated(&self) -> bool {
        self.context.inner.drive.automated.get()
    }

    /// Says whether each frame keeps the overflows layout finds for a driver to read.
    pub fn set_overflows_wanted(&self, wanted: bool) {
        self.context.inner.drive.overflows_wanted.set(wanted);
    }

    /// Whether each frame keeps the overflows layout finds for a driver to read.
    pub fn overflows_wanted(&self) -> bool {
        self.context.inner.drive.overflows_wanted.get()
    }

    /// Says whether frames come as fast as they settle rather than at the display's pace
    /// (`drive hurry`).
    pub fn set_hurried(&self, hurried: bool) {
        self.context.inner.drive.unhurried.set(!hurried);
    }

    /// Says whether a driver waits, in the next frame, for the program to be done (`waits`).
    pub fn set_waits(&self, waits: bool) {
        self.context.inner.drive.waits.set(waits);
    }

    /// Whether a driver waits for the program: for `Program::busy` to name nothing, or for what
    /// it says of its server. Only then does a program need to find out what only a driver asks.
    pub fn waits(&self) -> bool {
        self.context.inner.drive.waits.get()
    }

    /// Holds the program's storage, or releases it (`drive store hold`, `store now`): a fault a
    /// test injects, as a slow disk would hold what the program saves.
    pub fn set_store_held(&self, held: bool) {
        self.context.inner.drive.store_held.set(held);
    }

    /// Whether a driver holds the program's storage (`set_store_held`).
    pub fn store_held(&self) -> bool {
        self.context.inner.drive.store_held.get()
    }

    /// Holds what the program reads of the clipboard, or releases it (`drive pastes hold`,
    /// `pastes now`): a fault a test injects, as a platform slow to read its clipboard would.
    pub fn set_pastes_held(&self, held: bool) {
        self.context.inner.drive.pastes_held.set(held);
    }

    /// Whether a driver holds what the program reads of the clipboard (`set_pastes_held`).
    pub fn pastes_held(&self) -> bool {
        self.context.inner.drive.pastes_held.get()
    }

    /// Whether frames come as fast as they settle: automated and not asked otherwise.
    pub fn hurried(&self) -> bool {
        self.automated() && !self.context.inner.drive.unhurried.get()
    }

    /// Has the program take in what it hears from programs of its own (be-host's apps) only
    /// at the start of the next frame, so a frame is drawn between an app's layout and its
    /// present (`drive present late`).
    pub fn set_presents_late(&self, late: bool) {
        self.context.inner.drive.presents_late.set(late);
    }

    /// Whether the program takes in its own programs' presents a frame late, while automated.
    pub fn presents_late(&self) -> bool {
        self.automated() && self.context.inner.drive.presents_late.get()
    }

    /// Has the program hold back everything one of its own programs sends it (a be-host app,
    /// by its id) until this is cleared, as though that program were slow to answer
    /// (`drive hold`): a test's way to make what it sends arrive late.
    pub fn set_held(&self, held: Option<String>) {
        *self.context.inner.drive.held.borrow_mut() = held;
    }

    /// The program of its own whose messages are held back, while automated.
    pub fn held(&self) -> Option<String> {
        match self.automated() {
            true => self.context.inner.drive.held.borrow().clone(),
            false => None,
        }
    }

    /// Asks the next frame for each document's component tree, with internals or without.
    pub fn request_comps(&self, internals: bool) {
        self.context.inner.drive.comps_query.set(Some(internals));
        self.context.inner.drive.comps_answers.borrow_mut().clear();
        self.context.request_repaint();
    }

    /// Asks the next frame what `pos` hits.
    pub fn request_hit(&self, pos: Pos2) {
        self.context.inner.drive.hit_query.set(Some(pos));
        self.context.inner.drive.hit_answers.borrow_mut().clear();
        self.context.request_repaint();
    }
}

/// The actions a context publishes to its host and is asked to run (`Context::actions`).
pub struct Actions<'a> {
    pub(super) context: &'a Context,
}

impl Actions<'_> {
    /// Publishes `group` to the host with this frame.
    pub fn publish(&self, group: ActionGroup) {
        self.context
            .inner
            .actions
            .published
            .borrow_mut()
            .push(group);
    }

    /// Keeps `document`'s groups (`Document::actions`) as they changed, from frame to frame.
    pub(crate) fn set_document(&self, document: u32, groups: &[ActionGroup]) {
        let state = &self.context.inner.actions;
        let mut held = state.documents.borrow_mut();
        match held.iter_mut().find(|(id, _)| *id == document) {
            Some((_, kept)) => groups.clone_into(kept),
            None => held.push((document, groups.to_vec())),
        }
        state.version.set(state.version.get() + 1);
    }

    /// Forgets `document`'s groups, as it goes.
    pub(crate) fn forget_document(&self, document: u32) {
        let state = &self.context.inner.actions;
        let mut held = state.documents.borrow_mut();
        let before = held.len();
        held.retain(|(id, _)| *id != document);
        if held.len() != before {
            state.version.set(state.version.get() + 1);
            self.context.request_repaint();
        }
    }

    /// How often any document's groups changed: a host reads `every_document_action` again
    /// when this moves.
    pub fn version(&self) -> u64 {
        self.context.inner.actions.version.get()
    }

    /// Every document's groups, as each last published them.
    pub fn every_document_action(&self) -> Vec<ActionGroup> {
        self.context
            .inner
            .actions
            .documents
            .borrow()
            .iter()
            .flat_map(|(_, groups)| groups.iter().cloned())
            .collect()
    }

    /// Asks the next frame to run the action `id` where the focus is.
    pub fn request(&self, id: String) {
        self.context
            .inner
            .actions
            .requests
            .borrow_mut()
            .push((None, id));
        self.context.request_repaint();
    }

    /// Asks the next frame to run the action `id` in `window`.
    pub fn request_in(&self, window: WindowId, id: String) {
        self.context
            .inner
            .actions
            .requests
            .borrow_mut()
            .push((Some(window), id));
        self.context.request_repaint();
    }

    /// The actions asked to run and not run yet, each with the window it names.
    pub fn pending(&self) -> Vec<(Option<WindowId>, String)> {
        self.context.inner.actions.requests.borrow().clone()
    }

    /// Notes that the action `id` ran, so it is no longer asked for.
    pub fn ran(&self, id: &str) {
        self.context
            .inner
            .actions
            .requests
            .borrow_mut()
            .retain(|(_, requested)| requested != id);
    }
}
