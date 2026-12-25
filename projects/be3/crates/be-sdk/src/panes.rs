use be_lib_stable_hash::HashSet;
use be_sdk_api::{EditorInstanceId, ScreenDamage, SurfaceRect, ViewId};
use be_sdk_api::{ScreenLayout, ScreenPlacement};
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
}

pub(crate) struct Ran {
    pub(crate) repaint: Option<Duration>,
    pub(crate) animating: bool,
    pub(crate) input_waiting: bool,
    pub(crate) painting: Vec<ScreenPlacement>,
    /// The screens of `painting` painted while what they show still waited for something.
    pub(crate) loading: Vec<be_sdk_api::ScreenId>,
}

impl Panes {
    pub(crate) fn run(
        &mut self,
        layout: &ScreenLayout,
        screens: &mut Screens,
        fresh: &HashSet<u32>,
        rendered: bool,
    ) -> Ran {
        let mut ran = self.run_views(layout, screens, fresh, rendered);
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
        rendered: bool,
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
        let now = crate::clock::frame_now();
        let settling = std::mem::take(&mut self.settling);
        self.previews.keep(|surface| {
            layout
                .screens
                .iter()
                .any(|placement| placement.surface == surface)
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
            };
        }
        let shown: Vec<(ScreenPlacement, u32)> = layout
            .screens
            .iter()
            .map(|placement| {
                let age = match rendered {
                    true => be_wasm_gpu_guest::surface_age(placement.surface),
                    false => 0,
                };
                (*placement, age)
            })
            .collect();
        let frames = screens.frame(&shown);
        for (placement, frame) in &frames {
            let Some(session) = screens.session(placement.instance) else {
                continue;
            };
            let hidden = session.hidden();
            let fresh = fresh.contains(&placement.surface);
            let changed = fresh || frame.changed;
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
    ) -> Result<Vec<ScreenDamage>, String> {
        let mut damage = Vec::new();
        for placement in painting {
            let Some(session) = screens.session(placement.instance) else {
                continue;
            };
            let texture = be_wasm_gpu_guest::acquire_surface_texture(placement.surface)?;
            let age = be_wasm_gpu_guest::surface_age(placement.surface);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            if age == 0 {
                clear(device, queue, &view);
            }
            let target = PaintTarget {
                device,
                queue,
                view: &view,
                format,
                width: placement.width,
                height: placement.height,
                texture: (texture.width(), texture.height()),
                buffer: &texture,
                age,
            };
            let drawn = session.paint(placement.view, &target);
            let drawn = match age {
                0 => target.whole(),
                _ => drawn,
            };
            let changed: Vec<[u32; 4]> = drawn
                .iter()
                .map(|rect| [rect.x, rect.y, rect.width, rect.height])
                .collect();
            be_wasm_gpu_guest::present_surface(placement.surface, Some(&changed));
            damage.extend(drawn.into_iter().map(|rect: SurfaceRect| ScreenDamage {
                screen: placement.screen,
                rect,
            }));
        }
        Ok(damage)
    }
}

fn hidden(screens: &mut Screens, instance: EditorInstanceId) -> bool {
    screens
        .session(instance)
        .is_some_and(|session| session.hidden())
}

fn clear(device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView) {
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
