use be_lib_stable_hash::HashSet;
use be_sdk_api::{
    EditorInstanceId, ScreenEffects, ScreenId, ScreenLayout, ScreenPlacement, ViewId,
};
use std::time::Duration;

use crate::cooldown::Cooldown;

use crate::app::PaintTarget;
use crate::screens::Screens;

#[derive(Default)]
pub(crate) struct Panes {
    repainting: HashSet<EditorInstanceId>,
    unpainted: HashSet<EditorInstanceId>,
    previews: Cooldown,
    settling: HashSet<u32>,
    /// The screens last painted while what they show still waited for something.
    loading: HashSet<ScreenId>,
    /// The views whose old picture was cleared as they painted nothing, which is said once of each.
    blanked: HashSet<(EditorInstanceId, ViewId)>,
}

pub(crate) struct Ran {
    pub(crate) repaint: Option<Duration>,
    pub(crate) animating: bool,
    pub(crate) input_waiting: bool,
    pub(crate) painting: Vec<ScreenPlacement>,
    /// The screens of `painting` painted while what they show still waited for something.
    pub(crate) loading: Vec<ScreenId>,
    pub(crate) failed: Vec<ScreenId>,
    pub(crate) empty: Vec<ScreenId>,
    /// What those of `painting` that lie on effects lie on.
    pub(crate) effects: Vec<ScreenEffects>,
}

/// The most frames `Panes::take_in` runs, so an app that always has input waiting is put away all
/// the same: what is typed into a window a frame has yet to open takes two, and a long text typed
/// at once one for each part of it a frame hears (beui's 64 keys).
const TAKE_IN_FRAMES: usize = 64;

impl Panes {
    /// Runs the frames that take in what the editors were sent, if anything is new to them, and
    /// paints none, as nobody may see them. What changed is painted in the next frame asked for.
    pub(crate) fn take_in(&mut self, layout: &ScreenLayout, screens: &mut Screens) {
        if !screens.dirty() {
            return;
        }
        for _ in 0..TAKE_IN_FRAMES {
            let frames = screens.frame(&layout.screens);
            let ran = frames.iter().map(|(placement, _)| placement.instance);
            self.unpainted.extend(ran);
            if !frames.iter().any(|(_, frame)| frame.input_waiting) {
                return;
            }
        }
    }

    pub(crate) fn run(
        &mut self,
        layout: &ScreenLayout,
        screens: &mut Screens,
        fresh: &HashSet<u32>,
    ) -> Ran {
        let mut ran = self.run_views(layout, screens, fresh);
        // The view state held is sent in a frame that lays nothing out.
        let held = screens.settle_view_state();
        ran.repaint = ran.repaint.into_iter().chain(held).min();
        ran
    }

    fn run_views(
        &mut self,
        layout: &ScreenLayout,
        screens: &mut Screens,
        fresh: &HashSet<u32>,
    ) -> Ran {
        let mut repaint = Duration::MAX;
        let mut animating = false;
        let mut input_waiting = false;
        let dirty = screens.take_dirty();
        let repainting = std::mem::take(&mut self.repainting);
        let mut unpainted = std::mem::take(&mut self.unpainted);
        self.unpainted = unpainted
            .extract_if(|instance| hidden(screens, *instance))
            .collect();
        let mut painting = Vec::new();
        let mut loading = Vec::new();
        let mut failed = Vec::new();
        let mut empty = Vec::new();
        let mut effects = Vec::new();
        let now = crate::clock::frame_now();
        let settling = std::mem::take(&mut self.settling);
        self.previews.keep(|surface| {
            layout
                .screens
                .iter()
                .any(|placement| placement.surface == surface)
        });
        self.loading.retain(|screen| {
            let mut screens = layout.screens.iter();
            screens.any(|placement| placement.screen == *screen)
        });
        let due = layout.screens.iter().any(|placement| {
            fresh.contains(&placement.surface)
                || dirty.contains(placement.instance)
                || repainting.contains(&placement.instance)
                || unpainted.contains(&placement.instance)
        });
        if !due {
            self.repainting = repainting;
            self.unpainted.extend(unpainted);
            return Ran {
                repaint: None,
                animating,
                input_waiting,
                painting,
                loading,
                failed,
                empty,
                effects,
            };
        }
        let frames = screens.frame(&layout.screens);
        for (placement, frame) in &frames {
            let Some(session) = screens.get(placement.instance) else {
                continue;
            };
            let hidden = session.hidden();
            let fresh = fresh.contains(&placement.surface);
            // The host hears of loading with a painting, also where it left the view as it was.
            let loaded = self.loading.contains(&placement.screen) && !frame.loading;
            let changed = fresh || frame.changed || loaded;
            if hidden {
                // What it asks for waits with its painting, whatever kind of view it is.
                if changed || frame.repaint_after.is_some() {
                    self.unpainted.insert(placement.instance);
                }
                continue;
            }
            animating |= frame.animating;
            input_waiting |= frame.input_waiting;
            if let Some(after) = frame.repaint_after {
                repaint = repaint.min(after);
                self.repainting.insert(placement.instance);
                if after.is_zero() && !frame.animating {
                    self.settling.insert(placement.surface);
                }
            }
            let held = changed && !fresh && !settling.contains(&placement.surface);
            if let Some(wait) = self.cooling(placement, now).filter(|_| held) {
                repaint = repaint.min(wait);
                self.repainting.insert(placement.instance);
                continue;
            }
            if changed {
                if placement.view == ViewId::PREVIEW {
                    self.previews.painted(placement.surface, now, fresh);
                }
                if frame.loading {
                    loading.push(placement.screen);
                    self.loading.insert(placement.screen);
                } else {
                    self.loading.remove(&placement.screen);
                }
                if frame.failed {
                    failed.push(placement.screen);
                }
                if frame.empty {
                    empty.push(placement.screen);
                }
                if !frame.effects.is_empty() {
                    let slabs = frame.effects.iter().cloned();
                    effects.push(ScreenEffects {
                        screen: placement.screen,
                        slabs: slabs.map(|slab| slab.scaled(placement.raster)).collect(),
                    });
                }
                painting.push(*placement);
            }
        }
        Ran {
            repaint: (repaint < Duration::MAX).then_some(repaint),
            animating,
            input_waiting,
            painting,
            loading,
            failed,
            empty,
            effects,
        }
    }

    fn cooling(&self, placement: &ScreenPlacement, now: Duration) -> Option<Duration> {
        match placement.view {
            ViewId::PREVIEW => self.previews.wait(placement.surface, now),
            _ => None,
        }
    }

    pub(crate) fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        screens: &mut Screens,
        painting: Vec<ScreenPlacement>,
    ) -> Result<(), String> {
        for placement in painting {
            let Some(session) = screens.get(placement.instance) else {
                continue;
            };
            let (texture, behind) = be_wasm_gpu_guest::acquire_surface_texture(placement.surface)?;
            if behind.is_none() {
                clear(device, queue, &texture);
            }
            let target = PaintTarget {
                device,
                queue,
                format,
                width: placement.width,
                height: placement.height,
                texture: (texture.width(), texture.height()),
                buffer: &texture,
                behind: behind.as_ref(),
            };
            let drawn = session.paint(placement.view, &target);
            if drawn.is_none() && behind.is_some() {
                let (instance, view) = (placement.instance, placement.view);
                if self.blanked.insert((instance, view)) {
                    eprintln!(
                        "view {} of editor {} painted nothing, so it is blank",
                        view.0, instance.0
                    );
                }
                clear(device, queue, &texture);
            }
            let drawn = drawn
                .filter(|_| behind.is_some())
                .unwrap_or_else(|| target.whole());
            let changed: Vec<[u32; 4]> = drawn
                .iter()
                .map(|rect| [rect.x, rect.y, rect.width, rect.height])
                .collect();
            be_wasm_gpu_guest::present_surface(placement.surface, texture, Some(&changed));
        }
        Ok(())
    }
}

fn hidden(screens: &Screens, instance: EditorInstanceId) -> bool {
    screens
        .get(instance)
        .is_some_and(|session| session.hidden())
}

fn clear(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let view = &texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("app surface clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    queue.submit([encoder.finish()]);
}
