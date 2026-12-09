//! be-host's root path in process under `sim`, for tests (plans/a_deterministic_test_host.md,
//! The test host): `RootShell` stepped by beui's `Stepped` on the test's thread, which drive's
//! commands reach through beui-layer-drive as they reach a window, with the seams a test builds
//! (be-sim-host): the rounds its instances step in, the network to a server in process, and a
//! fresh data directory, on a virtual clock.

use std::{
    ops::{Deref, DerefMut},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

pub use beui_host::native::testing::Stepped;

pub use crate::root::RootShell;

/// What a test runs be-host's root path with.
pub struct Seams {
    /// The staged app the root is, as `--root=APP` names it.
    pub app: String,
    /// be-host's data directory, which it makes if it is not there.
    pub data_dir: PathBuf,
    /// The network the root grants its instances.
    pub net: be_block_client::net::Native,
    /// The rounds the root's instances step in.
    pub pacer: Arc<dyn be_wasm_guest_host::thread::Pacer>,
    /// Moves what the rounds poll (a test's server) on to each frame's time since the host's
    /// first frame.
    pub advance: Box<dyn FnMut(Duration)>,
    /// What the wall clock reads, since the epoch, as the virtual clock starts.
    pub wall: Duration,
    /// The window's size in points, a pixel to a point.
    pub window: beui::Vec2,
    /// The dev workspace the block stack's instance the root spawns opens, which has the root
    /// spawn it as `BE_STACK_INSTANCE` does: an account on the test's server, signed in with its
    /// token. None leaves the root to reach be-host's own stack.
    pub dev_workspace: Option<be_wasm_root_api::DevWorkspace>,
}

/// be-host stepped in process (`root`), which drive's commands reach (`Stepped::drive`).
pub struct InProcess {
    // The host goes before the process is let go for another.
    stepped: Stepped<RootShell>,
    _alone: MutexGuard<'static, ()>,
}

impl Deref for InProcess {
    type Target = Stepped<RootShell>;

    fn deref(&self) -> &Self::Target {
        &self.stepped
    }
}

impl DerefMut for InProcess {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.stepped
    }
}

/// Held while a be-host runs in the process: its globals (its notices, the shell its grants
/// name, the runtime's apps, the host's waker) are the process's, so one runs at a time until
/// they are kept per host (plans/a_deterministic_test_host.md, step 12).
static ALONE: Mutex<()> = Mutex::new(());

/// Starts be-host on `seams` with the root it names, stepped a frame at a time, once no other
/// runs in the process, its clock
/// stopped and moved only by drive (`pause`, `synced`): the clock the root and its instances
/// read starts where the monotonic clock WASI reads them counts from
/// (`be_wasm_host::Clock::origin`), so what they read is the virtual clock's time, and the wall
/// clock is pinned to `seams.wall` there.
pub fn root(seams: Seams) -> Result<InProcess, String> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    // As be-host's `main` does: watches and other standing ops never hold up settle.
    be_host_base::ops::install_op_kinds();
    // The process's notices, which the host before this one may have shown.
    be_host_base::notices::clear();
    let mut core = crate::HostCore::new(Some(seams.data_dir)).map_err(|why| why.to_string())?;
    core.under_root = true;
    let mut shell = RootShell::new(seams.app, core, Rc::default());
    shell.dev_workspace = seams.dev_workspace;
    shell.simulated(crate::root::Sim {
        net: seams.net,
        pacer: seams.pacer,
        advance: seams.advance,
    });
    let origin = be_wasm_host::Clock::origin();
    beui::reactive::pin_wall_clock(Some((origin, seams.wall)));
    let context = beui::native::Context::new(beui_host::native::SkrifaFonts::default());
    context.set_clock(origin);
    let window = beui::native::WindowSize {
        size: seams.window,
        scale: 1.0,
    };
    let mut stepped = Stepped::new(context, shell, window, None);
    stepped.clock_moved_by_drive_alone();
    Ok(InProcess {
        stepped,
        _alone: alone,
    })
}
