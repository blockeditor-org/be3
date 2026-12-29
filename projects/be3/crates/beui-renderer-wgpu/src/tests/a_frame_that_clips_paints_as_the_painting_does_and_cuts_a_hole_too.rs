use super::*;
use beui_view::reactive::{Draw, Painter};
use std::cell::Cell;
use std::rc::Rc;

const BOX: Sides = Sides {
    left: 8.0,
    top: 8.0,
    right: 8.0,
    bottom: 8.0,
};

/// A round frame that clips what is larger than it, drawn on the GPU and rasterized from the same
/// frame's painting: whole, after what it holds changes colour in part, and once it clips no more.
#[test]
fn a_frame_that_clips_paints_as_the_painting_does_and_cuts_a_hole_too() {
    let [drawn, changed, unclipped] = drawn(1.0, Vec2::ZERO);
    assert_eq!(drawn.pixel(9, 9), [0, 0, 0, 255], "cut by its corner");
    assert_eq!(drawn.pixel(9, 32), [0, 0, 255, 255], "within it");
    assert_eq!(drawn.pixel(60, 32), [0, 0, 0, 255], "past its side");
    assert_eq!(changed.pixel(50, 32), [0, 255, 0, 255]);
    assert_eq!(changed.pixel(54, 54), [0, 0, 0, 255], "cut by its corner");
    assert_eq!(unclipped.pixel(60, 32), [0, 255, 0, 255], "cut no more");
    // Between pixels, but for what puts it on them.
    self::drawn(1.5, vec2(1.3, 0.45));

    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let hole: Draw = Rc::new(|painter: &Painter, rect: Rect| painter.punch(rect, 0.0));
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::TRANSPARENT}>
                <Frame padding=BOX>
                    <Frame clip=true radius=20.0>
                        <Drawing draw={hole.clone()} />
                    </Frame>
                </Frame>
            </Root>
        }
    });
    target.draw_in(
        &context,
        Color32::TRANSPARENT,
        |_| Repaint::Everything,
        |painter| {
            painter.rect_filled(everything(), 0.0, Color32::WHITE);
            document.show(painter.ctx(), everything());
        },
    );
    let drawn = target.read();
    assert_eq!(drawn.pixel(9, 9), [255; 4], "its corner is no hole");
    assert_eq!(drawn.pixel(32, 32), [0; 4]);
}

/// The frame at `scale`, `moved` by some points, each time as its painting has it.
fn drawn(scale: f32, moved: Vec2) -> [Capture; 3] {
    let held = Rc::new(Cell::new(None));
    let mut document = build({
        let held = held.clone();
        move || {
            let color = create_signal(Color32::from_rgb(255, 0, 0));
            let clip = create_signal(true);
            held.set(Some((color, clip)));
            view! {
                <Root clear_color={Color32::BLACK}>
                    <Frame padding=BOX>
                        <Frame clip radius=20.0 fill={Color32::WHITE} translate={moved}>
                            <List direction=Direction::Horizontal spacing=0.0>
                                <Frame width=16.0 fill={Color32::from_rgb(0, 0, 255)} />
                                <Frame width=16.0 />
                                <Frame width=60.0 fill={color} />
                            </List>
                        </Frame>
                    </Frame>
                </Root>
            }
        }
    });
    let (color, clip) = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.set_pixels_per_point(scale);
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let mut draw = |whole: bool| {
        let output = target.draw_in(
            &context,
            Color32::BLACK,
            |output| match whole {
                true => Repaint::Everything,
                false => output.repaint(Color32::BLACK),
            },
            |painter| document.show(painter.ctx(), everything().scaled(scale.recip())),
        );
        let painting = beui_core::painting::painting(
            output.main(),
            vec2(SIZE as f32, SIZE as f32) / scale,
            scale,
            Color32::BLACK,
            beui_core::painting::Punches::Shown,
        )
        .expect("the frame paints");
        let expected = beui_paint_raster::rasterize(&painting.frame, [0, 0, 0, 255], |key| {
            painting.textures.get(&key)
        })
        .expect("the painting rasterizes");
        let drawn = target.read();
        for (y, x) in (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (y, x))) {
            let want = expected.rgba[(y * SIZE + x) as usize];
            let got = drawn.pixel(x, y);
            let near = want
                .iter()
                .zip(got)
                .all(|(want, got)| want.abs_diff(got) <= 3);
            assert!(
                near,
                "{scale}: at ({x}, {y}) the GPU drew {got:?} and not {want:?}"
            );
        }
        drawn
    };

    let first = draw(true);
    color.set(Color32::from_rgb(0, 255, 0));
    let changed = draw(false);
    clip.set(false);
    [first, changed, draw(false)]
}
