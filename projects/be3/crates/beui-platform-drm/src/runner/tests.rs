use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt as _;

use super::*;

mod a_display_failing_after_it_was_set_up_again_stays_dark_until_plugged_in_again;
mod a_display_plugged_in_shows_its_window_and_one_unplugged_gives_the_others_their_place;
mod a_display_switched_to_another_mode_shows_its_window_at_that_size;
mod a_frame_is_shown_only_where_something_changed;
mod a_key_held_as_another_terminal_takes_the_displays_is_let_go_once_they_are_back;
mod a_keyboard_layout_switched_to_is_still_typed_with_after_another_terminal;
mod a_monitor_whose_twin_is_plugged_in_is_set_up_again_under_its_own_name;
mod a_mouse_button_held_as_another_terminal_takes_the_displays_is_let_go;
mod a_pen_leaves_the_pointer_drawn_on_e_paper_where_it_was;
mod a_press_gives_the_keyboard_to_the_window_of_its_display;
mod a_program_that_exits_or_panics_lets_go_of_the_displays;
mod a_screen_that_cannot_be_turned_off_is_tried_again;
mod a_session_with_no_display_runs_on_and_first_shows_what_it_last_ran;
mod a_slow_display_holds_back_no_other;
mod a_switch_or_an_unplug_with_a_frame_on_its_way_shows_the_next;
mod a_zoom_scales_every_display_over_its_own_scale;
mod an_e_paper_session_rests_while_another_terminal_has_it;
mod another_terminal_takes_the_displays_and_gives_them_back;
mod screens_turned_off_before_another_terminal_had_them_come_back_on;
mod screens_turned_off_go_dark_and_first_show_what_was_last_run;

use be_lib_dmabuf::testing::memfd_dmabuf;
use be_lib_stable_hash::HashMap;
use be_lib_ui_types::{DisplayMode, DisplaySetup};
use be_lib_window_system::app::{AccessibilityRequest, AppWindow, Frame, Lifecycle};
use be_lib_window_system::platform::Changed;
use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::allocator::{Buffer as _, Fourcc};
use smithay::backend::renderer::sync::SyncPoint;

use crate::hardware::{Lit, Plugged};
use crate::modes::Candidate;
use crate::screen::Damage;
use crate::swapchain::Swapchain;

const RED: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

/// Far longer than anything a test waits for takes.
const PATIENCE: Duration = Duration::from_secs(60);

/// What the card and its displays did, and are to do.
#[derive(Default)]
struct Desk {
    plugged: Vec<Plugged>,
    /// The displays queued a frame that has not flipped yet, by name.
    flipping: Vec<(String, crtc::Handle)>,
    /// The display whose frames stay on their way.
    slow: Option<String>,
    /// The display that takes no frame.
    broken: Option<String>,
    /// The display that can be neither turned off nor switched to another mode.
    stuck: Option<String>,
    /// How often each display was set up, by name.
    lit: Vec<String>,
    /// What each display lights up with, by its connector's name: the pixel at its far corner,
    /// or nothing while it is dark.
    shown: Vec<(String, Option<[u8; 4]>)>,
    /// Every frame flipped to, in order.
    frames: Vec<(String, [u8; 4])>,
    away: bool,
}

impl Desk {
    fn show(&mut self, name: &str, pixel: Option<[u8; 4]>) {
        self.shown.retain(|(shown, _)| shown != name);
        self.shown.push((name.to_owned(), pixel));
    }
}

struct Bench(Rc<RefCell<Desk>>);

impl Hardware for Bench {
    fn plugged(&self) -> Vec<Plugged> {
        self.0.borrow().plugged.clone()
    }

    fn light(
        &mut self,
        plugged: &Plugged,
        mode: usize,
        taken: &[crtc::Handle],
        _gpu: &Gpu,
    ) -> Result<Lit, String> {
        let crtc = (1..)
            .filter_map(smithay::reexports::drm::control::from_u32)
            .find(|crtc| !taken.contains(crtc))
            .expect("a display controller is free");
        self.0.borrow_mut().lit.push(plugged.name.clone());
        Ok(Lit {
            crtc,
            swapchain: Box::new(Buffers {
                desk: Rc::clone(&self.0),
                name: plugged.name.clone(),
                crtc,
                buffers: buffers_of(plugged.modes[mode].mode),
                modes: plugged
                    .modes
                    .iter()
                    .map(|candidate| candidate.mode)
                    .collect(),
            }),
            fencing: false,
        })
    }

    fn leave(&mut self) {
        self.0.borrow_mut().away = true;
    }

    fn take_back(&mut self) -> Vec<String> {
        self.0.borrow_mut().away = false;
        Vec::new()
    }

    fn change_terminal(&mut self, _terminal: i32) -> Result<(), String> {
        Ok(())
    }
}

fn buffers_of(mode: DisplayMode) -> [Dmabuf; 2] {
    let DisplayMode { width, height, .. } = mode;
    [(); 2].map(|()| {
        let pixels = vec![0; (width * height * 4) as usize];
        memfd_dmabuf(width, height, Fourcc::Xrgb8888, &pixels)
    })
}

/// A display's buffers, which it shows until it is unplugged.
struct Buffers {
    desk: Rc<RefCell<Desk>>,
    name: String,
    crtc: crtc::Handle,
    /// The one drawn into next first.
    buffers: [Dmabuf; 2],
    modes: Vec<DisplayMode>,
}

impl Drop for Buffers {
    fn drop(&mut self) {
        let mut desk = self.desk.borrow_mut();
        desk.shown.retain(|(shown, _)| *shown != self.name);
    }
}

impl Swapchain for Buffers {
    fn use_mode(&mut self, mode: usize) -> Result<(), String> {
        if self.desk.borrow().stuck.as_ref() == Some(&self.name) {
            return Err("the display keeps its mode".to_owned());
        }
        self.buffers = buffers_of(self.modes[mode]);
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        let mut desk = self.desk.borrow_mut();
        if desk.stuck.as_ref() == Some(&self.name) {
            return Err("the display stays on".to_owned());
        }
        desk.show(&self.name, None);
        Ok(())
    }

    fn frame_submitted(&mut self) {}

    fn next_buffer(&mut self) -> Result<Dmabuf, String> {
        Ok(self.buffers[0].clone())
    }

    fn queue_buffer(&mut self, _sync: Option<SyncPoint>, _damage: Damage) -> Result<(), String> {
        if self.desk.borrow().broken.as_ref() == Some(&self.name) {
            return Err("the display takes no frame".to_owned());
        }
        let buffer = &self.buffers[0];
        let size = buffer.size();
        let fd: OwnedFd = buffer
            .handles()
            .next()
            .expect("the buffer has a plane")
            .try_clone_to_owned()
            .expect("its file is duplicated");
        let mut pixel = [0; 4];
        std::fs::File::from(fd)
            .read_exact_at(&mut pixel, (size.w * size.h * 4 - 4) as u64)
            .expect("its last pixel is read");
        // It has no alpha.
        pixel[3] = 255;
        self.buffers.swap(0, 1);
        let mut desk = self.desk.borrow_mut();
        assert!(
            !desk.away,
            "nothing is shown while another terminal has the displays"
        );
        desk.show(&self.name, Some(pixel));
        desk.frames.push((self.name.clone(), pixel));
        desk.flipping.push((self.name.clone(), self.crtc));
        Ok(())
    }
}

/// What the program is asked to do, and heard.
#[derive(Default)]
struct Asked {
    /// What fills the main window, and each other.
    color: [u8; 4],
    further: [u8; 4],
    /// Opens a window on every display further than the first, as be-host does.
    displays: Option<Displays>,
    waker: Option<Waker>,
    frames: usize,
    /// The window with the keyboard.
    focused: Vec<WindowId>,
    heard: Vec<(WindowId, Input)>,
    exits: bool,
    panics: bool,
}

/// A program that fills each of its windows with the one colour asked of it.
struct Filling {
    asked: Rc<RefCell<Asked>>,
    windows: Vec<AppWindow>,
    sizes: HashMap<WindowId, (u32, u32)>,
    drawn: Vec<(WindowId, (u32, u32), [u8; 4])>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pictures: Rc<RefCell<Pictures>>,
}

impl Filling {
    fn wanted(&self) -> Vec<(WindowId, (u32, u32), [u8; 4])> {
        let color = |window: WindowId| match window.is_main() {
            true => self.asked.borrow().color,
            false => self.asked.borrow().further,
        };
        self.windows
            .iter()
            .filter_map(|window| Some((window.id, *self.sizes.get(&window.id)?, color(window.id))))
            .collect()
    }
}

impl App for Filling {
    fn app_id(&self) -> Option<String> {
        None
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let mut setup = Setup::new(platform.waker().ok_or("no waker")?);
        platform.provide(&mut setup);
        let mut asked = self.asked.borrow_mut();
        asked.displays = setup.get::<Displays>().cloned();
        asked.waker = Some(setup.waker);
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, event: Event) {
        let mut asked = self.asked.borrow_mut();
        match event {
            Event::Input { window, input, .. } => asked.heard.push((window, input)),
            Event::Window(WindowReport::Focused { window, focused }) => {
                asked.focused.retain(|focused| *focused != window);
                asked.focused.extend(focused.then_some(window));
            }
            _ => {}
        }
    }

    fn has_events(&self) -> bool {
        self.windows.iter().any(|window| window.reports.pending())
    }

    fn frame(&mut self, _platform: &mut dyn PlatformHandle, _area: SafeArea) -> Option<Frame> {
        let displays = {
            let mut asked = self.asked.borrow_mut();
            asked.frames += 1;
            assert!(!asked.panics, "the program was told to panic");
            if asked.exits {
                return None;
            }
            asked.displays.clone().expect("it was resumed")
        };
        let further: Vec<_> = displays.displays().into_iter().skip(1).collect();
        self.windows.retain(|window| {
            window.id.is_main()
                || further
                    .iter()
                    .any(|display| window.placement == displays.placement(&display.id))
        });
        for display in further {
            let placement = displays.placement(&display.id);
            if !self.windows.iter().any(|open| open.placement == placement) {
                let id = WindowId::next();
                self.windows
                    .push(AppWindow::new(id, placement, display.size));
            }
        }
        for window in &self.windows {
            if let Some(size) = window.reports.take_size() {
                self.sizes.insert(window.id, size);
            }
            window.reports.take_scale();
            window.reports.take_origin();
            window.reports.take_fullscreen();
        }
        Some(Frame {
            pending: self.wanted() != self.drawn,
            deferred: false,
            repaint: false,
            repaint_after: Duration::MAX,
            animating: false,
            unpaced: false,
        })
    }

    fn present(&mut self) -> bool {
        let wanted = self.wanted();
        let before = std::mem::replace(&mut self.drawn, wanted);
        for drawn in &self.drawn {
            if before.contains(drawn) {
                continue;
            }
            let (window, (width, height), color) = drawn;
            let texture = fill(&self.device, &self.queue, (*width, *height), *color);
            self.pictures
                .borrow_mut()
                .drew(*window, &texture, Changed::Everything);
        }
        false
    }

    fn lifecycle(&mut self, _change: Lifecycle) {}

    fn close_requested(&mut self) -> bool {
        false
    }

    fn accessibility(&mut self, _request: AccessibilityRequest) {}

    fn refresh_interval(&self) -> Option<Duration> {
        None
    }

    fn exit(&mut self) {}

    fn exited(&self) -> bool {
        self.asked.borrow().exits
    }

    fn outcome(&mut self) -> Result<(), String> {
        Ok(())
    }
}

fn fill(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    (width, height): (u32, u32),
    color: [u8; 4],
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a window's picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        &color.repeat((width * height) as usize),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    texture
}

/// A display named `name`, whose picture is `width` by 24 pixels, as `connector`.
fn display(connector: u32, name: &str, width: u32) -> Plugged {
    Plugged {
        connector: smithay::reexports::drm::control::from_u32(connector).expect("a connector"),
        name: name.to_owned(),
        identity: None,
        modes: vec![Candidate {
            mode: DisplayMode {
                width,
                height: 24,
                refresh_millihertz: 1_000_000,
            },
            preferred: true,
            interlaced: false,
        }],
        millimetres: None,
        held: false,
    }
}

/// The session on displays of a test's own, driven as its event loop drives it.
struct Rig {
    session: Session,
    event_loop: EventLoop<'static, Session>,
    desk: Rc<RefCell<Desk>>,
    asked: Rc<RefCell<Asked>>,
}

impl Rig {
    /// The session on `plugged`, its main window filled with red.
    fn new(plugged: Vec<Plugged>) -> Self {
        Self::on(plugged, None)
    }

    /// The same on e-paper, when there is a `panel`.
    fn on(plugged: Vec<Plugged>, panel: Option<Panel>) -> Self {
        let (device, queue) =
            be_lib_dmabuf::testing::vulkan_device(beui_renderer_wgpu::present::open_vulkan_device);
        let desk = Rc::new(RefCell::new(Desk {
            plugged,
            ..Desk::default()
        }));
        let asked = Rc::new(RefCell::new(Asked {
            color: RED,
            further: GREEN,
            ..Asked::default()
        }));
        let pictures = Rc::<RefCell<Pictures>>::default();
        let app = Filling {
            asked: Rc::clone(&asked),
            windows: vec![AppWindow::new(
                WindowId::MAIN,
                WindowPlacement::AtPointer,
                vec2(32.0, 24.0),
            )],
            sizes: HashMap::default(),
            drawn: Vec::new(),
            device: device.clone(),
            queue: queue.clone(),
            pictures: Rc::clone(&pictures),
        };
        let event_loop = EventLoop::try_new().expect("an event loop");
        let session = Session::new(
            &event_loop,
            Box::new(app),
            Box::new(Bench(Rc::clone(&desk))),
            panel,
            Gpu::new(device, queue, FORMAT),
            Lost::default(),
            pictures,
        )
        .expect("the session starts");
        Self {
            session,
            event_loop,
            desk,
            asked,
        }
    }

    /// Flips to the frames queued but on the slow display, and says whether there were any.
    fn flip(&mut self) -> bool {
        let flipping = {
            let desk = &mut *self.desk.borrow_mut();
            let (held, flipping) = std::mem::take(&mut desk.flipping)
                .into_iter()
                .partition(|(name, _)| desk.slow.as_ref() == Some(name));
            desk.flipping = held;
            flipping
        };
        for (_, crtc) in &flipping {
            self.session.flipped(*crtc, None);
        }
        !flipping.is_empty()
    }

    /// Runs the session until `done`, each frame it shows flipping at once but on the slow
    /// display. One that never is fails.
    fn run_until(&mut self, done: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        loop {
            self.session.idle();
            let flipped = self.flip();
            if done(self) {
                return;
            }
            let left = PATIENCE
                .checked_sub(began.elapsed())
                .expect("the session gets there");
            // A flip lets the next frame run at once.
            let wait = if flipped { Duration::ZERO } else { left };
            self.event_loop
                .dispatch(wait, &mut self.session)
                .expect("the event loop runs");
        }
    }

    /// Runs the session until its displays show `shown`, by their names.
    fn shows(&mut self, shown: &[(&str, Option<[u8; 4]>)]) {
        self.run_until(|rig| {
            let desk = rig.desk.borrow();
            shown.iter().all(|(name, pixel)| {
                let at = |(shown, _): &&(String, _)| shown == name;
                desk.shown.iter().find(at).map(|(_, pixel)| *pixel) == Some(*pixel)
            })
        });
    }

    /// Has the program fill its main window with `color` and run a frame.
    fn fill(&mut self, color: [u8; 4]) {
        let frames = {
            let mut asked = self.asked.borrow_mut();
            asked.color = color;
            asked.waker.as_ref().expect("it was resumed").wake();
            asked.frames
        };
        self.run_until(|rig| rig.asked.borrow().frames > frames);
    }

    fn plug(&mut self, plugged: Vec<Plugged>) {
        self.desk.borrow_mut().plugged = plugged;
        self.session.replugged();
    }

    /// The frames each display was shown since the last call.
    fn frames(&self) -> Vec<(String, [u8; 4])> {
        std::mem::take(&mut self.desk.borrow_mut().frames)
    }

    /// The window on each display, by the display's id.
    fn matched(&self) -> Vec<(String, Option<WindowId>)> {
        let outputs = self.session.outputs.borrow();
        let matched = outputs
            .desktops()
            .map(|output| (output.id().to_owned(), outputs.window_on(output.id())));
        matched.collect()
    }
}
