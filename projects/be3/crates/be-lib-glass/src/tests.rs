use super::*;
use be_lib_geometry::{pos2, vec2};

const SIZE: (u32, u32) = (256, 192);

/// A device whose picture is drawn and read back.
struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    glass: Glass,
}

type Pixels = Vec<[u8; 4]>;

fn at(pixels: &Pixels, x: u32, y: u32) -> [u8; 4] {
    pixels[(y * SIZE.0 + x) as usize]
}

fn bench() -> Bench {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("no graphics adapter is available");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("the adapter gives a device");
    let glass = Glass::new(&device, None);
    Bench {
        device,
        queue,
        glass,
    }
}

fn pane(x: f32, y: f32, width: f32, height: f32, look: GlassLook) -> GlassPane {
    GlassPane {
        rect: Rect::from_min_size(pos2(x, y), vec2(width, height)),
        radii: [8.0; 4],
        look,
    }
}

fn slab(panes: Vec<GlassPane>) -> GlassSlab {
    GlassSlab {
        hang: hang(&panes),
        panes,
        clip: EVERYWHERE,
        opacity: 1.0,
    }
}

fn plate() -> GlassLook {
    GlassLook {
        plate: Some([30, 60, 90]),
        ..GlassLook::CLEAR
    }
}

fn frosted() -> GlassLook {
    GlassLook {
        frost: 0.085,
        ..GlassLook::CLEAR
    }
}

/// The edge on `side` of a page as high as the picture, 2 wide from `left`.
fn page_edge(left: f32, side: GlassSide) -> GlassPane {
    let look = GlassLook {
        only: Some(side),
        hang: GlassHang::Page(0.0),
        ..plate()
    };
    GlassPane {
        radii: [0.0; 4],
        ..pane(left, 0.0, 2.0, SIZE.1 as f32, look)
    }
}

/// Frost that scatters light so far that its samples are read at once.
fn hoary() -> GlassLook {
    GlassLook {
        frost: 0.3,
        ..GlassLook::CLEAR
    }
}

/// White on the left, black on the right.
fn halves(x: u32, _: u32) -> [u8; 4] {
    match x < SIZE.0 / 2 {
        true => [255; 4],
        false => [0, 0, 0, 255],
    }
}

impl Bench {
    /// What `slabs` look like over `behind`, drawn within `damage`.
    fn drawn_within(
        &self,
        behind: impl Fn(u32, u32) -> [u8; 4],
        slabs: &[GlassSlab],
        damage: Rect,
    ) -> Pixels {
        let picture = self.glass.picture(SIZE);
        // The picture is copied into, so by way of one that may be.
        let pixels: Vec<u8> = (0..SIZE.1)
            .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
            .flat_map(|(x, y)| behind(x, y))
            .collect();
        let whole = wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        };
        let source = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: whole,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pixels,
        );
        let mut encoder = self.device.create_command_encoder(&Default::default());
        wgpu::util::TextureBlitter::new(&self.device, FORMAT).copy(
            &self.device,
            &mut encoder,
            &source.create_view(&Default::default()),
            picture.view(),
        );
        let laid = self.glass.lay(slabs, SIZE, 1.0);
        for slab in 0..slabs.len() {
            let seen = damage.expand(REACH).intersect(EVERYWHERE);
            self.glass.keep(&mut encoder, &picture, &[seen]);
            self.glass.halve(&mut encoder, &picture, &laid, &[seen]);
            self.glass
                .draw(&mut encoder, &picture, &laid, slab, &[damage]);
        }
        let read = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE.0 * SIZE.1 * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            picture.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE.0 * 4),
                    rows_per_image: None,
                },
            },
            whole,
        );
        self.queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |mapped| {
            mapped.expect("the picture is read")
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the picture is drawn");
        let bytes = read
            .slice(..)
            .get_mapped_range()
            .expect("the picture is mapped");
        bytes
            .chunks_exact(4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect()
    }

    fn drawn(&self, behind: impl Fn(u32, u32) -> [u8; 4], slabs: &[GlassSlab]) -> Pixels {
        self.drawn_within(behind, slabs, EVERYWHERE)
    }
}

const EYE: Eye = Eye {
    size: vec2(SIZE.0 as f32, SIZE.1 as f32),
    pixels_per_point: 1.0,
};

const EVERYWHERE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(SIZE.0 as f32, SIZE.1 as f32),
};

mod a_bar_cut_within_its_round_ends_keeps_its_outline;
mod a_faded_slab_lets_what_it_lies_on_through;
mod a_frosted_edge_is_as_frosted_as_the_face_beside_it;
mod a_light_themes_glass_is_told_from_its_page_on_every_side;
mod a_pane_is_cut_by_the_pieces_that_lie_across_it;
mod a_part_drawn_alone_is_as_it_is_in_the_whole;
mod a_piece_far_from_another_looks_as_it_does_without_it;
mod a_plate_shows_its_own_colour_and_leaves_what_is_outside_it_alone;
mod a_round_piece_across_a_square_pane_stays_round;
mod a_slab_shows_the_sides_that_face_the_middle_with_their_round_corners;
mod a_slab_with_no_panes_draws_nothing;
mod a_stain_keeps_white_dark_and_black_light_enough_to_read_on;
mod black_behind_glass_that_does_not_reflect_stays_black;
mod clear_glass_shows_what_is_behind_it;
mod everything_shows_through_a_slab_but_the_insides_of_its_plates;
mod frost_read_at_once_is_as_it_is_ray_by_ray;
mod frost_softens_an_edge_that_clear_glass_keeps_sharp;
mod glass_looks_as_it_does_whatever_is_further_from_it_than_it_reaches;
mod glass_over_the_edge_of_a_page_stays_as_it_is;
mod glass_shows_the_plate_of_the_slab_under_it;
mod text_on_a_windows_frame_can_be_read_whatever_shows_through_it;
mod the_edge_of_a_page_shows_its_side_and_leaves_the_page_alone;
mod the_narrow_end_of_a_round_bar_has_the_bars_curve;
