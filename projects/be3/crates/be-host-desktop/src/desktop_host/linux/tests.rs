use super::*;

mod a_window_is_named_anew_when_its_desktop_entry_changes;
mod displays_turned_off_come_back_once_the_session_is_used;
mod each_programs_tile_shows_the_icon_its_entry_names;
mod exiting_takes_the_compositor_down_before_the_thread_ends;

/// A document with the desktop host started on a device, with no displays of its own.
fn started() -> Document {
    let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
            compatible_surface: None,
        },
    ))
    .expect("no graphics adapter is available");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_defaults(),
        ..Default::default()
    }))
    .expect("the adapter did not provide a device");
    let document = beui_host::native::build(|| {
        Linux::create();
        view! {
            <beui::styled::Root>
                <Frame />
            </beui::styled::Root>
        }
    });
    let mut setup = Setup::new(be_lib_window_system::app::Waker::new(|| {}));
    setup.provide(beui_host::native::GpuSetup {
        device,
        queue,
        format: wgpu::TextureFormat::Rgba8Unorm,
        lost: Default::default(),
    });
    Linux::start(&setup);
    document
}
