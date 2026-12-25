use super::*;
use be_lib_geometry::{pos2, vec2};
use be_lib_ui_types::glass::GlassLook;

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
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .expect("no graphics adapter is available");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("the adapter gives a device");
    let glass = Glass::new(&device);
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

/// White on the left, black on the right.
fn halves(x: u32, _: u32) -> [u8; 4] {
    match x < SIZE.0 / 2 {
        true => [255; 4],
        false => [0, 0, 0, 255],
    }
}

impl Bench {
    /// What `slabs` look like over `behind`, drawn within each of `damages` in turn.
    fn drawn_within(
        &self,
        behind: impl Fn(u32, u32) -> [u8; 4],
        slabs: &[Vec<GlassPane>],
        damage: [f32; 4],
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
            self.glass.draw(&mut encoder, &picture, &laid, slab, damage);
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
        let bytes = read.slice(..).get_mapped_range().expect("the picture is mapped");
        bytes
            .chunks_exact(4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect()
    }

    fn drawn(&self, behind: impl Fn(u32, u32) -> [u8; 4], slabs: &[Vec<GlassPane>]) -> Pixels {
        self.drawn_within(behind, slabs, EVERYWHERE)
    }
}

const EVERYWHERE: [f32; 4] = [0.0, 0.0, 1e6, 1e6];

#[test]
fn a_plate_shows_its_own_colour_and_leaves_what_is_outside_it_alone() {
    let pixels = bench().drawn(halves, &[vec![pane(40.0, 40.0, 160.0, 100.0, plate())]]);
    assert_eq!(at(&pixels, 120, 90), [30, 60, 90, 255]);
    assert_eq!(at(&pixels, 20, 90), [255; 4]);
    assert_eq!(at(&pixels, 220, 90), [0, 0, 0, 255]);
}

#[test]
fn clear_glass_shows_what_is_behind_it() {
    let pixels = bench().drawn(
        halves,
        &[vec![pane(40.0, 40.0, 176.0, 100.0, GlassLook::CLEAR)]],
    );
    assert!(at(&pixels, 80, 90)[1] > 180, "{:?}", at(&pixels, 80, 90));
    assert!(at(&pixels, 180, 90)[1] < 90, "{:?}", at(&pixels, 180, 90));
}

#[test]
fn frost_softens_an_edge_that_clear_glass_keeps_sharp() {
    let bench = bench();
    let contrast = |look| {
        let pixels = bench.drawn(halves, &[vec![pane(20.0, 40.0, 216.0, 100.0, look)]]);
        (1..SIZE.0)
            .filter(|x| (60..196).contains(x))
            .map(|x| at(&pixels, x, 90)[1].abs_diff(at(&pixels, x - 1, 90)[1]))
            .max()
    };
    let (clear, frosted) = (contrast(GlassLook::CLEAR), contrast(frosted()));
    assert!(clear > Some(60), "{clear:?}");
    assert!(frosted < Some(40), "{frosted:?}");
}

#[test]
fn a_stain_keeps_white_dark_and_black_light_enough_to_read_on() {
    let bench = bench();
    let through = |stain| {
        let look = GlassLook { stain, ..frosted() };
        let pixels = bench.drawn(halves, &[vec![pane(8.0, 40.0, 240.0, 100.0, look)]]);
        (at(&pixels, 40, 90)[1], at(&pixels, 216, 90)[1])
    };
    let (white, _) = through(GlassStain::AtMost(0.085));
    assert!(white < 120, "{white}");
    let (_, black) = through(GlassStain::AtLeast(0.44));
    assert!(black > 150, "{black}");
}

#[test]
fn black_behind_glass_that_does_not_reflect_stays_black() {
    let look = GlassLook {
        stain: GlassStain::AtMost(0.085),
        reflects: false,
        ..frosted()
    };
    let pixels = bench().drawn(
        |_, _| [0, 0, 0, 255],
        &[vec![pane(40.0, 40.0, 160.0, 100.0, look)]],
    );
    assert_eq!(at(&pixels, 120, 90), [0, 0, 0, 255]);
}

#[test]
fn glass_shows_the_plate_of_the_slab_under_it() {
    let pixels = bench().drawn(
        halves,
        &[
            vec![pane(20.0, 20.0, 216.0, 150.0, plate())],
            vec![pane(60.0, 60.0, 120.0, 60.0, GlassLook::CLEAR)],
        ],
    );
    let [red, green, blue, _] = at(&pixels, 120, 90);
    assert!(red < green && green < blue && blue < 130, "{red} {green} {blue}");
}

#[test]
fn a_part_drawn_alone_is_as_it_is_in_the_whole() {
    let bench = bench();
    let slabs = [vec![pane(20.0, 40.0, 216.0, 100.0, frosted())]];
    let whole = bench.drawn(halves, &slabs);
    let part = bench.drawn_within(halves, &slabs, [100.0, 60.0, 150.0, 110.0]);
    for (x, y) in [(101, 61), (128, 90), (148, 108)] {
        let (one, other) = (at(&whole, x, y), at(&part, x, y));
        assert!(
            one.iter().zip(other).all(|(one, other)| one.abs_diff(other) < 4),
            "{one:?} {other:?}"
        );
    }
    assert_eq!(at(&part, 60, 90), [255; 4]);
}

#[test]
fn a_slab_with_no_panes_draws_nothing() {
    let pixels = bench().drawn(halves, &[Vec::new()]);
    assert_eq!(at(&pixels, 120, 90), [255; 4]);
}
