use std::rc::Rc;

use be_lib_window_system::app::Setup;
use be_sdk::driver::{Damage, Surface};
use beui_core::context::RendererInfo;
use beui_core::display::Layer;
use beui_core::frame_output::{Moved, WindowOutput};
use beui_core::painter::Shape;
use beui_runner::renderer::Renderer;
use beui_types::Color32;
use beui_types::geometry::Region;
use beui_types::{Rect, Rotation, Vec2, pos2, vec2};

#[cfg(target_arch = "wasm32")]
use be_lib_window_system::platform::Lost;
#[cfg(target_arch = "wasm32")]
use be_sdk::{PaintTarget, SurfaceGpu, SurfaceRect};
#[cfg(target_arch = "wasm32")]
use beui_renderer_wgpu::Repaint;
#[cfg(target_arch = "wasm32")]
use beui_types::Pos2;

/// The loss of `device`, the app's: watched once, by the device's one lost callback, which the
/// guest calls when the host reports the device lost.
#[cfg(target_arch = "wasm32")]
fn watched(device: &wgpu::Device) -> Lost {
    thread_local! {
        static WATCHED: std::cell::RefCell<Option<(wgpu::Device, Lost)>> =
            const { std::cell::RefCell::new(None) };
    }
    WATCHED.with(|watched| {
        let mut watched = watched.borrow_mut();
        match &*watched {
            Some((on, lost)) if on == device => lost.clone(),
            _ => {
                let lost = beui_renderer_wgpu::watch_loss(device);
                *watched = Some((device.clone(), lost.clone()));
                lost
            }
        }
    })
}

#[derive(Default)]
pub(crate) struct Painter {
    look: Option<(f32, Vec2, Color32)>,
    /// Where the view was erased when last taken (`erased_under`), in its points.
    erased: Vec<Rect>,
    output: Option<WindowOutput>,
    #[cfg(target_arch = "wasm32")]
    renderer: Option<beui_renderer_wgpu::Renderer>,
}

impl Painter {
    pub(crate) fn output(&self) -> Option<&WindowOutput> {
        self.output.as_ref()
    }
}

/// Takes a view's output for painting. `overlays` are the rects its overlays paint, in the
/// window's points: the host draws those parts of the view above its children and the windows it
/// opens, so the view's clear color is erased under them (the host backs the view with that color
/// itself, `FrameReport::backdrop`) and an overlay brings only what is drawn there, never an opaque
/// rectangle around its rounded corners or through its fade.
pub(crate) fn note(
    surface: &mut Surface<Painter>,
    output: &WindowOutput,
    by: Vec2,
    overlays: &[Rect],
) {
    let output = erased_under(shifted(output, by), overlays, by);
    let background: beui_types::Color32 = output.window.appearance.clear_color.into();
    let look = (output.pixels_per_point, by, background);
    let painter = &mut surface.painter;
    let moved = painter.look.as_ref() != Some(&look);
    painter.look = Some(look);
    let erased: Vec<Rect> = overlays.iter().map(|rect| rect.translate(-by)).collect();
    let uncovered = !moved && painter.erased != erased;
    // The view is erased under its overlays (`erased_under`), which a copy would carry.
    let shift = output.moved().filter(|shift| {
        let area = shift.from.union(shift.to());
        !uncovered && !erased.iter().any(|erased| erased.intersects(area))
    });
    // Where it is no longer erased it shows its clear color again, though nothing drawn changed
    // there.
    let damaged = match (uncovered, output.damaged()) {
        (false, damaged) => damaged,
        (true, None) if output.changed => None,
        (true, damaged) => {
            let mut damaged = damaged.unwrap_or(Region::NOTHING);
            for rect in painter.erased.iter().chain(&erased) {
                damaged.add(*rect);
            }
            Some(damaged)
        }
    };
    painter.erased = erased;
    let damage = match (shift, damaged) {
        _ if moved => Some(Damage::Everything),
        // A scroll is copied on the texture, and only the rest painted.
        (Some(shift), _) if !output.damage.is_empty() => Some(Damage::Moved {
            region: output.damage,
            from: shift.from,
            by: shift.by,
        }),
        (_, Some(region)) => Some(Damage::Region(region)),
        (_, None) if output.changed => Some(Damage::Everything),
        (_, None) => None,
    };
    painter.output = Some(output);
    if let Some(damage) = damage {
        surface.damage(damage);
    }
}

/// What painting `damage` on a target of `size` pixels at `scale` does: the region it paints
/// (everything when none) and the move it copies first. Nothing when neither reaches the target,
/// which may be smaller than the view.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn planned(
    damage: Damage,
    size: (u32, u32),
    scale: f32,
) -> Option<(Option<Region>, Option<Moved>)> {
    let frame = Rect::from_min_size(
        beui_types::Pos2::ZERO,
        vec2(size.0 as f32, size.1 as f32) / scale,
    );
    let (region, shift) = match damage {
        Damage::Everything => return Some((None, None)),
        Damage::Region(region) => (region.clipped(frame), None),
        Damage::Moved { region, from, by } => {
            let shift = Moved { from, by };
            let lands = beui_core::pixels::shift_on(size, Vec2::ZERO, None, shift, scale);
            // What it brings in from past the target's edges is nowhere on the target to copy.
            let mut region = region;
            for past in [
                pos2(from.left().max(frame.right()), from.top()),
                pos2(from.left(), from.top().max(frame.bottom())),
            ] {
                region.add(Rect::from_min_max(past, from.max).translate(by));
            }
            (region.clipped(frame), lands.map(|_| shift))
        }
    };
    (!region.is_empty() || shift.is_some()).then_some((Some(region), shift))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn paint(
    painter: &mut Painter,
    gpu: &SurfaceGpu,
    target: &PaintTarget<'_>,
    (width, height): (u32, u32),
    damage: Damage,
) -> Option<Vec<SurfaceRect>> {
    let output = painter.output.as_ref()?;
    let scale = output.pixels_per_point;
    let (region, moved) =
        planned(damage, (width, height), scale).unwrap_or((Some(Region::NOTHING), None));
    let screen = vec2(width as f32, height as f32);
    let frame = Rect::from_min_size(Pos2::ZERO, screen / scale);
    let background = painter
        .look
        .map_or(Color32::TRANSPARENT, |(_, _, background)| background);
    let repaint = Repaint::Region {
        region: region.unwrap_or(Region::from(frame)),
        background,
    };
    let resources =
        beui_renderer_wgpu::Resources::shared(&gpu.device, gpu.format, &watched(&gpu.device));
    if painter
        .renderer
        .as_ref()
        .is_some_and(|renderer| !renderer.resources().same(&resources))
    {
        painter.renderer = None;
    }
    let renderer = painter
        .renderer
        .get_or_insert_with(|| beui_renderer_wgpu::Renderer::new(&resources));
    let changed = renderer.draw_onto(
        &gpu.device,
        &gpu.queue,
        output,
        (screen, scale),
        repaint,
        target.buffer,
        target.behind.map(|behind| beui_renderer_wgpu::Behind {
            shown: &behind.shown,
            lacks: &behind.lacks,
        }),
        moved,
    );
    Some(changed.map_or_else(
        || target.whole(),
        |changed| {
            changed
                .into_iter()
                .map(|[x, y, width, height]| SurfaceRect {
                    x,
                    y,
                    width,
                    height,
                })
                .collect()
        },
    ))
}

fn erased_under(output: WindowOutput, overlays: &[Rect], by: Vec2) -> WindowOutput {
    if overlays.is_empty() {
        return output;
    }
    let punches = overlays.iter().map(|rect| {
        Layer::Shape(Shape::Punch {
            rect: rect.translate(-by),
            corner_radius: 0.0,
            rotation: Rotation::NONE,
            clip: Rect::EVERYTHING,
        })
    });
    let layers = punches.chain(output.layers.iter().cloned()).collect();
    WindowOutput {
        layers: Rc::new(layers),
        ..output
    }
}

fn shifted(output: &WindowOutput, by: Vec2) -> WindowOutput {
    if by == Vec2::ZERO {
        return output.clone();
    }
    let layers = output
        .layers
        .iter()
        .map(|layer| match layer {
            Layer::Display(at, display) => Layer::Display(*at - by, Rc::clone(display)),
            layer => layer.clone(),
        })
        .collect();
    let mut damage = Region::NOTHING;
    for rect in output.damage.rects() {
        damage.add(rect.translate(-by));
    }
    WindowOutput {
        layers: Rc::new(layers),
        damage,
        moved: output.moved.map(|moved| Moved {
            from: moved.from.translate(-by),
            by: moved.by,
        }),
        ..output.clone()
    }
}

pub(crate) struct ModuleRenderer;

impl Renderer for ModuleRenderer {
    fn info(&self) -> RendererInfo {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = be_sdk::surface_gpu() {
            return RendererInfo {
                rows: vec![("Surface format", format!("{:?}", gpu.format))],
            };
        }
        RendererInfo { rows: Vec::new() }
    }

    fn provide(&self, _setup: &mut Setup) {
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = be_sdk::surface_gpu() {
            _setup.provide(beui_renderer_wgpu::present::GpuSetup {
                lost: watched(&gpu.device),
                device: gpu.device,
                queue: gpu.queue,
                format: gpu.format,
            });
        }
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(1.0, 1.0))
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        false
    }

    fn note(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) {}

    fn present(&mut self, _background: Color32) -> bool {
        false
    }
}
