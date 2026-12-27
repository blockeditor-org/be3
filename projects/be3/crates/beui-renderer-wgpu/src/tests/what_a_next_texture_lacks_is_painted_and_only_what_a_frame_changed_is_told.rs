use super::*;
use beui_core::pixels::Shift;
use beui_view::primitives::*;
use beui_view::reactive::*;

use crate::behind::copies;

const PAGE: Color32 = Color32::from_rgb(14, 17, 23);
/// A phone's.
const SCALE: f32 = 2.625;
const BLOCK: f32 = 7.3;

/// Three blocks side by side, each of its own colour.
fn blocks() -> (Document, Signal<[u8; 3]>) {
    let held = Rc::new(std::cell::Cell::new(None));
    let document = build({
        let held = held.clone();
        move || {
            let shades = create_signal([40; 3]);
            held.set(Some(shades));
            view! {
                <Root clear_color={PAGE}>
                    <List spacing=0.0>
                        <ForEach value={vec![0_usize, 1, 2]}>|block: usize|
                            <Frame
                                width=BLOCK
                                height=BLOCK
                                fill={Prop::dynamic(move || {
                                    Color32::from_rgb(shades.get()[block], 90, 60)
                                })}
                            />
                        </ForEach>
                    </List>
                </Root>
            }
        }
    });
    (document, held.get().expect("the blocks are built"))
}

/// A surface's two textures can't be copied to here, so a frame that copied would be refused.
#[test]
fn what_a_next_texture_lacks_is_painted_and_only_what_a_frame_changed_is_told() {
    let Target {
        device,
        queue,
        mut renderer,
        ..
    } = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let mut whole = Renderer::new(renderer.resources());
    let mut textures: [wgpu::Texture; 3] = std::array::from_fn(|_| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("beui test surface"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    });
    let (mut document, shades) = blocks();
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.set_pixels_per_point(SCALE);
    let screen = vec2(SIZE as f32, SIZE as f32);
    let frame = Rect::from_min_size(Pos2::ZERO, screen / SCALE);
    let everything = Repaint::Region {
        region: frame.into(),
        background: PAGE,
    };
    let block = (BLOCK * SCALE).ceil() as u32 + 1;
    let mut lacks = Vec::new();
    // Each texture whole, then a block a frame, so that the next always lacks another block's.
    for step in 0..9_u8 {
        let mut now = shades.get_untracked();
        now[usize::from(step) % 3] = 60 + 20 * step;
        shades.set(now);
        let output = context.run(|context| document.show(context, frame));
        let output = output.main();
        let [shown, next, drawn_whole] = &textures;
        let behind = (step >= 2).then_some(crate::Behind {
            shown,
            lacks: &lacks,
        });
        let repaint = match behind {
            Some(_) => output.repaint(PAGE),
            None => everything,
        };
        let changed = renderer
            .draw_onto(
                &device,
                &queue,
                output,
                (screen, SCALE),
                repaint,
                next,
                behind,
                None,
            )
            .expect("it was drawn in regions");
        whole.draw_onto(
            &device,
            &queue,
            output,
            (screen, SCALE),
            everything,
            drawn_whole,
            None,
            None,
        );
        let [surface, right] = [next, drawn_whole].map(|texture| {
            let alpha = be_lib_texture_readback::Alpha::Kept;
            let read = be_lib_texture_readback::read(&device, &queue, texture, alpha);
            read.expect("the texture is read").rgba
        });
        assert!(
            surface == right,
            "frame {step} shows what it does drawn whole"
        );
        if step >= 2 {
            assert!(
                changed
                    .iter()
                    .all(|[_, _, width, height]| *width <= block && *height <= block),
                "frame {step} changed one block, not what its texture lacked too: {changed:?}"
            );
        }
        lacks = changed;
        textures.swap(0, 1);
    }

    // What a scroll moved is copied, but for what is painted over it.
    let fling = Shift {
        from: [0, 10, 100, 90],
        to: [0, 0, 100, 90],
    };
    assert_eq!(
        copies(fling, &[[0, 90, 100, 10]]).collect::<Vec<_>>(),
        [fling]
    );
    assert_eq!(copies(fling, &[[0, 0, 100, 100]]).count(), 0);
    assert_eq!(copies(fling, &[[0, 40, 100, 20]]).count(), 2);
}
