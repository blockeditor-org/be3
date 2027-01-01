use super::*;
use beui_components_unstyled::{Scroll, ScrollHandle, ScrollViewport};
#[allow(unused_imports)]
use beui_view::native_api::{build, draw_gpu};
use beui_view::primitives::{Frame, List, ListItem};
use beui_view::reactive::{Children, Get, NodeId, Prop, component, view};
use beui_view::types::{Direction, Sides, WindowId};

/// A scroll that shows nothing of itself but a fade over `fade` pixels toward an edge with more
/// past it, around a list.
#[component]
fn PlainScroll(
    #[prop(default = 0.0)] fade: f32,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    children: Children<ListItem>,
) -> NodeId {
    let content = view! {
        <List direction spacing=0.0>{children}</List>
    };
    view! {
        <Scroll direction>|scroll: ScrollHandle| {
            let edges = move || {
                let position = scroll.position.get();
                let before = position.offset.clamp(0.0, fade);
                let after = (position.max_offset() - position.offset).clamp(0.0, fade);
                match scroll.direction.get() {
                    Direction::Horizontal => Sides::ZERO.left(before).right(after),
                    Direction::Vertical => Sides::ZERO.top(before).bottom(after),
                }
            };
            view! {
                <Frame fade_edges={edges}>
                    <ScrollViewport>{content}</ScrollViewport>
                </Frame>
            }
        }</Scroll>
    }
}
mod a_bar_with_a_hole_moving_over_a_picture_is_the_frame_drawn_whole;
mod a_blur_repaints_the_light_it_spreads_outside_the_damaged_region;
mod a_blur_thinner_than_a_pixel_spreads_less_light_than_a_whole_one;
mod a_blurred_region_spreads_light_past_the_shape_that_made_it;
mod a_bounded_renderer_filters_and_paints_only_within_its_bounds;
mod a_clip_rectangle_hides_what_falls_outside_it;
mod a_clipped_or_turned_layer_is_drawn_where_it_shows;
mod a_colour_glyph_paints_its_own_colours_beside_tinted_text;
mod a_colour_vision_filter_recolours_the_region_it_covers;
mod a_device_lost_before_wgpu_reports_it_draws_nothing_rather_than_panicking;
mod a_display_keeps_one_list_for_each_renderer_that_draws_it;
mod a_drawing_is_told_what_of_the_target_is_damaged;
mod a_drawing_keeps_its_place_on_a_target_larger_than_its_frame;
mod a_drawing_paints_between_the_shapes_around_it;
mod a_drawing_repaints_only_within_each_damaged_region;
mod a_drawn_surface_blends_over_the_ui_beneath_it_and_fades_with_its_group;
mod a_fade_at_an_edge_that_ended_leaves_no_layers_behind;
mod a_fade_beside_a_hole_takes_no_layer_and_one_over_it_does;
mod a_fade_draws_on_a_layer_only_where_it_ramps;
mod a_fade_that_ended_leaves_no_layers_behind;
mod a_fade_that_lasts_keeps_its_layers_through_frames_beside_it;
mod a_faded_scroll_fades_its_content_toward_each_edge_with_more_beyond_it;
mod a_faded_scroll_of_text_fades_only_at_its_edges_either_way;
mod a_fill_with_fractional_bounds_lands_on_whole_pixels;
mod a_filled_path_covers_its_inside_and_blends_its_edge;
mod a_filled_rectangle_covers_its_bounds;
mod a_filter_applied_inside_a_clip_filters_only_what_the_clip_holds;
mod a_filter_leaves_the_painting_outside_its_region_alone;
mod a_frame_makes_only_the_pipelines_it_draws_with;
mod a_frame_paints_its_outline_over_its_fill;
mod a_frame_that_clips_paints_as_the_painting_does_and_cuts_a_hole_too;
mod a_gap_round_at_some_corners_cuts_to_those;
mod a_gpu_lost_between_frames_wakes_the_window_for_one;
mod a_gpu_lost_mid_frame_is_reopened_and_paints_again;
mod a_group_that_comes_and_goes_keeps_the_renderer_that_drew_it;
mod a_hole_clears_what_was_drawn_before_it_and_nothing_after;
mod a_hole_in_a_see_through_group_erases_as_much_as_the_group_shows;
mod a_layer_painted_above_a_filter_keeps_its_own_colours;
mod a_miter_and_a_turned_corner_go_around_a_hole_only_they_reach;
mod a_page_over_a_hole_in_a_round_clip_shows_all_it_holds;
mod a_page_scrolled_under_a_floating_bar_is_the_page_drawn_whole;
mod a_picture_larger_or_smaller_than_its_texels_is_blended;
mod a_picture_let_go_before_its_frame_is_rendered_still_shows;
mod a_picture_replaced_in_place_is_drawn_where_it_changed_alone;
mod a_picture_shown_at_its_size_is_its_texels;
mod a_picture_that_moves_keeps_its_texels;
mod a_picture_turns_and_fades_with_what_is_around_it;
mod a_pictures_changed_parts_are_on_it_and_apart;
mod a_punch_clears_what_it_covers;
mod a_punch_in_a_faded_scroll_clears_what_is_beneath_the_scroll;
mod a_punch_in_a_scrim_alone_takes_no_layer;
mod a_punch_over_nothing_takes_no_layer;
mod a_rect_rounds_each_corner_by_its_own_radius;
mod a_renderer_at_an_origin_paints_the_part_of_the_document_there;
mod a_renderer_prepared_before_the_atlas_grows_still_paints_its_glyphs;
mod a_renderer_prepared_before_the_atlas_is_renewed_still_paints_its_glyphs;
mod a_renderers_encoded_rows_survive_another_renderer_painting_between_its_frames;
mod a_repaint_leaves_nothing_of_what_was_there;
mod a_repaint_of_two_regions_leaves_what_lies_between_them;
mod a_repainted_region_of_a_see_through_window_is_cleared_first;
mod a_replaced_drawing_is_released_once_it_is_repainted;
mod a_rotated_rectangle_covers_the_corners_it_turned_onto;
mod a_rounded_texture_quad_leaves_its_corners_uncovered;
mod a_scroll_changes_a_picture_where_it_landed_too;
mod a_scrolled_document_moves_the_rows_it_already_encoded;
mod a_see_through_row_whose_shapes_lie_apart_takes_no_layer;
mod a_shape_painted_after_a_group_holding_a_drawing_reaches_past_the_group;
mod a_sheet_drawn_by_a_renderer_made_in_each_frame_is_the_same;
mod a_sheet_of_glass_rises_and_leaves_on_no_layer;
mod a_sheet_that_comes_again_is_drawn_on_layers_made_again;
mod a_sheets_fade_into_its_own_surface_takes_no_layer;
mod a_square_hole_is_cut_without_a_layer_as_with_one;
mod a_square_hole_that_moves_and_goes_leaves_nothing_behind;
mod a_stroked_path_joins_caps_and_dashes_its_line;
mod a_surface_is_configured_while_another_thread_submits;
mod a_text_scrolled_and_edited_under_its_fades_is_the_page_drawn_whole;
mod a_text_scrolled_under_a_header_with_its_handles_shown_is_the_page_drawn_whole;
mod a_texture_fills_its_rect_and_nothing_else;
mod a_textures_corners_are_round_by_its_radius;
mod a_thin_level_or_upright_line_covers_whole_pixels;
mod a_translucent_texture_quad_is_blended_once_over_what_is_behind_it;
mod a_turned_texture_quad_stops_at_its_clip;
mod a_window_blends_a_thin_rounded_outline_as_dark_as_its_straight_edges;
mod a_window_turned_while_its_surface_was_away_is_painted_whole;
mod a_window_whose_surface_went_away_paints_only_what_changed_on_its_next;
mod an_atlas_starts_small_and_keeps_its_glyphs_as_it_grows;
mod an_even_odd_path_leaves_a_hole_inside_its_inner_ring;
mod an_icon_glyph_paints_over_the_background;
mod an_image_at_any_size_is_drawn_as_the_rasterizer_draws_it;
mod an_image_drawn_smaller_averages_the_texels_it_covers;
mod an_offscreen_surface_draws_every_frame_it_noted_once_it_is_looked_at;
mod an_outline_that_gives_way_to_another_across_a_hole_clips_to_no_path;
mod an_srgb_encoded_texture_keeps_its_colour_on_an_srgb_target;
mod copying_a_faded_scroll_paints_what_a_full_repaint_would;
mod copying_a_scroll_under_an_overlay_paints_what_a_full_repaint_would;
mod copying_a_scrolled_region_paints_what_a_full_repaint_would;
mod damage_that_overlaps_draws_what_is_see_through_once;
mod dropped_pictures_leave_the_device_no_memory_it_does_not_use;
mod many_drawings_among_many_holes_clip_to_no_path;
mod nested_faded_frames_paint_as_the_painting_does_through_partial_repaints;
mod overlapping_shapes_in_a_faded_frame_do_not_show_through_each_other;
mod picture;
mod pictures_between_shapes_are_drawn_in_one_render;
mod reducing_contrast_pulls_the_filtered_region_toward_grey;
mod repainting_a_damaged_region_keeps_the_rest_of_the_retained_frame;
mod repainting_covers_every_region_gathered_since_the_last_draw;
mod repeated_partial_repaints_under_a_blur_match_a_full_one;
mod rotated_text_lands_where_the_upright_run_was_turned_to;
mod see_through_fills_that_meet_between_pixels_show_no_seam;
mod surface_formats_requiring_optional_features_are_not_selected;
mod text_at_a_fractional_origin_lands_on_whole_pixels;
mod text_paints_glyphs_over_the_background;
mod turning_a_filter_off_repaints_the_frame_it_had_blurred;
mod two_fills_meeting_on_a_seam_paint_as_one;
mod two_filters_each_change_the_region_they_cover;
mod two_regions_repainted_under_a_blur_match_a_full_repaint;
mod two_renderers_on_one_set_of_resources_make_their_pipelines_once;
mod two_renderers_on_one_set_of_resources_share_their_glyphs_and_images;
mod what_a_next_texture_lacks_is_painted_and_only_what_a_frame_changed_is_told;
mod what_a_scroll_moved_is_copied_but_for_what_is_painted_over_it;
mod what_is_painted_over_a_punch_fades_out_with_the_scroll_once;
mod what_lies_around_many_holes_is_clipped_to_one_path;
mod zoomed_text_stretches_the_glyphs_it_was_rasterised_at;

use std::cell::RefCell;

use crate::Draw;
use crate::DrawAt;
use beui_core::base::embed::EmbedSlot;
use beui_core::context::Context;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_core::filter::{ColorVision, Filter};
use beui_core::painter::Painter;
use beui_types::FontId;
use beui_types::{Effect, EffectPart};
use beui_types::{Image, Pos2, Rect, pos2, vec2};
use beui_view::primitives::*;
use beui_view::reactive::*;

const SIZE: u32 = 64;

/// Leaves its rect to what the host shows behind the surface.
#[component]
fn Hole() -> NodeId {
    let state = EmbedSlot::new().0.value();
    with_document(move |document| {
        let embed = document.create_embed(state);
        document.set_embed_punch(embed, true);
        embed.id()
    })
}

thread_local! {
    /// How many layers the renderers of this test's thread have drawn a hole, a fade or a see-through group on.
    pub(crate) static LAYERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many paths they have clipped to, around what is drawn.
    pub(crate) static PATH_CLIPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn disc(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let rect = Rect::from_center_size(center, vec2(radius, radius) * 2.0);
    painter.rect_filled(rect, radius, color);
}

/// How many layers `draw` draws holes, fades and see-through groups on.
fn layers(draw: impl FnOnce()) -> usize {
    let before = LAYERS.get();
    draw();
    LAYERS.get() - before
}

/// How many paths `draw` clips to.
fn path_clips(draw: impl FnOnce()) -> usize {
    let before = PATH_CLIPS.get();
    draw();
    PATH_CLIPS.get() - before
}

/// A device for a picture handed over (`present::Target::take_drawn`).
fn offscreen_gpu() -> present::Gpu {
    pollster::block_on(present::create_offscreen(
        wgpu::TextureFormat::Rgba8Unorm,
        Default::default(),
    ))
    .expect("no graphics adapter is available")
}
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Capture {
    pixels: Vec<u8>,
}

impl Capture {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * SIZE + x) * 4) as usize;
        let mut pixel = [0; 4];
        pixel.copy_from_slice(&self.pixels[offset..offset + 4]);
        pixel
    }

    pub fn brightest(&self, rect: Rect) -> u8 {
        let mut brightest = 0;
        for y in rect.top() as u32..rect.bottom() as u32 {
            for x in rect.left() as u32..rect.right() as u32 {
                brightest = brightest.max(self.pixel(x, y)[0]);
            }
        }
        brightest
    }
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("beui test target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: crate::view_formats(format),
    })
}

pub fn everything() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(SIZE as f32, SIZE as f32))
}

pub fn capture(background: Color32, paint: impl FnOnce(&Painter)) -> Capture {
    capture_in(FORMAT, background, paint)
}

pub fn capture_in(
    format: wgpu::TextureFormat,
    background: Color32,
    paint: impl FnOnce(&Painter),
) -> Capture {
    let mut target = Target::in_format(format);
    target.draw(background, Repaint::Everything, paint);
    target.read()
}

pub struct Target {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    format: wgpu::TextureFormat,
    cleared: bool,
    bounded: bool,
    /// What the last frame `draw_moving` drew damaged besides what it copied.
    pub damage: beui_types::geometry::Region,
    /// A surface `draw_moving` draws the same frames on.
    surface: Option<Surface>,
}

/// A surface as a guest draws it: on two textures in turn.
struct Surface {
    renderer: Renderer,
    /// The one shown, once there is one, and the one drawn next.
    textures: [wgpu::Texture; 2],
    frames: usize,
    /// What the last frame changed.
    changed: Vec<[u32; 4]>,
}

impl Target {
    pub fn new() -> Self {
        Self::in_format(FORMAT)
    }

    pub fn in_format(format: wgpu::TextureFormat) -> Self {
        Self::of(&wgpu::Instance::default(), format)
    }

    /// One on a device of its own of `instance`.
    pub fn of(instance: &wgpu::Instance, format: wgpu::TextureFormat) -> Self {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
            compatible_surface: None,
        }))
        .expect("no graphics adapter is available");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("beui test device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("the adapter did not provide a device");
        let lost = crate::watch_loss(&device);
        Self::on(device, queue, format, &lost)
    }

    pub fn on(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        lost: &be_lib_window_system::platform::Lost,
    ) -> Self {
        let renderer = Renderer::new(&crate::Resources::new(&device, format, lost));
        let texture = texture(&device, format);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            device,
            queue,
            renderer,
            texture,
            view,
            format,
            cleared: false,
            bounded: false,
            damage: beui_types::geometry::Region::NOTHING,
            surface: None,
        }
    }

    pub fn sharing(other: &Self) -> Self {
        let mut target = Self::on(
            other.device.clone(),
            other.queue.clone(),
            other.format,
            &Default::default(),
        );
        target.renderer = Renderer::new(other.renderer.resources());
        target
    }

    pub fn bound(&mut self, bounds: [u32; 4]) {
        self.renderer.set_bounds(Some(bounds));
        self.bounded = true;
    }

    pub fn draw(&mut self, background: Color32, repaint: Repaint, paint: impl FnOnce(&Painter)) {
        self.draw_in(
            &Context::new(beui_font_skrifa::SkrifaFonts::default()),
            background,
            |_| repaint,
            paint,
        );
    }

    /// Draws a frame that may move what the one before showed, on the target, which holds that,
    /// and on a surface drawn on two textures in turn (`draw_surface`), which show the same.
    pub fn draw_moving(
        &mut self,
        context: &Context,
        background: Color32,
        paint: impl FnOnce(&Painter),
    ) -> Option<beui_core::frame_output::Moved> {
        let output = context.run(|context| paint(&context.painter()));
        self.damage = output.main().damage;
        let (repaint, moved) = output.main().repaint_moving(background);
        self.renderer.prepare(
            &self.queue,
            output.main(),
            vec2(SIZE as f32, SIZE as f32),
            1.0,
            repaint,
        );
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("beui test encoder"),
            });
        let load = match repaint {
            Repaint::Region { .. } => {
                if let Some(moved) = moved {
                    self.renderer
                        .shift(&self.device, &mut encoder, &self.texture, moved, 1.0);
                }
                wgpu::LoadOp::Load
            }
            Repaint::Everything => wgpu::LoadOp::Clear(wgpu_color_in(self.format, background)),
        };
        self.renderer.render(
            &self.device,
            &self.queue,
            &mut encoder,
            &self.view,
            (SIZE, SIZE),
            load,
        );
        self.queue.submit(Some(encoder.finish()));
        let surface = self.draw_surface(output.main(), background);
        assert!(
            self.read().pixels == surface.pixels,
            "a surface's next texture shows what the target does"
        );
        moved
    }

    fn draw_surface(
        &mut self,
        output: &beui_core::frame_output::WindowOutput,
        background: Color32,
    ) -> Capture {
        let surface = self.surface.get_or_insert_with(|| Surface {
            renderer: Renderer::new(self.renderer.resources()),
            textures: std::array::from_fn(|_| texture(&self.device, self.format)),
            frames: 0,
            changed: Vec::new(),
        });
        let [shown, next] = &surface.textures;
        // Each texture is first drawn whole.
        let behind = (surface.frames >= 2).then_some(crate::Behind {
            shown,
            lacks: &surface.changed,
        });
        let (repaint, moved) = output.repaint_moving(background);
        let repaint = match (behind, repaint) {
            (Some(_), Repaint::Region { .. }) => repaint,
            _ => Repaint::Region {
                region: everything().into(),
                background,
            },
        };
        let changed = surface.renderer.draw_onto(
            &self.device,
            &self.queue,
            output,
            (vec2(SIZE as f32, SIZE as f32), 1.0),
            repaint,
            next,
            behind,
            moved.filter(|_| behind.is_some()),
        );
        surface.changed = changed.expect("it was drawn in regions");
        surface.frames += 1;
        surface.textures.swap(0, 1);
        let shown = surface.textures[0].clone();
        self.read_texture(&shown)
    }

    pub fn draw_in(
        &mut self,
        context: &Context,
        background: Color32,
        repaint: impl FnOnce(&beui_core::frame_output::WindowOutput) -> Repaint,
        paint: impl FnOnce(&Painter),
    ) -> beui_core::frame_output::FrameOutput {
        let output = context.run(|context| paint(&context.painter()));
        let repaint = repaint(output.main());
        self.renderer.prepare(
            &self.queue,
            output.main(),
            vec2(SIZE as f32, SIZE as f32),
            context.pixels_per_point(),
            repaint,
        );
        let load = match (self.cleared, repaint) {
            (true, Repaint::Region { .. }) => wgpu::LoadOp::Load,
            (true, _) if self.bounded => wgpu::LoadOp::Load,
            _ => wgpu::LoadOp::Clear(wgpu_color_in(self.format, background)),
        };
        self.cleared = true;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("beui test encoder"),
            });
        self.renderer.render(
            &self.device,
            &self.queue,
            &mut encoder,
            &self.view,
            (SIZE, SIZE),
            load,
        );
        self.queue.submit(Some(encoder.finish()));
        output
    }

    pub fn read(&self) -> Capture {
        self.read_texture(&self.texture)
    }

    fn read_texture(&self, texture: &wgpu::Texture) -> Capture {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("beui test readback"),
            size: (SIZE * SIZE * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("beui test readback encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the device never finished the frame");
        let pixels = buffer.slice(..).get_mapped_range().unwrap().to_vec();
        Capture { pixels }
    }
}

const SHADER: &str = r"
struct Placement {
    rect: vec4<f32>,
    screen: vec2<f32>,
    padding: vec2<f32>,
};

@group(0) @binding(0) var<uniform> placement: Placement;

fn corner(index: u32) -> vec2<f32> {
    let right = index == 1u || index == 4u || index == 5u;
    let bottom = index == 2u || index == 3u || index == 5u;
    return vec2<f32>(select(0.0, 1.0, right), select(0.0, 1.0, bottom));
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let point = mix(placement.rect.xy, placement.rect.zw, corner(index));
    return vec4<f32>(
        point / placement.screen * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0),
        0.0,
        1.0,
    );
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 1.0, 0.0, 1.0);
}
";

const PLACEMENT_BYTES: u64 = 32;

struct Patch {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    placement: wgpu::Buffer,
}

/// Shows a texture over its rect, as the host's drawings show a surface.
pub struct Shows {
    texture: wgpu::Texture,
    quads: be_lib_texture_quad::Quads,
}

impl Shows {
    pub fn new(texture: wgpu::Texture) -> Self {
        Self {
            texture,
            quads: Default::default(),
        }
    }
}

impl Draw for Shows {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let quad = be_lib_texture_quad::Quad {
            rect: at.rect,
            clip: at.clip,
            ..Default::default()
        };
        let pipelines = be_lib_texture_quad::Pipelines::of(device, at.renderer);
        let texture = pipelines.bind(&self.texture);
        let screen = [at.screen.x, at.screen.y];
        self.quads
            .prepare(&pipelines, queue, at.format, screen, [(&texture, quad)]);
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {
        self.quads.paint(pass);
    }
}

#[derive(Default)]
pub struct Green(RefCell<Option<Patch>>);

impl Draw for Green {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let mut held = self.0.borrow_mut();
        let patch = held.get_or_insert_with(|| Patch::new(device, at.format));
        let mut placement = [0.0_f32; 8];
        placement[..4].copy_from_slice(&at.rect);
        placement[4] = at.screen.x;
        placement[5] = at.screen.y;
        queue.write_buffer(&patch.placement, 0, bytemuck::cast_slice(&placement));
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, at: DrawAt) {
        let held = self.0.borrow();
        let Some(patch) = held.as_ref() else {
            return;
        };
        let left = at.clip[0].max(at.rect[0]).max(0.0) as u32;
        let top = at.clip[1].max(at.rect[1]).max(0.0) as u32;
        let right = at.clip[2].min(at.rect[2]).min(at.screen.x) as u32;
        let bottom = at.clip[3].min(at.rect[3]).min(at.screen.y) as u32;
        pass.set_scissor_rect(left, top, right - left, bottom - top);
        pass.set_pipeline(&patch.pipeline);
        pass.set_bind_group(0, &patch.bind_group, &[]);
        pass.draw(0..6, 0..1);
    }
}

impl Patch {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("beui test patch"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("beui test patch"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let placement = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("beui test patch placement"),
            size: PLACEMENT_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("beui test patch"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: placement.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            bind_group,
            placement,
        }
    }
}

pub fn texture_of(target: &Target, width: u32, texels: &[[u8; 4]]) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width,
        height: texels.len() as u32 / width,
        depth_or_array_layers: 1,
    };
    let texture = target.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("beui test picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    target.queue.write_texture(
        texture.as_image_copy(),
        texels.as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(size.height),
        },
        size,
    );
    texture
}

/// `texture` as painters take it.
pub fn shown(texture: wgpu::Texture) -> beui_core::pictured::TextureImage {
    let size = [texture.width(), texture.height()];
    beui_core::pictured::TextureImage::new(std::rc::Rc::new(texture), size, 1)
}

pub fn paint_quad(target: &Target, texture: &wgpu::Texture, quad: be_lib_texture_quad::Quad) {
    let pipelines = be_lib_texture_quad::Pipelines::new(&target.device);
    let mut encoder = target
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    pipelines.paint(
        &target.queue,
        &mut encoder,
        &target.view,
        target.format,
        (SIZE, SIZE),
        &pipelines.bind(texture),
        quad,
    );
    target.queue.submit([encoder.finish()]);
}
