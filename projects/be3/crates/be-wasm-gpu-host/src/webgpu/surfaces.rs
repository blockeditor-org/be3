//! The surfaces the host shows an app, as wasi:webgpu canvas contexts (`be3:gpu/host`): the
//! app chooses their size with `resize`, as a page sets a canvas's width and height, and
//! their format and usage with `configure`.

use crate::canonical::host::Host;
use crate::canonical::webgpu as web;
use be_wasm_gpu_convert::Convert;

use super::{Canvas, Failure, Kind};
use crate::{CanvasRect, Gpu, SURFACE_USAGE};

impl Gpu {
    fn context_surface(&self, context: u32) -> Option<u32> {
        self.web
            .contexts
            .get(context, "canvas context")
            .ok()
            .map(|context| context.surface)
    }

    /// Gives a context's surface textures once it has a size and a configuration, unless it
    /// has them already; a frame in progress ends unpresented. A growing gpu makes a canvas that
    /// had textures (one being resized) larger textures in steps, which hold the sizes it
    /// springs through, and a canvas made afresh or `settled` textures of its own size, which
    /// draw nothing beyond it.
    fn remake(&mut self, context: u32, settled: bool) {
        let Ok(state) = self.web.contexts.get_mut(context, "canvas context") else {
            return;
        };
        state.current = None;
        let (surface, size, configuration) =
            (state.surface, state.size, state.configuration.clone());
        let (Some((width, height)), Some(configuration)) = (size, configuration) else {
            return;
        };
        let device = configuration.device.0;
        let format: wgpu::TextureFormat = configuration.format.convert();
        let limit = self.device_has(device).map_or(
            self.device.limits().max_texture_dimension_2d,
            |(_, limits)| limits.max_texture_dimension_2d,
        );
        if width == 0 || height == 0 || width > limit || height > limit {
            self.detach_surface(surface);
            self.raise(
                Some(device),
                Failure::validation(format!(
                    "a {width} by {height} canvas is more than the device can make, or empty"
                )),
            );
            return;
        }
        let mut view_formats: Vec<wgpu::TextureFormat> = Vec::new();
        for view in configuration.view_formats.iter().flatten() {
            let view: wgpu::TextureFormat = view.convert();
            if view != format && !view_formats.contains(&view) {
                view_formats.push(view);
            }
        }
        let usage = SURFACE_USAGE
            | configuration
                .usage
                .map_or(wgpu::TextureUsages::RENDER_ATTACHMENT, Convert::convert);
        let look = crate::looks::Look {
            opaque: configuration.alpha_mode != Some(web::GpuCanvasAlphaMode::Premultiplied),
            display_p3: configuration.color_space == Some(web::PredefinedColorSpace::DisplayP3),
            clamped: format == wgpu::TextureFormat::Rgba16Float,
        };
        let grows = self.grows && !settled && self.surfaces.contains_key(&surface);
        let matches = self.surfaces.get(&surface).is_some_and(|existing| {
            let (texture, _) = existing.held();
            existing.textures.len() == 2
                && existing.view_formats == view_formats
                && fits((texture.width(), texture.height()), (width, height), grows)
                && texture.format() == format
                && texture.usage() == usage
        });
        if matches {
            // A canvas resized within its textures keeps them, which still hold the old size's
            // frames: the app draws its next ones whole, as into new textures.
            if let Some(existing) = self.surfaces.get_mut(&surface)
                && existing.canvas != (width, height)
            {
                existing.canvas = (width, height);
                existing.ages = crate::Ages::new(existing.textures.len());
                existing.steady = 0;
            }
            return self.look(surface, look);
        }
        let (made_width, made_height) = match grows {
            true => (stepped(width, limit), stepped(height, limit)),
            false => (width, height),
        };
        let made = self.wrapped(Some(device), |gpu| {
            let texture = || {
                gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("app canvas"),
                    size: wgpu::Extent3d {
                        width: made_width,
                        height: made_height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &view_formats,
                })
            };
            // A device that cannot make this canvas (an sRGB view on WebGL2, which has no
            // `VIEW_FORMATS`) refuses the configuration: the canvas keeps no textures, rather
            // than invalid ones the compositor would trip over.
            let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            // The second waits until the canvas is drawn again (`Gpu::make_missing`): one drawn
            // once never needs it.
            let textures = vec![Some(texture()), None];
            match crate::caught(scope.pop()) {
                Some(error) => Err(Failure::validation(format!(
                    "the device cannot make a {format:?} canvas viewed as {view_formats:?}: {error}"
                ))),
                None => Ok(textures),
            }
        });
        match made {
            Some(textures) => {
                self.textures_made += 1;
                self.insert_surface(surface, textures, view_formats, (width, height));
                self.look(surface, look);
            }
            None => self.detach_surface(surface),
        }
    }

    pub(super) fn configure_context(
        &mut self,
        context: u32,
        configuration: web::GpuCanvasConfiguration,
    ) {
        let device = Some(configuration.device.0);
        let format: wgpu::TextureFormat = configuration.format.convert();
        let canvas = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba16Float,
        ];
        if !canvas.contains(&format) {
            return self.raise(
                device,
                Failure::validation(format!(
                    "a canvas is bgra8unorm, rgba8unorm or rgba16float, not {format:?}"
                )),
            );
        }
        if let Some(view) = configuration
            .view_formats
            .iter()
            .flatten()
            .map(|view| Convert::<wgpu::TextureFormat>::convert(*view))
            .find(|view| view.remove_srgb_suffix() != format)
        {
            return self.raise(
                device,
                Failure::validation(format!(
                    "a {format:?} canvas may be viewed as its format with or without the sRGB suffix, not {view:?}"
                )),
            );
        }
        let Ok(state) = self.web.contexts.get_mut(context, "canvas context") else {
            return;
        };
        state.configuration = Some(web::GpuCanvasConfigurationOwned {
            device: configuration.device,
            format: configuration.format,
            usage: configuration.usage,
            view_formats: configuration.view_formats,
            color_space: configuration.color_space,
            tone_mapping: configuration.tone_mapping,
            alpha_mode: configuration.alpha_mode,
        });
        self.remake(context, false);
    }

    pub(super) fn unconfigure_context(&mut self, context: u32) {
        let Ok(state) = self.web.contexts.get_mut(context, "canvas context") else {
            return;
        };
        state.configuration = None;
        state.current = None;
        let surface = state.surface;
        self.detach_surface(surface);
    }

    /// Gives `surface` the texture its next frame is drawn into, if it has none.
    fn ready(&mut self, surface: u32, device: u32) {
        let lacks =
            |target: &mut crate::Surface| target.textures[target.drawn].is_none() && !target.wake();
        if self.surfaces.get_mut(&surface).is_some_and(lacks) {
            self.wrapped(Some(device), |gpu| {
                gpu.make_missing(surface);
                Ok(())
            });
        }
    }

    /// The texture of the frame in progress, as a fresh handle each time it is asked for: the
    /// same texture until `present`. An invalid texture when the context has none, or its
    /// device is lost.
    pub(super) fn current_texture(&mut self, context: u32) -> u32 {
        let Ok(state) = self.web.contexts.get(context, "canvas context") else {
            return self.textures.skip();
        };
        let device = state
            .configuration
            .as_ref()
            .map(|configuration| configuration.device.0);
        let surface = state.surface;
        let current = state.current.clone();
        let Some(device) = device else {
            self.raise(
                None,
                Failure::validation("an unconfigured canvas has no texture"),
            );
            return self.textures.skip();
        };
        if self.device_lost(device) {
            return self.textures.skip();
        }
        let texture = match current {
            Some(texture) => texture,
            None => {
                self.ready(surface, device);
                let Some(target) = self.surfaces.get(&surface) else {
                    self.raise(
                        Some(device),
                        Failure::validation("the canvas has no size: the app has not resized it"),
                    );
                    return self.textures.skip();
                };
                let texture = target.textures[target.drawn]
                    .as_ref()
                    .map(|(texture, _)| texture.clone())
                    .expect("the texture was made");
                if let Ok(state) = self.web.contexts.get_mut(context, "canvas context") {
                    state.current = Some(texture.clone());
                }
                texture
            }
        };
        let handle = self.textures.insert(texture);
        self.own(Kind::Texture, handle, Some(device), None);
        handle
    }

    pub(super) fn drop_context(&mut self, context: u32) {
        if let Ok(state) = self.web.contexts.take(context, "canvas context") {
            self.detach_surface(state.surface);
        }
    }
}

impl Host for Gpu {
    fn surface(&mut self, id: u32) -> web::GpuCanvasContext {
        web::GpuCanvasContext(self.web.contexts.insert(Canvas {
            surface: id,
            configuration: None,
            size: None,
            current: None,
        }))
    }

    fn resize(&mut self, context: web::GpuCanvasContext, width: u32, height: u32) {
        let Ok(state) = self.web.contexts.get_mut(context.0, "canvas context") else {
            return;
        };
        if state.size == Some((width, height)) {
            return;
        }
        state.size = Some((width, height));
        self.remake(context.0, false);
    }

    fn present(&mut self, context: web::GpuCanvasContext, changed: Option<Vec<CanvasRect>>) {
        let Some(surface) = self.context_surface(context.0) else {
            return;
        };
        if let Ok(state) = self.web.contexts.get_mut(context.0, "canvas context") {
            let drawn = state.current.take().is_some();
            // Presented without having been drawn: it shows the texture it would have drawn into.
            if !drawn && let Some(configuration) = &state.configuration {
                let device = configuration.device.0;
                self.ready(surface, device);
            }
        }
        let mut settles = false;
        if let Some(target) = self.surfaces.get_mut(&surface) {
            target.drawn = (target.drawn + 1) % target.textures.len();
            target.ages.present();
            target.steady = target.steady.saturating_add(1);
            let texture = &target.held().0;
            settles =
                target.steady == SETTLED && (texture.width(), texture.height()) != target.canvas;
            if target.shown.is_empty()
                && target.textures.len() == 2
                && let Some(texture) = target.textures[target.drawn].take()
            {
                target.resting.lay(texture, &self.device, !self.paced);
            }
        }
        if let Some(target) = self.surfaces.get(&surface) {
            if !target.shown.is_empty() && !self.looking.contains(&surface) {
                self.looking.push(surface);
            }
            let (texture, generation) = target.shown().clone();
            let area = |width: u32, height: u32| u64::from(width) * u64::from(height);
            self.changed += match &changed {
                Some(changed) => changed
                    .iter()
                    .map(|part| area(part.width, part.height))
                    .sum(),
                None => area(target.canvas.0, target.canvas.1),
            };
            let previous = self.last_presented.get(&surface).map(|last| last.serial);
            let serial = self.next_present;
            self.next_present += 1;
            self.last_presented.insert(
                surface,
                crate::Presentation {
                    texture,
                    generation,
                    canvas: target.canvas,
                    serial,
                    previous,
                    changed,
                },
            );
        }
        self.presented.push(surface);
        // A canvas that held its size this long has stopped springing: textures its own size
        // spare the app drawing what nobody sees (a renderer whose target is the texture's whole
        // size draws all of it).
        if settles {
            self.remake(context.0, true);
        }
    }

    fn age(&mut self, context: web::GpuCanvasContext) -> u32 {
        self.context_surface(context.0)
            .and_then(|surface| self.surfaces.get(&surface))
            .map_or(0, crate::Surface::age)
    }

    fn import_texture(&mut self, image: u64) -> Option<web::GpuTexture> {
        let texture = self
            .imports
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .get(&image)
            .cloned();
        match texture {
            Some(texture) => {
                let handle = self.textures.insert(texture);
                self.web.imported.insert(handle);
                // `import-texture` names no device: the texture is the app's newest device's,
                // whose scopes hear what its use gets wrong.
                let device = self
                    .web
                    .devices
                    .handles()
                    .filter(|device| !self.device_lost(*device))
                    .last();
                self.own(Kind::Texture, handle, device, None);
                Some(web::GpuTexture(handle))
            }
            None => {
                self.textures.skip();
                None
            }
        }
    }
}

/// How many presents at one size settle a canvas whose textures were made larger than it.
const SETTLED: u32 = 30;

/// How finely a growing canvas's textures are made larger than it (`Gpu::growing`).
const GROWTH_STEP: u32 = 256;

/// Whether textures `made` pixels hold a canvas of `size`: exactly, or when the gpu grows,
/// within them and not below half of them both ways.
fn fits(made: (u32, u32), size: (u32, u32), grows: bool) -> bool {
    match grows {
        false => made == size,
        true => {
            size.0 <= made.0 && size.1 <= made.1 && (size.0 * 2 > made.0 || size.1 * 2 > made.1)
        }
    }
}

/// A side of `side` pixels made up to the next `GROWTH_STEP`, within `limit`.
fn stepped(side: u32, limit: u32) -> u32 {
    side.div_ceil(GROWTH_STEP)
        .saturating_mul(GROWTH_STEP)
        .min(limit)
        .max(side)
}
