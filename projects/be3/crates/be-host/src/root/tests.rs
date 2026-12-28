use crate::root::window::{self, Cut, Shown, changed_area};
use be_lib_glass::{GlassLook, NAME};
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use beui::{Rect, pos2};
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_renderer_wgpu::present::OpenDevice;

mod a_host_frame_steps_the_root_again_only_for_answers_within_its_bound_and_deadline;
mod a_long_first_pass_that_waited_on_apps_still_allows_a_short_re_pass;
mod a_slab_with_a_pane_no_one_can_read_shows_its_plain_fills;
mod a_window_of_its_own_is_found_by_the_roots_id_and_an_overlay_is_not;
mod a_window_opens_over_the_background_kept_and_takes_the_one_the_root_asks;
mod glass_is_redrawn_where_what_changed_near_it_shows_through;
mod glass_over_a_slab_is_redrawn_where_the_slab_no_longer_reaches;
mod glass_over_a_slab_that_ceases_to_be_glass_is_redrawn;
mod glass_whose_most_frost_changes_is_redrawn_whole;
mod growing_and_shrinking_a_window_keeps_one_picture_for_its_glass;
mod keys_go_to_the_hosts_window_once_the_one_last_pressed_in_closed;
mod the_root_steps_between_two_frames_only_until_the_display_refreshes;
mod the_root_steps_between_two_frames_within_one_budget_however_often_it_is_woken;
mod the_root_window_redraws_only_the_layers_a_frame_changed;
mod what_the_core_asks_another_frame_for_gets_one;
mod what_the_root_window_repaints_is_what_it_shows_drawn_whole;

/// A frame that began at `started`, of a display that does not say when it refreshes.
fn framed(started: std::time::Instant) -> beui::native::FrameTiming {
    use std::time::Duration;
    beui::native::FrameTiming {
        refreshed: None,
        started,
        updated: Duration::ZERO,
        prepared: Duration::ZERO,
        presented: Duration::ZERO,
        missed: 0,
        moves: false,
    }
}

fn layer(id: u64, x: f32, size: f32) -> Layer {
    Layer {
        id: LayerId(id),
        surface: Surface::Root(id as u32),
        size: (size as u32, size as u32),
        transform: Affine {
            x,
            ..Affine::IDENTITY
        },
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size, size)),
        corner_radius: 0.0,
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

/// The present `serial` of a surface's, after `previous`, which changed `changed` of it.
fn presented(serial: u64, previous: u64, changed: Option<Vec<Rect>>) -> Shown {
    thread_local! {
        static TEXTURE: wgpu::Texture = {
            let surface = OffscreenSurface::new(1, 1, OpenDevice::default());
            let window = beui_host_window::block_on(surface).expect("a GPU makes the texture");
            window.setup().device.create_texture(&wgpu::TextureDescriptor {
                label: Some("a surface presented"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
    }
    let part = |rect: Rect| be_wasm_gpu_host::CanvasRect {
        x: rect.min.x as u32,
        y: rect.min.y as u32,
        width: rect.width() as u32,
        height: rect.height() as u32,
    };
    Shown::Texture(be_wasm_host::PresentedTexture {
        surface: 0,
        texture: TEXTURE.with(Clone::clone),
        generation: 0,
        size: (1, 1),
        serial,
        previous: Some(previous),
        changed: changed.map(|changed| changed.into_iter().map(part).collect()),
    })
}
