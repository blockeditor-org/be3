use be_wasm_gpu_abi::{host, tickets, webgpu as web};

const SIZE: u32 = 8;

const SHADER: &str = "
override shade: f32 = 0.0;
@group(0) @binding(0) var<uniform> tint: vec4<f32>;
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0);
    return vec4<f32>(corner, 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(tint.rgb * shade, 1.0);
}
";

pub(crate) async fn run() {
    let gpu = web::get_gpu();
    // An option of a record of options, of a string, an enum and flat and joined bools.
    let options = web::GpuRequestAdapterOptions {
        feature_level: Some("core".to_owned()),
        power_preference: Some(web::GpuPowerPreference::LowPower),
        force_fallback_adapter: Some(false),
        xr_compatible: None,
    };
    let adapter = tickets::request_adapter(&gpu, Some(&options))
        .await
        .expect("the host has an adapter");
    let limits = limits_asked(&adapter);
    refuses_a_device(&adapter).await;
    let device = tickets::request_device(
        &adapter,
        Some(web::GpuDeviceDescriptor {
            required_features: Some(vec![web::GpuFeatureName::CoreFeaturesAndLimits]),
            required_limits: Some(limits),
            default_queue: Some(web::GpuQueueDescriptor {
                label: Some("the queue".to_owned()),
            }),
            label: Some("the device — ünïcode".to_owned()),
        }),
    )
    .await
    .expect("a device within the adapter's limits is given");
    assert!(device.features().has("core-features-and-limits"));
    assert!(!device.features().has(""), "no feature has no name");
    let queue = device.queue();

    strings(&device);
    writes(&device, &queue);
    raises(&device).await;
    says_what_is_wrong_with_a_shader(&device).await;
    draws(&device, &queue).await;
    maps(&device, &queue).await;
    presents(&device);

    // A handle answered by a ticket, and one dropped unread.
    let lost = tickets::lost(&device);
    drop(tickets::on_uncaptured_error(&device));
    device.destroy();
    let info = lost.await;
    assert_eq!(info.reason(), web::GpuDeviceLostReason::Destroyed);
}

/// Limits to ask of a device: what a resource of strings and options of u64 answers in every
/// shape it has, given up to the host with the descriptor that holds it.
fn limits_asked(adapter: &web::GpuAdapter) -> web::RecordOptionGpuSize64 {
    let offered = adapter.limits();
    assert!(offered.max_texture_dimension2_d() >= 2048);
    let largest = offered.max_buffer_size();
    assert!(largest >= 256, "a u64 comes back whole: {largest}");

    let limits = web::RecordOptionGpuSize64::new();
    limits.add("maxBindGroups", Some(1));
    limits.add("maxBufferSize", None);
    limits.add("dropped", Some(u64::MAX));
    assert_eq!(limits.get("dropped"), Some(Some(u64::MAX)));
    assert_eq!(limits.get("maxBufferSize"), Some(None));
    assert_eq!(limits.get("missing"), None);
    limits.remove("dropped");
    assert!(limits.has("maxBindGroups") && !limits.has("dropped"));
    let mut entries = limits.entries();
    entries.sort();
    assert_eq!(
        entries,
        [
            ("maxBindGroups".to_owned(), Some(1)),
            ("maxBufferSize".to_owned(), None)
        ]
    );
    let mut keys = limits.keys();
    keys.sort();
    assert_eq!(keys, ["maxBindGroups", "maxBufferSize"]);
    let mut values = limits.values();
    values.sort();
    assert_eq!(values, [None, Some(1)]);
    limits
}

/// A result whose error is a record of a variant and a string, answered by a ticket.
async fn refuses_a_device(adapter: &web::GpuAdapter) {
    let limits = web::RecordOptionGpuSize64::new();
    limits.add("no such limit", Some(1));
    let refused = tickets::request_device(
        adapter,
        Some(web::GpuDeviceDescriptor {
            required_features: None,
            required_limits: Some(limits),
            default_queue: None,
            label: None,
        }),
    )
    .await
    .expect_err("an unknown limit is refused");
    assert!(
        matches!(refused.kind, web::RequestDeviceErrorKind::OperationError),
        "{refused:?}"
    );
    assert!(refused.message.contains("no such limit"), "{refused:?}");
}

/// Strings both ways: empty, longer than one byte a character, and longer than a page.
fn strings(device: &web::GpuDevice) {
    let long = "a name — ".repeat(10_000);
    for label in ["", "ünïcode ✓ 🙂", &long] {
        let sampler = device.create_sampler(Some(&web::GpuSamplerDescriptor {
            address_mode_u: Some(web::GpuAddressMode::Repeat),
            address_mode_v: None,
            address_mode_w: None,
            mag_filter: Some(web::GpuFilterMode::Linear),
            min_filter: Some(web::GpuFilterMode::Linear),
            mipmap_filter: Some(web::GpuMipmapFilterMode::Linear),
            lod_min_clamp: Some(0.5),
            lod_max_clamp: Some(4.25),
            compare: None,
            max_anisotropy: Some(1),
            label: Some(label.to_owned()),
        }));
        assert_eq!(sampler.label(), label);
        sampler.set_label("another");
        assert_eq!(sampler.label(), "another");
    }
}

/// Lists of bytes, options of u64 beside them, and errors answered at once.
fn writes(device: &web::GpuDevice, queue: &web::GpuQueue) {
    let buffer = device.create_buffer(&web::GpuBufferDescriptor {
        size: 16,
        usage: web::GpuBufferUsage::COPY_DST | web::GpuBufferUsage::VERTEX,
        mapped_at_creation: None,
        label: Some("written".to_owned()),
    });
    assert_eq!(buffer.size(), 16);
    assert_eq!(
        buffer.usage(),
        web::GpuBufferUsage::COPY_DST | web::GpuBufferUsage::VERTEX
    );
    queue
        .write_buffer_with_copy(&buffer, 0, &[1, 2, 3, 4], None, None)
        .expect("four bytes are written");
    queue
        .write_buffer_with_copy(&buffer, 0, &[], None, None)
        .expect("none are");
    let refused = queue
        .write_buffer_with_copy(&buffer, 0, &[1, 2, 3, 4], Some(2), Some(8))
        .expect_err("eight bytes from the third of four are refused");
    assert!(!refused.message.is_empty());
    let unmapped = buffer
        .get_mapped_range_get_with_copy(None, None)
        .expect_err("a buffer never mapped has no range");
    assert!(!unmapped.message.is_empty());
}

/// A result of an option of a handle, answered by a ticket, and the handle's own answers.
async fn raises(device: &web::GpuDevice) {
    device.push_error_scope(web::GpuErrorFilter::Validation);
    let nothing = tickets::pop_error_scope(device)
        .await
        .expect("the scope pops");
    assert!(nothing.is_none(), "nothing was raised");

    device.push_error_scope(web::GpuErrorFilter::Validation);
    let _invalid = device.create_buffer(&web::GpuBufferDescriptor {
        size: 16,
        usage: web::GpuBufferUsage::MAP_READ | web::GpuBufferUsage::MAP_WRITE,
        mapped_at_creation: Some(false),
        label: None,
    });
    let error = tickets::pop_error_scope(device)
        .await
        .expect("the scope pops")
        .expect("a buffer mapped both ways is refused");
    assert!(matches!(error.kind(), web::GpuErrorKind::ValidationError));
    assert!(!error.message().is_empty());

    // A stream, whose ticket the host is told of once it is dropped.
    assert!(!tickets::waiting(), "every ticket so far has settled");
    let errors = tickets::on_uncaptured_error(device);
    assert!(tickets::waiting());
    drop(errors);
    assert!(tickets::waiting(), "the host has yet to hear of it");
    tickets::settle(false);
    assert!(!tickets::waiting());

    let empty = tickets::pop_error_scope(device).await;
    let empty = empty.expect_err("there is no scope left");
    assert!(!empty.message.is_empty());
}

/// A list of handles.
async fn says_what_is_wrong_with_a_shader(device: &web::GpuDevice) {
    device.push_error_scope(web::GpuErrorFilter::Validation);
    let module = shader(device, "fn main() {\n    let x = ;\n}\n");
    let info = tickets::get_compilation_info(&module).await;
    let messages = info.messages();
    let [message] = messages.as_slice() else {
        panic!("one message says what is wrong, not {messages:?}");
    };
    assert_eq!(message.type_(), web::GpuCompilationMessageType::Error);
    assert_eq!(message.line_num(), 2);
    assert!(!message.message().is_empty());
    let raised = tickets::pop_error_scope(device).await;
    assert!(raised.expect("the scope pops").is_some());
}

fn shader(device: &web::GpuDevice, code: &str) -> web::GpuShaderModule {
    device.create_shader_module(&web::GpuShaderModuleDescriptor {
        code: code.to_owned(),
        compilation_hints: None,
        label: None,
    })
}

/// A picture drawn through more parameters than are passed flat, lists of options of records and
/// of variants, floats, doubles and constants, read back pixel by pixel.
async fn draws(device: &web::GpuDevice, queue: &web::GpuQueue) {
    device.push_error_scope(web::GpuErrorFilter::Validation);
    let texture = device.create_texture(&web::GpuTextureDescriptor {
        size: extent(),
        mip_level_count: Some(1),
        sample_count: Some(1),
        dimension: Some(web::GpuTextureDimension::D2),
        format: web::GpuTextureFormat::Rgba8unorm,
        usage: web::GpuTextureUsage::RENDER_ATTACHMENT | web::GpuTextureUsage::COPY_SRC,
        view_formats: Some(Vec::new()),
        texture_binding_view_dimension: None,
        label: Some("the picture".to_owned()),
    });
    assert_eq!((texture.width(), texture.height()), (SIZE, SIZE));
    assert_eq!(texture.format(), web::GpuTextureFormat::Rgba8unorm);
    let view = texture.create_view(Some(&web::GpuTextureViewDescriptor {
        format: Some(web::GpuTextureFormat::Rgba8unorm),
        dimension: Some(web::GpuTextureViewDimension::D2),
        usage: None,
        aspect: Some(web::GpuTextureAspect::All),
        base_mip_level: Some(0),
        mip_level_count: Some(1),
        base_array_layer: Some(0),
        array_layer_count: Some(1),
        swizzle: None,
        label: None,
    }));

    let tint = device.create_buffer(&web::GpuBufferDescriptor {
        size: 512,
        usage: web::GpuBufferUsage::COPY_DST | web::GpuBufferUsage::UNIFORM,
        mapped_at_creation: None,
        label: None,
    });
    let color: Vec<u8> = [1.0f32, 0.0, 1.0, 1.0]
        .iter()
        .flat_map(|channel| channel.to_le_bytes())
        .collect();
    queue
        .write_buffer_with_copy(&tint, 256, &color, None, None)
        .expect("the tint is written");
    let group_layout =
        device.create_bind_group_layout(&web::GpuBindGroupLayoutDescriptor {
            entries: vec![web::GpuBindGroupLayoutEntry {
                binding: 0,
                visibility: web::GpuShaderStage::FRAGMENT,
                buffer: Some(web::GpuBufferBindingLayout {
                    type_: Some(web::GpuBufferBindingType::Uniform),
                    has_dynamic_offset: Some(true),
                    min_binding_size: Some(16),
                }),
                sampler: None,
                texture: None,
                storage_texture: None,
            }],
            label: None,
        });
    let group = device.create_bind_group(&web::GpuBindGroupDescriptor {
        layout: &group_layout,
        entries: vec![web::GpuBindGroupEntry {
            binding: 0,
            resource: web::GpuBindingResource::GpuBufferBinding(web::GpuBufferBinding {
                buffer: &tint,
                offset: Some(0),
                size: Some(16),
            }),
        }],
        label: None,
    });
    let layout = device.create_pipeline_layout(&web::GpuPipelineLayoutDescriptor {
        bind_group_layouts: vec![Some(&group_layout)],
        immediate_size: None,
        label: None,
    });
    let module = shader(device, SHADER);
    let constants = web::RecordGpuPipelineConstantValue::new();
    constants.add("shade", 0.5);
    assert_eq!(constants.get("shade"), Some(0.5));
    assert_eq!(constants.values(), [0.5]);
    let pipeline = tickets::create_render_pipeline_async(
        device,
        web::GpuRenderPipelineDescriptor {
            vertex: web::GpuVertexState {
                buffers: None,
                module: &module,
                entry_point: Some("vs_main".to_owned()),
                constants: None,
            },
            primitive: Some(web::GpuPrimitiveState {
                topology: Some(web::GpuPrimitiveTopology::TriangleList),
                strip_index_format: None,
                front_face: Some(web::GpuFrontFace::Ccw),
                cull_mode: Some(web::GpuCullMode::None),
                unclipped_depth: None,
            }),
            depth_stencil: None,
            multisample: Some(web::GpuMultisampleState {
                count: Some(1),
                mask: Some(u32::MAX),
                alpha_to_coverage_enabled: Some(false),
            }),
            fragment: Some(web::GpuFragmentState {
                targets: vec![Some(web::GpuColorTargetState {
                    format: web::GpuTextureFormat::Rgba8unorm,
                    blend: None,
                    write_mask: Some(web::GpuColorWrite::ALL),
                })],
                module: &module,
                entry_point: Some("fs_main".to_owned()),
                constants: Some(constants),
            }),
            layout: web::GpuLayoutMode::Specific(&layout),
            label: Some("the pipeline".to_owned()),
        },
    )
    .await
    .expect("the pipeline is made");

    let bundling = device.create_render_bundle_encoder(&web::GpuRenderBundleEncoderDescriptor {
        depth_read_only: None,
        stencil_read_only: None,
        color_formats: vec![Some(web::GpuTextureFormat::Rgba8unorm)],
        depth_stencil_format: None,
        sample_count: Some(1),
        label: None,
    });
    bundling.set_pipeline(&pipeline);
    bundling
        .set_bind_group(0, Some(&group), Some(&[0, 256, 0]), Some(1), Some(1))
        .expect("the second offset is within the three");
    bundling.draw(3, Some(1), None, Some(0));
    let bundle = bundling.finish(Some(&web::GpuRenderBundleDescriptor {
        label: Some("the bundle".to_owned()),
    }));

    let encoder = device.create_command_encoder(Some(&web::GpuCommandEncoderDescriptor {
        label: Some("drawing".to_owned()),
    }));
    let pass = encoder.begin_render_pass(&web::GpuRenderPassDescriptor {
        color_attachments: vec![Some(web::GpuRenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            clear_value: Some(web::GpuColor {
                r: 0.0,
                g: 1.0,
                b: 0.0,
                a: 1.0,
            }),
            load_op: web::GpuLoadOp::Clear,
            store_op: web::GpuStoreOp::Store,
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
        max_draw_count: None,
        label: None,
    });
    let past = pass
        .set_bind_group(0, None, Some(&[256, 512]), Some(1), Some(4))
        .expect_err("four offsets from the second of two are refused");
    assert!(matches!(past.kind, web::SetBindGroupErrorKind::RangeError));
    pass.set_viewport(0.0, 0.0, SIZE as f32, SIZE as f32, 0.0, 1.0);
    pass.set_scissor_rect(0, 0, SIZE / 2, SIZE);
    pass.set_blend_constant(web::GpuColor {
        r: 0.25,
        g: 0.5,
        b: 0.75,
        a: 1.0,
    });
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, Some(&group), Some(&[256]), None, None)
        .expect("one offset for one dynamic buffer");
    pass.draw(3, None, None, None);
    // It draws what was just drawn over again.
    pass.execute_bundles(&[&bundle]);
    pass.end();

    let row = 256;
    let read = device.create_buffer(&web::GpuBufferDescriptor {
        size: u64::from(row * SIZE),
        usage: web::GpuBufferUsage::COPY_DST | web::GpuBufferUsage::MAP_READ,
        mapped_at_creation: None,
        label: None,
    });
    encoder.copy_texture_to_buffer(
        &web::GpuTexelCopyTextureInfo {
            texture: &texture,
            mip_level: Some(0),
            origin: Some(web::GpuOrigin3D {
                x: Some(0),
                y: None,
                z: Some(0),
            }),
            aspect: None,
        },
        &web::GpuTexelCopyBufferInfo {
            buffer: &read,
            offset: Some(0),
            bytes_per_row: Some(row),
            rows_per_image: Some(SIZE),
        },
        extent(),
    );
    let commands = encoder.finish(None);
    queue.submit(&[&commands]);
    tickets::on_submitted_work_done(queue).await;
    let raised = tickets::pop_error_scope(device)
        .await
        .expect("the scope pops");
    assert!(
        raised.is_none(),
        "nothing drawn is refused, not {:?}",
        raised.map(|error| error.message())
    );

    tickets::map_async(&read, web::GpuMapMode::READ, None, None)
        .await
        .expect("the copy maps");
    let pixels = read
        .get_mapped_range_get_with_copy(None, None)
        .expect("it is mapped");
    let pixel = |x: usize| <[u8; 4]>::try_from(&pixels[x * 4..x * 4 + 4]).unwrap();
    // A noop device, which be-wasm-host's tests also run this on, draws nothing.
    if pixels.iter().any(|byte| *byte != 0) {
        assert_eq!(pixel(6), [0, 255, 0, 255], "cleared past the scissor");
        let [red, green, blue, alpha] = pixel(1);
        assert!(
            (126..=129).contains(&red) && green == 0 && blue == red && alpha == 255,
            "the tint at half its shade, not {:?}",
            pixel(1)
        );
    }
    read.unmap().expect("it unmaps");
}

fn extent() -> web::GpuExtent3D {
    web::GpuExtent3D {
        width: SIZE,
        height: Some(SIZE),
        depth_or_array_layers: Some(1),
    }
}

/// What a mapped buffer holds, both ways, and tickets that settle at once and failed.
async fn maps(device: &web::GpuDevice, queue: &web::GpuQueue) {
    let size = 100_000;
    let source = device.create_buffer(&web::GpuBufferDescriptor {
        size,
        usage: web::GpuBufferUsage::MAP_WRITE | web::GpuBufferUsage::COPY_SRC,
        mapped_at_creation: Some(true),
        label: None,
    });
    assert_eq!(source.map_state(), web::GpuBufferMapState::Mapped);
    let written: Vec<u8> = (0..size).map(|index| (index % 251) as u8).collect();
    source
        .get_mapped_range_set_with_copy(&written, None, Some(size))
        .expect("it is mapped");
    source.unmap().expect("it unmaps");
    let read = device.create_buffer(&web::GpuBufferDescriptor {
        size,
        usage: web::GpuBufferUsage::MAP_READ | web::GpuBufferUsage::COPY_DST,
        mapped_at_creation: None,
        label: None,
    });
    let encoder = device.create_command_encoder(None);
    encoder.copy_buffer_to_buffer(&source, None, &read, Some(0), Some(size));
    let commands = encoder.finish(None);
    queue.submit(&[&commands]);
    tickets::map_async(&read, web::GpuMapMode::READ, Some(0), Some(size))
        .await
        .expect("it maps");
    let range = read
        .get_mapped_range_get_with_copy(Some(99_992), Some(8))
        .expect("it is mapped");
    let copied = read
        .get_mapped_range_get_with_copy(None, None)
        .expect("it is mapped");
    assert_eq!(copied.len(), written.len());
    assert_eq!(range, copied[99_992..], "a part is that of the whole");
    if copied.iter().any(|byte| *byte != 0) {
        assert!(copied == written, "every byte comes back");
    }
    read.unmap().expect("it unmaps");

    // Cut short: the ticket settles with why.
    let mapping = tickets::map_async(&read, web::GpuMapMode::READ, None, None);
    read.unmap().expect("it unmaps");
    let failed = mapping
        .await
        .expect_err("it was unmapped before it settled");
    assert!(matches!(failed.kind, web::MapAsyncErrorKind::AbortError));
    assert!(!failed.message.is_empty());
}

/// be3:gpu/host's own: an owned record of options answered, a list of records in an option given.
fn presents(device: &web::GpuDevice) {
    let context = host::surface(3);
    assert!(context.get_configuration().is_none());
    context.configure(&web::GpuCanvasConfiguration {
        device,
        format: web::GpuTextureFormat::Rgba8unorm,
        usage: Some(web::GpuTextureUsage::RENDER_ATTACHMENT),
        view_formats: Some(vec![web::GpuTextureFormat::Rgba8unorm]),
        color_space: Some(web::PredefinedColorSpace::Srgb),
        tone_mapping: Some(web::GpuCanvasToneMapping {
            mode: Some(web::GpuCanvasToneMappingMode::Standard),
        }),
        alpha_mode: Some(web::GpuCanvasAlphaMode::Premultiplied),
    });
    host::resize(&context, 20, 10);
    let configured = context.get_configuration().expect("it is configured");
    assert_eq!(configured.format, web::GpuTextureFormat::Rgba8unorm);
    assert_eq!(
        configured.view_formats,
        Some(vec![web::GpuTextureFormat::Rgba8unorm])
    );
    assert_eq!(
        configured.alpha_mode,
        Some(web::GpuCanvasAlphaMode::Premultiplied)
    );
    let texture = context.get_current_texture();
    assert!(texture.width() >= 20 && texture.height() >= 10);
    assert_eq!(host::age(&context), 0, "it was never drawn");
    host::present(
        &context,
        Some(&[host::CanvasRect {
            x: 1,
            y: 2,
            width: 3,
            height: 4,
        }]),
    );
    assert!(
        host::import_texture(u64::MAX).is_none(),
        "nothing shares that image"
    );
}
