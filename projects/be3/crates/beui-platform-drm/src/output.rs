use be_lib_stable_hash::HashMap;
use std::os::fd::OwnedFd;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use smithay::backend::allocator::Format;
use smithay::backend::allocator::dmabuf::WeakDmabuf;
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::drm::{DrmDevice, DrmDeviceFd};
use smithay::backend::renderer::sync::{Fence, Interrupted, SyncPoint};
use smithay::reexports::drm::control::{
    Device as _, Mode, ModeFlags, ModeTypeFlags, connector, crtc,
};
use smithay::reexports::drm::{Device as _, DriverCapability};

use super::screen::{Damage, Frame, Screen};
use be_lib_dmabuf::{Usage, Vulkan};

use crate::density::natural_scale;
use crate::display::{DisplayConfig, DisplayMode, DisplayUse, Monitor, chosen_scale};
use crate::gpu::{Gpu, Submitted};
use crate::modes::{
    Candidate, Timing, choose, default_mode, identity, listed, monitor_id, monitor_name,
    preferred_mode, refresh_millihertz,
};
use crate::pacing::{Lane, refresh_interval};
use crate::pointing;
use crate::rotation::Rotation;
use crate::swapchain::Swapchain;

pub struct Buffers {
    pub gbm: GbmDevice<DrmDeviceFd>,
    pub imported: bool,
}

enum State {
    Idle,
    Drawing(Option<OwnedFd>),
    Flipping,
}

pub struct Output {
    pub connector: connector::Handle,
    pub crtc: crtc::Handle,
    swapchain: Swapchain,
    pub screen: Screen,
    pub clear: beui::Color32,
    pub used: DisplayUse,
    targets: HashMap<WeakDmabuf, wgpu::Texture>,
    modes: Vec<Mode>,
    candidates: Vec<Candidate>,
    chosen: usize,
    id: String,
    name: String,
    connector_name: String,
    millimetres: Option<(u32, u32)>,
    held: bool,
    forced_scale: Option<f32>,
    fencing: bool,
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

pub fn connected(drm: &DrmDevice) -> Vec<(connector::Handle, connector::Info)> {
    let fd = drm.device_fd();
    let Ok(resources) = fd.resource_handles() else {
        return Vec::new();
    };
    resources
        .connectors()
        .iter()
        .filter_map(|handle| Some((*handle, fd.get_connector(*handle, true).ok()?)))
        .filter(|(_, info)| info.state() == connector::State::Connected && !info.modes().is_empty())
        .collect()
}

fn edid(drm: &DrmDevice, connector: connector::Handle) -> Option<Vec<u8>> {
    let fd = drm.device_fd();
    let properties = fd.get_properties(connector).ok()?;
    properties.iter().find_map(|(handle, value)| {
        let info = fd.get_property(*handle).ok()?;
        if info.name().to_bytes() != b"EDID" {
            return None;
        }
        let blob = info.value_type().convert_value(*value).as_blob()?;
        fd.get_property_blob(blob).ok()
    })
}

fn candidate(mode: &Mode) -> Candidate {
    let (width, height) = mode.size();
    let (_, _, htotal) = mode.hsync();
    let (_, _, vtotal) = mode.vsync();
    let flags = mode.flags();
    let interlaced = flags.contains(ModeFlags::INTERLACE);
    Candidate {
        mode: DisplayMode {
            width: u32::from(width),
            height: u32::from(height),
            refresh_millihertz: refresh_millihertz(&Timing {
                clock_khz: mode.clock(),
                htotal,
                vtotal,
                vscan: mode.vscan(),
                interlaced,
                double_scan: flags.contains(ModeFlags::DBLSCAN),
            }),
        },
        preferred: mode.mode_type().contains(ModeTypeFlags::PREFERRED),
        interlaced,
    }
}

fn size_of(mode: &Mode) -> (u32, u32) {
    let (width, height) = mode.size();
    (u32::from(width), u32::from(height))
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
        drm: &mut DrmDevice,
        buffers: &Buffers,
        gpu: &Gpu,
        connector: connector::Handle,
        info: &connector::Info,
        taken: &[crtc::Handle],
        config: &DisplayConfig,
        forced_scale: Option<f32>,
        generation: u64,
    ) -> Result<Self, String> {
        let connector_name = info.to_string();
        let identity = edid(drm, connector).as_deref().and_then(identity);
        let id = monitor_id(identity.as_ref(), &connector_name);
        let modes = info.modes().to_vec();
        let candidates: Vec<Candidate> = modes.iter().map(candidate).collect();
        let setup = config.display(&id);
        let chosen = choose(&candidates, setup.mode).ok_or("the connector has no modes")?;
        let mode = modes[chosen];
        let fd = drm.device_fd();
        let resources = fd
            .resource_handles()
            .map_err(|error| format!("the device's resources could not be read: {error}"))?;
        let crtc = info
            .encoders()
            .iter()
            .filter_map(|encoder| fd.get_encoder(*encoder).ok())
            .flat_map(|encoder| resources.filter_crtcs(encoder.possible_crtcs()))
            .find(|crtc| !taken.contains(crtc))
            .ok_or("no display controller is free for the connector")?;
        let syncobj = fd
            .get_driver_capability(DriverCapability::SyncObj)
            .is_ok_and(|value| value != 0);
        let surface = drm
            .create_surface(crtc, mode, &[connector])
            .map_err(|error| format!("the output could not be set up: {error}"))?;
        let formats: Vec<Format> = gpu
            .vulkan()
            .map(|vulkan: &Vulkan| vulkan.formats(Usage::Render))
            .unwrap_or_default();
        let swapchain = match buffers.imported {
            false => Swapchain::shared(
                surface,
                GbmAllocator::new(
                    buffers.gbm.clone(),
                    GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
                ),
                formats,
            )?,
            true => Swapchain::imported(
                surface,
                GbmAllocator::new(buffers.gbm.clone(), GbmBufferFlags::RENDERING),
                &formats,
            )?,
        };
        let fencing = syncobj && !buffers.imported && !swapchain.is_legacy();
        let mut screen = Screen::new(gpu, size_of(&mode), setup.rotation);
        let held = matches!(
            info.interface(),
            connector::Interface::DSI | connector::Interface::DPI
        );
        let millimetres = info
            .size()
            .filter(|(width, height)| *width > 0 && *height > 0);
        screen.scale = chosen_scale(&setup).unwrap_or_else(|| {
            forced_scale.unwrap_or_else(|| natural_scale(size_of(&mode), millimetres, held))
        });
        Ok(Self {
            connector,
            crtc,
            swapchain,
            screen,
            clear: beui::Color32::BLACK,
            used: DisplayUse::Desktop,
            targets: HashMap::default(),
            modes,
            candidates,
            chosen,
            id,
            name: monitor_name(identity.as_ref(), &connector_name),
            connector_name,
            millimetres,
            held,
            forced_scale,
            fencing,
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
        })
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
            connector: self.connector_name.clone(),
            size: self.millimetres,
            rect: self.screen.rect,
            rotation: self.screen.rotation(),
        }
    }

    pub fn monitor(&self) -> Monitor {
        let default = default_mode(&self.candidates).unwrap_or(self.chosen);
        let preferred = preferred_mode(&self.candidates).unwrap_or(default);
        Monitor {
            id: self.id.clone(),
            name: self.name.clone(),
            connector: self.connector_name.clone(),
            modes: listed(&self.candidates),
            default: self.candidates[default].mode,
            preferred: self.candidates[preferred].mode,
            current: self.candidates[self.chosen].mode,
            rotation: self.screen.rotation(),
            default_scale: self.default_scale(self.chosen),
        }
    }

    fn default_scale(&self, chosen: usize) -> f32 {
        self.forced_scale.unwrap_or_else(|| {
            natural_scale(size_of(&self.modes[chosen]), self.millimetres, self.held)
        })
    }

    pub fn drawing(&self) -> bool {
        matches!(self.state, State::Drawing(_))
    }

    pub fn configure(
        &mut self,
        gpu: &Gpu,
        wanted: Option<DisplayMode>,
        rotation: Rotation,
        scale: Option<f32>,
    ) -> bool {
        let Some(chosen) = choose(&self.candidates, wanted) else {
            return false;
        };
        let scale = scale.unwrap_or_else(|| self.default_scale(chosen));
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
            let mode = self.modes[chosen];
            if let Err(error) = self.swapchain.use_mode(mode) {
                eprintln!(
                    "beui: {} could not switch to {:?}: {error}",
                    self.connector_name, self.candidates[chosen].mode
                );
                return false;
            }
            self.chosen = chosen;
            self.targets.clear();
        }
        let (rect, zoom) = (self.screen.rect, self.screen.zoom);
        self.screen = Screen::new(gpu, size_of(&self.modes[self.chosen]), rotation);
        self.screen.rect = rect;
        self.screen.scale = scale;
        self.screen.zoom = zoom;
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
        match self.swapchain.clear() {
            Ok(()) => self.dark = true,
            Err(error) if !self.darken_failed => {
                self.darken_failed = true;
                eprintln!(
                    "beui: {} could not be turned off, so it is tried again: {error}",
                    self.connector_name
                );
            }
            Err(_) => {}
        }
    }

    pub fn fail(&mut self, error: impl std::fmt::Display) {
        if self.failure.is_none() {
            self.failure = Some(format!(
                "{} could not show a frame: {error}",
                self.connector_name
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
        self.swapchain.frame_submitted();
        if !matches!(self.state, State::Flipping) {
            return false;
        }
        self.state = State::Idle;
        self.fresh = true;
        self.darken();
        true
    }

    pub fn refresh(&self) -> std::time::Duration {
        refresh_interval(self.candidates[self.chosen].mode.refresh_millihertz)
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
        match self.swapchain.queue_buffer(sync, self.damage.take()) {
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
            Submitted::Fence(Some(fence)) if self.fencing => {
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
