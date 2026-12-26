//! What a session runs on: the displays' card, the seat and the input devices. The session
//! (`runner.rs`) reaches them only through `Hardware`, so a test runs it on displays of its own.

use std::error::Error;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;

use be_lib_dmabuf::{Usage, Vulkan};
use be_lib_ui_types::DisplayMode;
use smithay::backend::allocator::Format;
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::drm::{DrmDevice, DrmDeviceFd, DrmNode, NodeType};
use smithay::backend::session::Session as _;
use smithay::backend::session::libseat::LibSeatSession;
use smithay::backend::udev::{all_gpus, primary_gpu};
use smithay::reexports::drm;
use smithay::reexports::drm::control::{
    Device as ControlDevice, Mode, ModeFlags, ModeTypeFlags, connector, crtc,
};
use smithay::reexports::drm::{Device as _, DriverCapability};
use smithay::reexports::input::Libinput;
use smithay::reexports::rustix::fs::OFlags;
use smithay::utils::DeviceFd;

use crate::gpu::Gpu;
use crate::modes::{Candidate, Identity, Timing, identity, refresh_millihertz};
use crate::swapchain::{Imported, Shared, Swapchain};

/// The displays, the seat they are on and its input devices.
pub trait Hardware {
    /// The displays plugged in now, each with a mode to show.
    fn plugged(&self) -> Vec<Plugged>;

    /// Lights the display `plugged` at its mode `mode`, on a display controller not `taken`.
    fn light(
        &mut self,
        plugged: &Plugged,
        mode: usize,
        taken: &[crtc::Handle],
        gpu: &Gpu,
    ) -> Result<Lit, String>;

    /// Lets go of the card and the input devices, as another terminal takes the seat.
    fn leave(&mut self);

    /// Takes them back, and says what could not be.
    fn take_back(&mut self) -> Vec<String>;

    fn change_terminal(&mut self, terminal: i32) -> Result<(), String>;
}

/// A display plugged into a connector.
#[derive(Clone)]
pub struct Plugged {
    pub connector: connector::Handle,
    /// The connector's name, such as `HDMI-A-1`.
    pub name: String,
    pub identity: Option<Identity>,
    pub modes: Vec<Candidate>,
    pub millimetres: Option<(u32, u32)>,
    /// Whether it is the panel of a device held in the hand.
    pub held: bool,
}

/// A display being shown: what its frames are drawn into and flipped with.
pub struct Lit {
    pub crtc: crtc::Handle,
    pub swapchain: Box<dyn Swapchain>,
    /// Whether the card waits for a frame's fence itself.
    pub fencing: bool,
}

struct Buffers {
    gbm: GbmDevice<DrmDeviceFd>,
    imported: bool,
}

/// The seat's displays and input devices. Its fields drop in the order the session lets go of
/// them.
pub struct Card {
    libinput: Libinput,
    buffers: Buffers,
    drm: DrmDevice,
    seat: LibSeatSession,
}

impl Card {
    /// `drm` as `gpu` draws for it, with the input devices `libinput` opened on `seat`.
    pub fn new(
        seat: LibSeatSession,
        drm: DrmDevice,
        libinput: Libinput,
        gpu: &Gpu,
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            buffers: buffers(drm.device_fd().clone(), drm.device_id(), gpu)?,
            libinput,
            drm,
            seat,
        })
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        self.libinput.suspend();
    }
}

impl Hardware for Card {
    fn plugged(&self) -> Vec<Plugged> {
        let fd = self.drm.device_fd();
        let Ok(resources) = fd.resource_handles() else {
            return Vec::new();
        };
        resources
            .connectors()
            .iter()
            .filter_map(|handle| Some((*handle, fd.get_connector(*handle, true).ok()?)))
            .filter(|(_, info)| {
                info.state() == connector::State::Connected && !info.modes().is_empty()
            })
            .map(|(connector, info)| Plugged {
                connector,
                name: info.to_string(),
                identity: edid(fd, connector).as_deref().and_then(identity),
                modes: info.modes().iter().map(candidate).collect(),
                millimetres: info
                    .size()
                    .filter(|(width, height)| *width > 0 && *height > 0),
                held: matches!(
                    info.interface(),
                    connector::Interface::DSI | connector::Interface::DPI
                ),
            })
            .collect()
    }

    fn light(
        &mut self,
        plugged: &Plugged,
        mode: usize,
        taken: &[crtc::Handle],
        gpu: &Gpu,
    ) -> Result<Lit, String> {
        let unread = |error| format!("the device's resources could not be read: {error}");
        let fd = self.drm.device_fd();
        let resources = fd.resource_handles().map_err(unread)?;
        let info = fd.get_connector(plugged.connector, false).map_err(unread)?;
        let modes = info.modes().to_vec();
        let shown = *modes.get(mode).ok_or("the connector lost its modes")?;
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
        let surface = self
            .drm
            .create_surface(crtc, shown, &[plugged.connector])
            .map_err(|error| format!("the output could not be set up: {error}"))?;
        let fencing = syncobj && !self.buffers.imported && !surface.is_legacy();
        let formats: Vec<Format> = gpu
            .vulkan()
            .map(|vulkan: &Vulkan| vulkan.formats(Usage::Render))
            .unwrap_or_default();
        let allocator = |flags| GbmAllocator::new(self.buffers.gbm.clone(), flags);
        let swapchain: Box<dyn Swapchain> = match self.buffers.imported {
            false => Box::new(Shared::new(
                surface,
                allocator(GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
                formats,
                modes,
            )?),
            true => Box::new(Imported::new(
                surface,
                allocator(GbmBufferFlags::RENDERING),
                &formats,
                modes,
            )?),
        };
        Ok(Lit {
            crtc,
            swapchain,
            fencing,
        })
    }

    fn leave(&mut self) {
        self.libinput.suspend();
        self.drm.pause();
    }

    fn take_back(&mut self) -> Vec<String> {
        let input = self
            .libinput
            .resume()
            .map_err(|()| "The input devices could not be reopened.".to_owned());
        let drm = self
            .drm
            .activate(true)
            .map_err(|error| format!("The display device could not be taken back: {error}"));
        input.err().into_iter().chain(drm.err()).collect()
    }

    fn change_terminal(&mut self, terminal: i32) -> Result<(), String> {
        self.seat
            .change_vt(terminal)
            .map_err(|error| format!("{error:?}"))
    }
}

fn edid(fd: &DrmDeviceFd, connector: connector::Handle) -> Option<Vec<u8>> {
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

pub fn open_display(seat: &mut LibSeatSession, name: &str) -> Result<OwnedFd, String> {
    let mut paths: Vec<PathBuf> = primary_gpu(name).ok().flatten().into_iter().collect();
    for path in all_gpus(name).unwrap_or_default() {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    if paths.is_empty() {
        return Err("no GPU was found on this seat".to_owned());
    }
    let mut failures = Vec::new();
    for path in paths {
        let fd = match seat.open(
            &path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
        ) {
            Ok(fd) => fd,
            Err(error) => {
                failures.push(format!("{} could not be opened: {error:?}", path.display()));
                continue;
            }
        };
        match Probe(fd.as_fd()).resource_handles() {
            Ok(resources) if !resources.connectors().is_empty() => return Ok(fd),
            Ok(_) => failures.push(format!("{} has no connectors", path.display())),
            Err(error) => {
                failures.push(format!("{} cannot drive displays: {error}", path.display()))
            }
        }
        let _ = seat.close(fd);
    }
    Err(format!(
        "no device on this seat can drive a display: {}",
        failures.join("; ")
    ))
}

struct Probe<'a>(BorrowedFd<'a>);

impl AsFd for Probe<'_> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0
    }
}

impl drm::Device for Probe<'_> {}

impl ControlDevice for Probe<'_> {}

fn buffers(display: DrmDeviceFd, node: u64, gpu: &Gpu) -> Result<Buffers, Box<dyn Error>> {
    let render = gpu.vulkan().and_then(Vulkan::render_node);
    let own = DrmNode::from_dev_id(node)
        .ok()
        .and_then(|node| node.node_with_type(NodeType::Render))
        .and_then(Result::ok)
        .map(|node| node.dev_id());
    let Some(render) = render.filter(|render| own != Some(*render)) else {
        return Ok(Buffers {
            gbm: GbmDevice::new(display)?,
            imported: false,
        });
    };
    let path = DrmNode::from_dev_id(render)?
        .dev_path()
        .ok_or("the GPU's render node has no path")?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|error| format!("{} could not be opened: {error}", path.display()))?;
    eprintln!(
        "beui: the display device cannot draw, so {} draws for it",
        path.display()
    );
    Ok(Buffers {
        gbm: GbmDevice::new(DrmDeviceFd::new(DeviceFd::from(OwnedFd::from(file))))?,
        imported: true,
    })
}
