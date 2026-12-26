use super::*;
use beui_core::base::embed::EmbedSlot;
use beui_core::current::with_document;
use beui_view::primitives::*;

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

/// A hole in a see-through group clears the group's own shapes, and as much of what is beneath
/// as the group is opaque. One after the group cuts through both.
#[test]
fn a_hole_in_a_see_through_group_erases_as_much_as_the_group_shows() {
    let ground = Color32::from_rgb(20, 40, 90);
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::TRANSPARENT}>
                <Frame padding={Sides::all(8.0)}>
                    <Frame opacity=0.5>
                        <Frame fill=Color32::WHITE radius=0.0 padding={Sides::all(8.0)}>
                            <Hole />
                        </Frame>
                    </Frame>
                </Frame>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    target.draw_in(
        &context,
        Color32::TRANSPARENT,
        |_| Repaint::Everything,
        |painter| {
            painter.rect_filled(everything(), 0.0, ground);
            document.show(painter.ctx(), everything());
            painter.punch(Rect::from_min_max(pos2(4.0, 40.0), pos2(30.0, 60.0)), 0.0);
        },
    );
    let shown = target.read();
    let near = |x: u32, y: u32, expected: [u8; 4]| {
        let got = shown.pixel(x, y);
        let off = got
            .iter()
            .zip(expected)
            .map(|(got, expected)| got.abs_diff(expected));
        assert!(
            off.max() <= Some(1),
            "{got:?}, not {expected:?}, at ({x}, {y})"
        );
    };
    near(4, 4, [20, 40, 90, 255]);
    near(12, 30, [138, 148, 173, 255]);
    near(32, 30, [10, 20, 45, 128]);
    near(12, 50, [0; 4]);
    near(24, 44, [0; 4]);
}
