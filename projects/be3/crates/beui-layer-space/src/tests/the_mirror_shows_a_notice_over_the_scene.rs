use beui_core::painting::Punches;
use be_lib_window_system::app::{Setup, Waker};

use super::the_chrome_around_a_curved_panel::window;
use super::*;
use crate::SKY;
use crate::notice::Notice;

#[test]
fn the_mirror_shows_a_notice_over_the_scene() {
    let gpu = pollster::block_on(beui_renderer_wgpu::present::create_offscreen(
        beui_renderer_wgpu::offscreen::FORMAT,
        Default::default(),
    ))
    .expect("no graphics adapter is available");
    let (mut space, now) = space();
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut setup = Setup::new(Waker::new(|| {}));
    setup.provide(gpu.setup());
    setup.provide(context.clone());
    space.setup(&setup);
    let mut output = program_frame(CursorIcon::Default);
    output.windows = vec![window(&context, WindowId::MAIN, PLATFORM, "Main")];
    let bare = space.frame(&output, &view(now)).window.layers.len();

    space.set_notice(Some(Notice {
        title: "Waiting for a headset".to_owned(),
        detail: "Monado 21.0.0 finds no headset".to_owned(),
    }));
    let shown = space.frame(&output, &view(now)).window;
    assert!(
        shown.layers.len() > bare,
        "the notice is drawn over the scene"
    );
    let painting = beui_core::painting::painting(&shown, PLATFORM, 1.0, SKY, Punches::Shown)
        .expect("the mirror paints");
    beui_paint_snapshot::assert_painting("the_mirror_shows_a_notice_over_the_scene", painting);

    space.set_notice(None);
    assert_eq!(
        space.frame(&output, &view(now)).window.layers.len(),
        bare,
        "and goes once there is no notice"
    );
}
