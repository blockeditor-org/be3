//! A picture drawn as a guest draws a surface, beside the same frames drawn whole.

use std::cell::Cell;
use std::ops::Range;
use std::time::Duration;

use super::*;
use beui_components_styled as styled;
use beui_core::frame_output::WindowOutput;
use beui_types::Extent;

pub(super) const PAGE: Color32 = Color32::from_rgb(14, 17, 23);
/// A phone's.
pub(super) const SCALE: f32 = 2.625;
pub(super) const PIXELS: (u32, u32) = (420, 640);

/// A device, and a picture on it drawn as a guest draws a surface: on two textures in turn, each
/// frame painting only what changed.
pub(super) struct Picture {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub(super) renderer: Renderer,
    pub(super) whole: Renderer,
    textures: [wgpu::Texture; 3],
    changed: Option<Vec<[u32; 4]>>,
    pub(super) frames: usize,
    /// What it is drawn on.
    pub(super) background: Color32,
}

impl Picture {
    pub(super) fn new() -> Self {
        let Target {
            device,
            queue,
            renderer,
            ..
        } = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let whole = Renderer::new(renderer.resources());
        let textures = std::array::from_fn(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("beui test picture"),
                size: wgpu::Extent3d {
                    width: PIXELS.0,
                    height: PIXELS.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        Self {
            device,
            queue,
            renderer,
            whole,
            textures,
            changed: None,
            frames: 0,
            background: PAGE,
        }
    }

    /// Draws a frame, and answers whether it copied what a scroll moved.
    pub(super) fn draw(&mut self, output: &WindowOutput) -> bool {
        let screen = vec2(PIXELS.0 as f32, PIXELS.1 as f32);
        let everything = Repaint::Region {
            region: Rect::from_min_size(Pos2::ZERO, screen / SCALE).into(),
            background: self.background,
        };
        let [shown, next, whole] = &self.textures;
        let lacks = self.changed.take().unwrap_or_default();
        let behind = (self.frames >= 2).then_some(crate::Behind {
            shown,
            lacks: &lacks,
        });
        let (repaint, moved) = output.repaint_moving(self.background);
        let repaint = match (behind, repaint) {
            (Some(_), Repaint::Region { .. }) => repaint,
            _ => everything,
        };
        let moved = moved.filter(|_| behind.is_some());
        self.changed = self.renderer.draw_onto(
            &self.device,
            &self.queue,
            output,
            (screen, SCALE),
            repaint,
            next,
            behind,
            moved,
        );
        self.whole.draw_onto(
            &self.device,
            &self.queue,
            output,
            (screen, SCALE),
            everything,
            whole,
            None,
            None,
        );
        self.textures.swap(0, 1);
        self.frames += 1;
        moved.is_some()
    }

    /// The pixels the picture shows, and those of the last frame drawn whole.
    pub(super) fn read(&self) -> [Vec<u8>; 2] {
        [0, 2].map(|at| {
            let texture = &self.textures[at];
            let alpha = be_lib_texture_readback::Alpha::Kept;
            let read = be_lib_texture_readback::read(&self.device, &self.queue, texture, alpha);
            read.expect("the picture is read").rgba
        })
    }
}

/// Draws each frame that changes something of a glass sheet with a disabled row coming in from below
/// and leaving, twice, on a surface of its own, and names it. The row lies on a fill if `covered`, so that it
/// needs a layer.
pub(super) fn a_sheet_rising_and_leaving(covered: bool, mut draw: impl FnMut(&WindowOutput, &str)) {
    let held = Rc::new(Cell::new(None));
    let fill = match covered {
        true => Color32::from_rgb(40, 60, 120),
        false => Color32::TRANSPARENT,
    };
    let mut document = build({
        let held = held.clone();
        move || {
            let open = create_signal(false);
            held.set(Some(open));
            view! {
                <Root clear_color={Color32::TRANSPARENT}>
                    <styled::ModalSheet
                        open
                        detent=styled::Detent::Fit
                        on_dismiss={move || open.set(false)}
                    >
                        <List spacing=0.0>
                            <ForEach value={vec![false, true]}>|disabled: bool|
                                <Frame
                                    height={Extent::px(24.0)}
                                    opacity={if disabled { 0.5 } else { 1.0 }}
                                    fill
                                >
                                    <Text>{"Kept"}</Text>
                                </Frame>
                            </ForEach>
                        </List>
                    </styled::ModalSheet>
                </Root>
            }
        }
    });
    let open = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.set_pixels_per_point(SCALE);
    context
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some("glass"));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(PIXELS.0 as f32, PIXELS.1 as f32) / SCALE);
    let mut now = context.clock().frame_time();
    let mut drawn = 0;
    for shown in [false, true, false, true, false] {
        open.set(shown);
        for frame in 0..60 {
            now += Duration::from_millis(8);
            let output = context.run_with(Vec::new(), now, |context| {
                document.show(context, screen);
            });
            if output.main().damaged().is_some() {
                drawn += 1;
                draw(output.main(), &format!("frame {frame}, open: {shown}"));
            }
        }
    }
    assert!(drawn > 40, "it moves: {drawn}");
}

/// Numbers that look random, the same on each run.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % end
    }
}

/// Where the pictures differ: how many pixels, by how much at most, and the first and last row.
/// Text on a fade's ramp, in the rows `ramps`, rounds up to two steps apart by what of the ramp is
/// painted with it; everything else is the same.
pub(super) fn differing([shown, whole]: &[Vec<u8>; 2], ramps: &[Range<usize>]) -> Option<String> {
    let row = PIXELS.0 as usize * 4;
    let apart = |at: usize| shown[at].abs_diff(whole[at]);
    let wrong: Vec<usize> = (0..whole.len())
        .filter(|at| {
            let on_ramp = ramps.iter().any(|rows| rows.contains(&(at / row)));
            apart(*at) > if on_ramp { 2 } else { 0 }
        })
        .collect();
    let (first, last) = (wrong.first()?, wrong.last()?);
    let most = wrong.iter().map(|at| apart(*at)).max()?;
    let left = wrong.iter().map(|at| at % row / 4).min()?;
    let right = wrong.iter().map(|at| at % row / 4).max()?;
    Some(format!(
        "{} bytes by up to {most}, rows {} to {}, columns {left} to {right}",
        wrong.len(),
        first / row,
        last / row
    ))
}
