use be_lib_stable_hash::HashMap;
use std::os::fd::OwnedFd;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use smithay::backend::allocator::dmabuf::WeakDmabuf;
use smithay::backend::renderer::sync::{Fence, Interrupted, SyncPoint};
use smithay::reexports::drm::control::crtc;

use super::screen::{Damage, Frame, Screen};
use be_lib_dmabuf::Usage;

use crate::density::natural_scale;
use crate::display::{DisplayConfig, DisplayMode, DisplayUse, Monitor, chosen_scale};
use crate::gpu::{Gpu, Submitted};
use crate::hardware::{Hardware, Lit, Plugged};
use crate::modes::{choose, default_mode, listed, monitor_id, monitor_name, preferred_mode};
use crate::pacing::{Lane, refresh_interval};
use crate::pointing;
use crate::rotation::Rotation;

enum State {
    Idle,
    Drawing(Option<OwnedFd>),
    Flipping,
}

pub struct Output {
    pub plugged: Plugged,
    lit: Lit,
    pub screen: Screen,
    pub used: DisplayUse,
    targets: HashMap<WeakDmabuf, wgpu::Texture>,
    /// Which of the modes it is plugged in with it shows.
    chosen: usize,
    id: String,
    name: String,
    state: State,
    damage: Damage,
    generation: u64,
    frame: u64,
    failure: Option<String>,
    stalled: bool,
    blanked: bool,
    off: bool,
    dark: bool,
    darken_failed: bool,
    fresh: bool,
}

fn size_of(plugged: &Plugged, mode: usize) -> (u32, u32) {
    let mode = plugged.modes[mode].mode;
    (mode.width, mode.height)
}

#[derive(Debug)]
struct SyncFile(OwnedFd);

pub fn wait_for(fence: &OwnedFd) -> Result<(), Interrupted> {
    let mut polled = [PollFd::new(fence, PollFlags::IN)];
    loop {
        match poll(&mut polled, None) {
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return Err(Interrupted),
        }
    }
}

impl Fence for SyncFile {
    fn is_signaled(&self) -> bool {
        let mut polled = [PollFd::new(&self.0, PollFlags::IN)];
        let zero = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        matches!(poll(&mut polled, Some(&zero)), Ok(count) if count > 0)
    }

    fn wait(&self) -> Result<(), Interrupted> {
        wait_for(&self.0)
    }

    fn is_exportable(&self) -> bool {
        true
    }

    fn export(&self) -> Option<OwnedFd> {
        self.0.try_clone().ok()
    }
}

impl Output {
    pub fn new(
        hardware: &mut dyn Hardware,
        gpu: &Gpu,
        plugged: Plugged,
        beside: &[Self],
        config: &DisplayConfig,
        zoom: f32,
        generation: u64,
    ) -> Result<Self, String> {
        let taken: Vec<_> = beside.iter().map(Self::id).collect();
        let id = monitor_id(plugged.identity.as_ref(), &plugged.name, &taken);
        let setup = config.display(&id);
        let chosen = choose(&plugged.modes, setup.mode).ok_or("the connector has no modes")?;
        let lit = hardware.light(
            &plugged,
            chosen,
            &beside.iter().map(Self::crtc).collect::<Vec<_>>(),
            gpu,
        )?;
        let name = monitor_name(plugged.identity.as_ref(), &plugged.name);
        let mut output = Self {
            screen: Screen::new(size_of(&plugged, chosen), setup.rotation),
            plugged,
            lit,
            used: DisplayUse::Desktop,
            targets: HashMap::default(),
            chosen,
            id,
            name,
            state: State::Idle,
            damage: None,
            generation,
            frame: 0,
            failure: None,
            stalled: false,
            blanked: false,
            off: false,
            dark: false,
            darken_failed: false,
            fresh: false,
        };
        output.screen.scale =
            zoom * chosen_scale(&setup).unwrap_or_else(|| output.default_scale(chosen));
        Ok(output)
    }

    pub fn crtc(&self) -> crtc::Handle {
        self.lit.crtc
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn pointed(&self) -> pointing::Screen {
        pointing::Screen {
            id: self.id.clone(),
            connector: self.plugged.name.clone(),
            size: self.plugged.millimetres,
            rect: self.screen.rect,
            rotation: self.screen.rotation(),
        }
    }

    pub fn monitor(&self) -> Monitor {
        let default = default_mode(&self.plugged.modes).unwrap_or(self.chosen);
        let preferred = preferred_mode(&self.plugged.modes).unwrap_or(default);
        Monitor {
            id: self.id.clone(),
            name: self.name.clone(),
            connector: self.plugged.name.clone(),
            modes: listed(&self.plugged.modes),
            default: self.plugged.modes[default].mode,
            preferred: self.plugged.modes[preferred].mode,
            current: self.plugged.modes[self.chosen].mode,
            rotation: self.screen.rotation(),
            default_scale: self.default_scale(self.chosen),
        }
    }

    fn default_scale(&self, chosen: usize) -> f32 {
        natural_scale(
            size_of(&self.plugged, chosen),
            self.plugged.millimetres,
            self.plugged.held,
        )
    }

    pub fn drawing(&self) -> bool {
        matches!(self.state, State::Drawing(_))
    }

    pub fn configure(
        &mut self,
        wanted: Option<DisplayMode>,
        rotation: Rotation,
        scale: Option<f32>,
        zoom: f32,
    ) -> bool {
        let Some(chosen) = choose(&self.plugged.modes, wanted) else {
            return false;
        };
        let scale = zoom * scale.unwrap_or_else(|| self.default_scale(chosen));
        if self.drawing() {
            return false;
        }
        if chosen == self.chosen && rotation == self.screen.rotation() {
            let rescaled = scale != self.screen.scale;
            if rescaled {
                self.screen.scale = scale;
                self.screen.invalidate();
            }
            return rescaled;
        }
        if chosen != self.chosen {
            if let Err(error) = self.lit.swapchain.use_mode(chosen) {
                eprintln!(
                    "beui: {} could not switch to {:?}: {error}",
                    self.plugged.name, self.plugged.modes[chosen].mode
                );
                return false;
            }
            self.chosen = chosen;
            self.targets.clear();
        }
        let rect = self.screen.rect;
        self.screen = Screen::new(size_of(&self.plugged, chosen), rotation);
        self.screen.rect = rect;
        self.screen.scale = scale;
        true
    }

    pub fn wants_frame(&self) -> bool {
        !self.unlit() && !self.stalled && matches!(self.state, State::Idle) && self.screen.dirty()
    }

    pub fn shows(&self) -> Option<&str> {
        match &self.used {
            DisplayUse::Desktop => Some(&self.id),
            DisplayUse::Mirror(source) => Some(source),
            DisplayUse::Off => None,
        }
    }

    pub fn on_desktop(&self) -> bool {
        self.used == DisplayUse::Desktop
    }

    pub fn set_used(&mut self, used: DisplayUse) {
        let was = self.unlit();
        self.off = used == DisplayUse::Off;
        self.used = used;
        self.follow_lit(was);
    }

    pub fn set_blanked(&mut self, blanked: bool) {
        let was = self.unlit();
        self.blanked = blanked;
        self.follow_lit(was);
    }

    fn unlit(&self) -> bool {
        self.blanked || self.off
    }

    fn follow_lit(&mut self, was: bool) {
        let unlit = self.unlit();
        if unlit == was {
            return;
        }
        if unlit {
            self.darken();
        } else {
            self.dark = false;
            self.darken_failed = false;
            self.screen.invalidate();
        }
    }

    pub fn lit_while_blanked(&self) -> bool {
        self.unlit() && !self.dark
    }

    pub fn darken(&mut self) {
        if !self.unlit() || self.dark || !matches!(self.state, State::Idle) {
            return;
        }
        match self.lit.swapchain.clear() {
            Ok(()) => self.dark = true,
            Err(error) if !self.darken_failed => {
                self.darken_failed = true;
                eprintln!(
                    "beui: {} could not be turned off, so it is tried again: {error}",
                    self.plugged.name
                );
            }
            Err(_) => {}
        }
    }

    pub fn fail(&mut self, error: impl std::fmt::Display) {
        if self.failure.is_none() {
            self.failure = Some(format!(
                "{} could not show a frame: {error}",
                self.plugged.name
            ));
        }
    }

    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }

    pub fn stall(&mut self) {
        self.stalled = true;
    }

    pub fn flipped(&mut self) -> bool {
        self.lit.swapchain.frame_submitted();
        if !matches!(self.state, State::Flipping) {
            return false;
        }
        self.state = State::Idle;
        self.fresh = true;
        self.darken();
        true
    }

    pub fn refresh(&self) -> std::time::Duration {
        refresh_interval(self.plugged.modes[self.chosen].mode.refresh_millihertz)
    }

    pub fn lane(&self) -> Option<Lane> {
        if self.unlit() || self.stalled {
            return None;
        }
        Some(Lane {
            busy: !matches!(self.state, State::Idle),
            flipped: self.fresh,
            refresh: self.refresh(),
        })
    }

    pub fn framed(&mut self) {
        self.fresh = false;
    }

    pub fn take_fence(&mut self) -> Option<(u64, u64, OwnedFd)> {
        match &mut self.state {
            State::Drawing(fence) => Some((self.generation, self.frame, fence.take()?)),
            _ => None,
        }
    }

    pub fn drawn(&mut self, generation: u64, frame: u64) {
        if generation != self.generation || frame != self.frame || !self.drawing() {
            return;
        }
        self.queue(None);
    }

    fn queue(&mut self, sync: Option<SyncPoint>) {
        match self.lit.swapchain.queue_buffer(sync, self.damage.take()) {
            Ok(()) => self.state = State::Flipping,
            Err(error) => {
                self.state = State::Idle;
                self.fail(error);
                self.darken();
            }
        }
    }

    pub fn render(&mut self, gpu: &Gpu, frame: Frame<'_>) -> Result<(), String> {
        let dmabuf = self
            .lit
            .swapchain
            .next_buffer()
            .map_err(|error| format!("no buffer is free to draw into: {error}"))?;
        let device = gpu.device();
        let target = match self.targets.get(&dmabuf.weak()) {
            Some(target) => target.clone(),
            None => {
                let vulkan = gpu.vulkan().ok_or("the device cannot import buffers")?;
                let imported = vulkan.import(device, &dmabuf, false, Usage::Render)?;
                self.targets.insert(dmabuf.weak(), imported.texture.clone());
                imported.texture
            }
        };
        let (commands, damage) = self.screen.draw(gpu, &frame, &target);
        self.damage = damage;
        self.frame += 1;
        match gpu.submit(commands) {
            Submitted::Fence(Some(fence)) if self.lit.fencing => {
                self.queue(Some(SyncPoint::from(SyncFile(fence))));
            }
            Submitted::Fence(Some(fence)) => self.state = State::Drawing(Some(fence)),
            Submitted::Fence(None) => self.queue(None),
            Submitted::Index(submitted) => {
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(submitted),
                        timeout: None,
                    })
                    .map_err(|error| format!("the frame did not finish: {error}"))?;
                self.queue(None);
            }
        }
        Ok(())
    }
}
