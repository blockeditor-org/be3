use super::*;

fn gpu() -> Gpu {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    Gpu::new(device, queue)
}

/// A gpu that tells the receiver each time it wakes the app.
fn waking() -> (Gpu, std::sync::mpsc::Receiver<()>) {
    let (woken, wakes) = std::sync::mpsc::channel();
    let woken = Mutex::new(woken);
    let gpu = gpu().waking(Arc::new(move || {
        let _ = woken.lock().unwrap().send(());
    }));
    (gpu, wakes)
}

/// Forgets the wakes so far, those asking for a device among them, so the next one is of what the
/// test does next.
fn forget_wakes(wakes: &std::sync::mpsc::Receiver<()>) {
    while wakes.try_recv().is_ok() {}
}

/// Holds the background poller, inside one of its polls, until this is dropped: a map asked for
/// meanwhile stays in flight unless the test polls.
struct PollerHeld {
    _release: std::sync::mpsc::Sender<()>,
    _buffer: wgpu::Buffer,
}

impl PollerHeld {
    fn new(gpu: &mut Gpu, device: web::GpuDevice) -> Self {
        use crate::canonical::{tickets::Host as _, webgpu::Host as _};
        use web::{GpuBufferUsage, GpuMapMode, buffer};
        let usage = GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST;
        let held = gpu.gpu_device_create_buffer(device, buffer(usage));
        let held = gpu.buffers.get(held.0, "buffer").unwrap().clone();
        let (entered, holds) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        // The poller runs the callback of each map its poll lands, one after another.
        held.map_async(wgpu::MapMode::Read, .., move |_| {
            let _ = entered.send(());
            let _ = released.recv();
        });
        // It polls while a map of the app's is pending.
        let polled = gpu.gpu_device_create_buffer(device, buffer(usage));
        let _ = gpu.map_async(polled, GpuMapMode::READ, None, None);
        holds
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the poller polls");
        Self {
            _release: release,
            _buffer: held,
        }
    }
}

mod a_buffer_range_past_the_end_of_its_buffer_is_reported;
mod a_buffer_unmapped_while_mapping_maps_again_once_that_map_lands;
mod a_canvas_answers_its_configuration_with_the_defaults_filled_in;
mod a_canvas_configured_or_resized_again_is_shown_as_it_is_now;
mod a_canvas_drawn_in_parts_shows_what_it_would_drawn_whole;
mod a_canvas_is_shown_as_its_configuration_asks;
mod a_canvas_springing_between_sizes_keeps_its_textures_when_the_gpu_grows;
mod a_compute_pass_is_recorded_on_its_encoder;
mod a_configured_surface_alternates_between_two_textures;
mod a_configured_surface_keeps_its_texture_until_its_size_changes;
mod a_copied_texture_keeps_its_pixels_and_is_imported_as_a_picture;
mod a_device_offers_only_the_features_browser_webgpu_has;
mod a_device_refused_and_an_answer_never_heard_leave_nothing_held;
mod a_device_the_gpu_owns_tells_the_app_when_it_is_lost;
mod a_draw_after_its_device_is_destroyed_raises_nothing;
mod a_draw_on_an_ended_render_pass_is_raised_in_its_scope;
mod a_dropped_compilation_info_settles_nothing;
mod a_dropped_handle_is_reported_not_reused;
mod a_dropped_lost_promise_and_error_stream_hear_nothing_of_the_loss;
mod a_dropped_pop_of_a_waiting_scope_settles_nothing_and_keeps_no_error;
mod a_dropped_ticket_settles_nothing_and_only_a_dropped_map_is_still_waited_for;
mod a_failed_map_leaves_its_buffer_mappable_again;
mod a_forgotten_map_keeps_its_ticket_from_a_wrapped_count;
mod a_lost_devices_async_pipeline_is_invalid_not_refused;
mod a_map_cut_short_settles_failed_once_and_never_settles_a_later_one;
mod a_mapped_range_is_read_only_while_mapped;
mod a_paced_gpu_delivers_what_it_promised_at_the_next_poll;
mod a_paced_poll_delivers_a_map_of_a_write_never_submitted;
mod a_paced_poll_that_no_wait_finishes_fails_the_step;
mod a_pass_that_cannot_begin_raises_once_at_its_encoders_finish;
mod a_pipeline_no_app_holds_any_more_is_let_go_of;
mod a_pipeline_that_differs_in_anything_it_is_made_of_is_its_own;
mod a_pipeline_that_fails_is_refused_to_each_app_that_asks;
mod a_pipeline_whose_maker_panics_is_made_by_the_next_to_ask;
mod a_present_names_the_one_before_it_and_what_it_changed;
mod a_rejected_shader_module_is_kept_and_says_why;
mod a_render_bundle_that_fails_validation_is_reported_not_panicked;
mod a_settled_map_wakes_the_app_without_its_polling;
mod a_still_canvas_keeps_only_the_texture_it_shows;
mod a_surface_configured_alike_keeps_its_textures_however_its_view_formats_are_named;
mod a_surface_must_be_attached_before_it_is_acquired;
mod a_surface_reports_how_many_presents_ago_its_texture_was_drawn;
mod a_surface_shows_what_was_presented_until_it_is_presented_again;
mod a_surface_that_goes_takes_its_resting_texture_with_it;
mod a_texture_copy_is_recorded_on_its_encoder;
mod a_webgpu_canvas_has_textures_once_resized_and_configured;
mod a_webgpu_canvas_its_device_cannot_make_is_refused;
mod a_webgpu_device_has_only_what_it_asked_for;
mod a_webgpu_error_goes_to_the_innermost_scope_of_its_kind;
mod a_webgpu_limit_asked_worse_than_the_default_keeps_the_default;
mod a_wrapped_webgpu_ticket_skips_one_still_held;
mod an_answer_settled_but_not_taken_is_not_sent_once_dropped;
mod an_async_pipeline_is_made_off_the_apps_thread_and_settles_through_the_poll;
mod an_imported_texture_is_only_read;
mod an_instance_numbers_its_own_generations_alike_however_others_run;
mod an_object_of_one_webgpu_device_is_refused_on_another;
mod an_uncaptured_webgpu_error_reaches_the_listener_or_the_log;
mod an_unknown_pass_handle_is_reported;
mod apps_of_one_device_share_equal_pipelines_and_bind_their_own_groups;
mod destroying_the_apps_device_leaves_the_hosts_device_working;
mod each_ticket_takes_and_answers_what_its_async_function_does;
mod every_webgpu_limit_of_the_device_is_forwarded;
mod only_a_texture_the_app_created_is_destroyed;
mod only_the_calls_that_record_into_a_pass_go_untimed;
mod several_webgpu_devices_are_lost_apart;
mod submitted_work_wakes_the_app_once_the_gpu_has_done_it;
mod unbinding_a_vertex_buffer_takes_no_offset_or_size;
mod webgpu_maps_and_work_settle_through_the_poll;
mod what_a_scroll_moved_on_a_surface_does_not_count_as_painted;

/// wasi:webgpu's side of the host: a device requested as an app would, and what its promises
/// settle to.
mod web {
    pub(super) use crate::canonical::host::Host as _;
    pub(super) use crate::canonical::tickets::{Answer, Host as _, Settled};
    pub(super) use crate::canonical::webgpu::*;

    use super::Gpu;

    /// What one of the calls that answer a ticket settles it with.
    pub(super) trait Answered: Sized {
        fn of(answer: Answer) -> Option<Self>;
    }

    macro_rules! answered {
        ($($case:ident => $kind:ty;)*) => {$(
            impl Answered for $kind {
                fn of(answer: Answer) -> Option<Self> {
                    match answer {
                        Answer::$case(value) => Some(value),
                        _ => None,
                    }
                }
            }
        )*};
    }

    answered! {
        Adapter => Option<GpuAdapter>;
        Device => Result<GpuDevice, RequestDeviceError>;
        Mapped => Result<(), MapAsyncError>;
        ComputePipeline => Result<GpuComputePipeline, CreatePipelineError>;
        RenderPipeline => Result<GpuRenderPipeline, CreatePipelineError>;
        Lost => GpuDeviceLostInfo;
        Popped => Result<Option<GpuError>, PopErrorScopeError>;
        Uncaptured => Option<GpuError>;
        CompilationInfo => GpuCompilationInfo;
    }

    impl Answered for () {
        fn of(answer: Answer) -> Option<Self> {
            matches!(answer, Answer::WorkDone).then_some(())
        }
    }

    /// The value that settled for `ticket` in the next poll.
    pub(super) fn settled<T: Answered>(gpu: &mut Gpu, ticket: u32) -> T {
        answer(&gpu.poll(true, Vec::new()), ticket)
    }

    /// The value that settled for `ticket` in a poll that does not wait: what woke the app.
    pub(super) fn settled_now<T: Answered>(gpu: &mut Gpu, ticket: u32) -> T {
        answer(&gpu.poll(false, Vec::new()), ticket)
    }

    pub(super) fn answer<T: Answered>(settled: &[Settled], ticket: u32) -> T {
        settled
            .iter()
            .find(|settled| settled.ticket == ticket)
            .and_then(|settled| T::of(settled.answer.clone()))
            .unwrap_or_else(|| panic!("ticket {ticket} did not settle"))
    }

    pub(super) fn device(
        gpu: &mut Gpu,
        features: Vec<GpuFeatureName>,
    ) -> Result<GpuDevice, RequestDeviceError> {
        let instance = gpu.get_gpu();
        let asked = gpu.request_adapter(instance, None);
        let adapter: Option<GpuAdapter> = settled(gpu, asked);
        let descriptor = GpuDeviceDescriptor {
            required_features: Some(features),
            required_limits: None,
            default_queue: None,
            label: Some("app".into()),
        };
        let asked = gpu.request_device(adapter.expect("the host has an adapter"), Some(descriptor));
        settled(gpu, asked)
    }

    pub(super) fn buffer(usage: GpuBufferUsage) -> GpuBufferDescriptor {
        GpuBufferDescriptor {
            size: 256,
            usage,
            mapped_at_creation: None,
            label: None,
        }
    }

    /// Pops the innermost error scope and answers the error it caught.
    pub(super) fn pop(
        gpu: &mut Gpu,
        device: GpuDevice,
    ) -> Result<Option<GpuError>, PopErrorScopeError> {
        let popping = gpu.pop_error_scope(device);
        settled(gpu, popping)
    }

    /// What a validation scope around `act` caught on `device`, as its message.
    pub(super) fn scoped(
        gpu: &mut Gpu,
        device: GpuDevice,
        act: impl FnOnce(&mut Gpu),
    ) -> Option<String> {
        gpu.gpu_device_push_error_scope(device, GpuErrorFilter::Validation);
        act(gpu);
        let error = pop(gpu, device).expect("the scope pops")?;
        Some(gpu.gpu_error_message(error))
    }

    /// Configures `context` as a premultiplied rgba8unorm canvas of `device`, viewed also as
    /// `views`: one shown as it is, as be-sdk's are.
    pub(super) fn configure(
        gpu: &mut Gpu,
        device: GpuDevice,
        context: GpuCanvasContext,
        views: Vec<GpuTextureFormat>,
    ) {
        gpu.gpu_canvas_context_configure(
            context,
            GpuCanvasConfiguration {
                device,
                format: GpuTextureFormat::Rgba8unorm,
                usage: None,
                view_formats: Some(views),
                color_space: None,
                tone_mapping: None,
                alpha_mode: Some(GpuCanvasAlphaMode::Premultiplied),
            },
        );
    }

    /// The context of `surface`, sized and configured.
    pub(super) fn canvas(
        gpu: &mut Gpu,
        device: GpuDevice,
        surface: u32,
        (width, height): (u32, u32),
        views: Vec<GpuTextureFormat>,
    ) -> GpuCanvasContext {
        let context = crate::canonical::host::Host::surface(gpu, surface);
        gpu.resize(context, width, height);
        configure(gpu, device, context, views);
        context
    }

    /// The texture of `context`'s frame in progress.
    pub(super) fn current(gpu: &mut Gpu, context: GpuCanvasContext) -> wgpu::Texture {
        let texture = gpu.gpu_canvas_context_get_current_texture(context);
        gpu.textures.get(texture.0, "texture").unwrap().clone()
    }

    pub(super) fn module(gpu: &mut Gpu, device: GpuDevice, code: &str) -> GpuShaderModule {
        gpu.gpu_device_create_shader_module(
            device,
            GpuShaderModuleDescriptor {
                code: code.to_owned(),
                compilation_hints: None,
                label: None,
            },
        )
    }

    /// A render bundle encoder for one rgba8unorm target.
    pub(super) fn bundling(gpu: &mut Gpu, device: GpuDevice) -> GpuRenderBundleEncoder {
        gpu.gpu_device_create_render_bundle_encoder(
            device,
            GpuRenderBundleEncoderDescriptor {
                color_formats: vec![Some(GpuTextureFormat::Rgba8unorm)],
                depth_stencil_format: None,
                sample_count: None,
                depth_read_only: None,
                stencil_read_only: None,
                label: None,
            },
        )
    }

    /// An 8 by 8 rgba8unorm texture.
    pub(super) fn texture(gpu: &mut Gpu, device: GpuDevice, usage: GpuTextureUsage) -> GpuTexture {
        gpu.gpu_device_create_texture(
            device,
            GpuTextureDescriptor {
                size: GpuExtent3D {
                    width: 8,
                    height: Some(8),
                    depth_or_array_layers: None,
                },
                mip_level_count: None,
                sample_count: None,
                dimension: None,
                format: GpuTextureFormat::Rgba8unorm,
                usage,
                view_formats: None,
                texture_binding_view_dimension: None,
                label: None,
            },
        )
    }

    /// A render pass description drawing into `view`, cleared.
    pub(super) fn pass_into(view: GpuTextureView) -> GpuRenderPassDescriptor {
        GpuRenderPassDescriptor {
            color_attachments: vec![Some(GpuRenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                clear_value: None,
                load_op: GpuLoadOp::Clear,
                store_op: GpuStoreOp::Store,
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            max_draw_count: None,
            label: None,
        }
    }

    /// A render pass of `device` into an 8 by 8 texture of its own.
    pub(super) fn drawing_pass(gpu: &mut Gpu, device: GpuDevice) -> GpuRenderPassEncoder {
        let target = texture(gpu, device, GpuTextureUsage::RENDER_ATTACHMENT);
        let view = gpu.gpu_texture_create_view(target, None);
        let encoder = gpu.gpu_device_create_command_encoder(device, None);
        gpu.gpu_command_encoder_begin_render_pass(encoder, pass_into(view))
    }
}

/// Canvases on a real device (lavapipe), drawn and read back as the host shows them.
mod looking {
    use super::Gpu;
    use super::web::*;

    /// A gpu on a real device, which draws what the host shows.
    pub(super) fn drawing() -> Gpu {
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("the test has lavapipe");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("lavapipe gives a device");
        Gpu::new(device, queue)
    }

    /// A canvas of `format` on surface 0 of a gpu on a real device, as `configure` changes its
    /// configuration.
    pub(super) fn drawn_canvas(
        format: GpuTextureFormat,
        configure: impl FnOnce(&mut GpuCanvasConfiguration),
    ) -> (Gpu, GpuDevice, GpuCanvasContext) {
        let mut gpu = drawing();
        let device = device(&mut gpu, Vec::new()).unwrap();
        let context = crate::canonical::host::Host::surface(&mut gpu, 0);
        gpu.resize(context, 4, 4);
        reconfigure(&mut gpu, device, context, format, configure);
        (gpu, device, context)
    }

    pub(super) fn reconfigure(
        gpu: &mut Gpu,
        device: GpuDevice,
        context: GpuCanvasContext,
        format: GpuTextureFormat,
        configure: impl FnOnce(&mut GpuCanvasConfiguration),
    ) {
        let mut configuration = GpuCanvasConfiguration {
            device,
            format,
            usage: None,
            view_formats: None,
            color_space: None,
            tone_mapping: None,
            alpha_mode: None,
        };
        configure(&mut configuration);
        gpu.gpu_canvas_context_configure(context, configuration);
    }

    /// What surface 0 shows once its canvas is cleared to `clear` and presented and the host took
    /// what was presented: its first pixel, and whether it is the canvas's own texture.
    pub(super) fn shown(
        gpu: &mut Gpu,
        context: GpuCanvasContext,
        clear: wgpu::Color,
    ) -> ([u8; 4], bool) {
        let canvas = current(gpu, context);
        let mut encoder = gpu.device().create_command_encoder(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &canvas.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        gpu.queue().submit([encoder.finish()]);
        gpu.present(context, None);
        assert_eq!(gpu.take_presented(), vec![0]);
        let texture = gpu
            .presented_surface(0)
            .expect("the canvas was presented")
            .texture
            .clone();
        let readable = gpu.device().create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * u64::from(texture.height()),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device().create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readable,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        gpu.queue().submit([encoder.finish()]);
        readable.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device()
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let pixel: [u8; 4] = readable.slice(..4).get_mapped_range().unwrap()[..4]
            .try_into()
            .unwrap();
        let logged = gpu.take_logged();
        assert!(logged.is_empty(), "{logged:?}");
        (pixel, texture == canvas)
    }

    pub(super) fn near(shown: [u8; 4], wanted: [u8; 4]) -> bool {
        shown
            .iter()
            .zip(wanted)
            .all(|(shown, wanted)| shown.abs_diff(wanted) <= 2)
    }

    pub(super) fn premultiplied(configuration: &mut GpuCanvasConfiguration) {
        configuration.alpha_mode = Some(GpuCanvasAlphaMode::Premultiplied);
    }

    pub(super) const GRAY: wgpu::Color = wgpu::Color {
        r: 0.2,
        g: 0.2,
        b: 0.2,
        a: 0.5,
    };
}

/// Two apps drawing on one device, and pipelines as they would ask for them.
mod sharing {
    use super::Gpu;
    use super::web::*;
    use crate::SharedPipelines;

    pub(super) const SHADER: &str = "
        @group(0) @binding(0) var<uniform> tint: vec4f;
        override scale: f32 = 1;
        @vertex fn vertex() -> @builtin(position) vec4f { return vec4f(0, 0, 0, scale); }
        @fragment fn fragment() -> @location(0) vec4f { return tint; }
        @fragment fn dimmed() -> @location(0) vec4f { return tint * 0.5; }
        @compute @workgroup_size(1) fn compute() { _ = tint; }
        @compute @workgroup_size(1) fn again() { _ = tint; }
    ";

    pub(super) fn apps() -> ([(Gpu, GpuDevice); 2], SharedPipelines) {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let shared = SharedPipelines::default();
        let apps = [(); 2].map(|()| {
            let mut gpu = Gpu::new(device.clone(), queue.clone()).sharing_pipelines(shared.clone());
            let device = super::web::device(&mut gpu, Vec::new()).unwrap();
            (gpu, device)
        });
        (apps, shared)
    }

    pub(super) fn group_layout(
        gpu: &mut Gpu,
        device: GpuDevice,
        visibility: GpuShaderStage,
    ) -> GpuBindGroupLayout {
        gpu.gpu_device_create_bind_group_layout(
            device,
            GpuBindGroupLayoutDescriptor {
                entries: vec![GpuBindGroupLayoutEntry {
                    binding: 0,
                    visibility,
                    buffer: Some(GpuBufferBindingLayout {
                        type_: Some(GpuBufferBindingType::Uniform),
                        has_dynamic_offset: None,
                        min_binding_size: None,
                    }),
                    sampler: None,
                    texture: None,
                    storage_texture: None,
                }],
                label: None,
            },
        )
    }

    pub(super) fn layout(
        gpu: &mut Gpu,
        device: GpuDevice,
        group: GpuBindGroupLayout,
    ) -> GpuLayoutMode {
        GpuLayoutMode::Specific(gpu.gpu_device_create_pipeline_layout(
            device,
            GpuPipelineLayoutDescriptor {
                bind_group_layouts: vec![Some(group)],
                immediate_size: None,
                label: None,
            },
        ))
    }

    pub(super) fn render(
        module: GpuShaderModule,
        layout: GpuLayoutMode,
    ) -> GpuRenderPipelineDescriptor {
        GpuRenderPipelineDescriptor {
            vertex: GpuVertexState {
                buffers: None,
                module,
                entry_point: Some("vertex".to_owned()),
                constants: None,
            },
            primitive: None,
            depth_stencil: None,
            multisample: None,
            fragment: Some(GpuFragmentState {
                targets: vec![Some(GpuColorTargetState {
                    format: GpuTextureFormat::Rgba8unorm,
                    blend: None,
                    write_mask: None,
                })],
                module,
                entry_point: Some("fragment".to_owned()),
                constants: None,
            }),
            layout,
            label: Some("shared".to_owned()),
        }
    }

    pub(super) fn compute(
        module: GpuShaderModule,
        layout: GpuLayoutMode,
    ) -> GpuComputePipelineDescriptor {
        GpuComputePipelineDescriptor {
            compute: GpuProgrammableStage {
                module,
                entry_point: Some("compute".to_owned()),
                constants: None,
            },
            layout,
            label: None,
        }
    }

    pub(super) fn wgpu_render(gpu: &Gpu, pipeline: GpuRenderPipeline) -> wgpu::RenderPipeline {
        gpu.pipelines
            .get(pipeline.0, "pipeline")
            .unwrap()
            .pipeline
            .clone()
    }
}
