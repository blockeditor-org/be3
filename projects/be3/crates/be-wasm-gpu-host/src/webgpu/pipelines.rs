//! Pipelines: what one is made of, looked up when it is asked for, and made at once
//! (`create-*-pipeline`) or, for `create-*-pipeline-async`, natively on one of a few threads of
//! the app's own, settled through the poll once made. A browser has no threads for it (the shim
//! makes it at once, settled at the next poll).

use std::sync::{Arc, mpsc};

use crate::canonical::{tickets, webgpu as web};
use be_wasm_gpu_convert::Convert;
use be_wasm_gpu_convert::allowed::Allowed;

use super::shared::{ComputeKey, RenderKey};
use super::{AppPipeline, Failure, Kind, Module, PipelineLayout, SharedPipelines, limits};
use crate::Gpu;

/// What a render pipeline is made of, owned, so that it can be made on another thread.
pub(crate) struct RenderParts {
    pub(super) descriptor: web::GpuRenderPipelineDescriptor,
    pub(super) layout: Option<PipelineLayout>,
    pub(super) vertex_module: Module,
    pub(super) fragment_module: Option<Module>,
    pub(super) vertex_constants: Vec<(String, f64)>,
    pub(super) fragment_constants: Vec<(String, f64)>,
    pub(super) allowed: Allowed,
    pub(super) limits: Option<wgpu::Limits>,
}

impl RenderParts {
    pub(super) fn make(
        self,
        device: &wgpu::Device,
        shared: &SharedPipelines,
    ) -> Result<AppPipeline<wgpu::RenderPipeline>, Failure> {
        let layouts = self.descriptor.vertex.buffers.clone().unwrap_or_default();
        let attributes: Vec<Vec<wgpu::VertexAttribute>> = layouts
            .iter()
            .map(|layout| {
                layout
                    .iter()
                    .flat_map(|layout| &layout.attributes)
                    .map(|attribute| wgpu::VertexAttribute {
                        format: attribute.format.convert(),
                        offset: attribute.offset,
                        shader_location: attribute.shader_location,
                    })
                    .collect()
            })
            .collect();
        let buffers: Vec<_> = layouts
            .iter()
            .zip(&attributes)
            .map(|(layout, attributes)| {
                layout.as_ref().map(|layout| wgpu::VertexBufferLayout {
                    array_stride: layout.array_stride,
                    step_mode: layout
                        .step_mode
                        .map_or(wgpu::VertexStepMode::Vertex, Convert::convert),
                    attributes,
                })
            })
            .collect();
        let targets: Vec<Option<wgpu::ColorTargetState>> = self
            .descriptor
            .fragment
            .as_ref()
            .map(|fragment| {
                fragment
                    .targets
                    .iter()
                    .map(|target| {
                        target.as_ref().map(|target| wgpu::ColorTargetState {
                            format: target.format.convert(),
                            blend: target.blend.map(|blend| wgpu::BlendState {
                                color: blend.color.convert(),
                                alpha: blend.alpha.convert(),
                            }),
                            write_mask: target
                                .write_mask
                                .map_or(wgpu::ColorWrites::ALL, Convert::convert),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(limits) = &self.limits {
            limits::render_pipeline(limits, &buffers, targets.len())?;
        }
        let primitive = self.descriptor.primitive.unwrap_or(web::GpuPrimitiveState {
            topology: None,
            strip_index_format: None,
            front_face: None,
            cull_mode: None,
            unclipped_depth: None,
        });
        let multisample = self
            .descriptor
            .multisample
            .unwrap_or(web::GpuMultisampleState {
                count: None,
                mask: None,
                alpha_to_coverage_enabled: None,
            });
        let vertex_constants: Vec<(&str, f64)> = self
            .vertex_constants
            .iter()
            .map(|(key, value)| (key.as_str(), *value))
            .collect();
        let fragment_constants: Vec<(&str, f64)> = self
            .fragment_constants
            .iter()
            .map(|(key, value)| (key.as_str(), *value))
            .collect();
        let wgpu_descriptor = wgpu::RenderPipelineDescriptor {
            label: self.descriptor.label.as_deref(),
            layout: self.layout.as_ref().map(|layout| &layout.layout),
            vertex: wgpu::VertexState {
                module: &self.vertex_module.module,
                entry_point: self.descriptor.vertex.entry_point.as_deref(),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &vertex_constants,
                    ..Default::default()
                },
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: primitive
                    .topology
                    .map_or(wgpu::PrimitiveTopology::TriangleList, Convert::convert),
                strip_index_format: primitive.strip_index_format.map(Convert::convert),
                front_face: primitive
                    .front_face
                    .map_or(wgpu::FrontFace::Ccw, Convert::convert),
                cull_mode: match primitive.cull_mode {
                    None | Some(web::GpuCullMode::None) => None,
                    Some(web::GpuCullMode::Front) => Some(wgpu::Face::Front),
                    Some(web::GpuCullMode::Back) => Some(wgpu::Face::Back),
                },
                unclipped_depth: primitive.unclipped_depth.unwrap_or(false),
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: self
                .descriptor
                .depth_stencil
                .map(|state| wgpu::DepthStencilState {
                    format: state.format.convert(),
                    depth_write_enabled: state.depth_write_enabled,
                    depth_compare: state.depth_compare.map(Convert::convert),
                    stencil: wgpu::StencilState {
                        front: state.stencil_front.convert(),
                        back: state.stencil_back.convert(),
                        read_mask: state.stencil_read_mask.unwrap_or(u32::MAX),
                        write_mask: state.stencil_write_mask.unwrap_or(u32::MAX),
                    },
                    bias: wgpu::DepthBiasState {
                        constant: state.depth_bias.unwrap_or(0),
                        slope_scale: state.depth_bias_slope_scale.unwrap_or(0.0),
                        clamp: state.depth_bias_clamp.unwrap_or(0.0),
                    },
                }),
            multisample: wgpu::MultisampleState {
                count: multisample.count.unwrap_or(1),
                mask: u64::from(multisample.mask.unwrap_or(u32::MAX)),
                alpha_to_coverage_enabled: multisample.alpha_to_coverage_enabled.unwrap_or(false),
            },
            fragment: self
                .fragment_module
                .as_ref()
                .map(|module| wgpu::FragmentState {
                    module: &module.module,
                    entry_point: self
                        .descriptor
                        .fragment
                        .as_ref()
                        .and_then(|fragment| fragment.entry_point.as_deref()),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &fragment_constants,
                        ..Default::default()
                    },
                    targets: &targets,
                }),
            multiview_mask: None,
            cache: None,
        };
        self.allowed
            .render_pipeline(&wgpu_descriptor)
            .map_err(Failure::validation)?;
        let key = || {
            RenderKey::of(
                &wgpu_descriptor,
                self.layout.as_ref(),
                &self.vertex_module,
                self.fragment_module.as_ref(),
            )
        };
        Ok(shared.render().get_or_make(device, key, || {
            shared.making(|cache| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    cache,
                    ..wgpu_descriptor.clone()
                })
            })
        }))
    }
}

/// What a compute pipeline is made of, as `RenderParts`.
pub(crate) struct ComputeParts {
    pub(super) descriptor: web::GpuComputePipelineDescriptor,
    pub(super) layout: Option<PipelineLayout>,
    pub(super) module: Module,
    pub(super) constants: Vec<(String, f64)>,
}

impl ComputeParts {
    pub(super) fn make(
        self,
        device: &wgpu::Device,
        shared: &SharedPipelines,
    ) -> Result<AppPipeline<wgpu::ComputePipeline>, Failure> {
        let constants: Vec<(&str, f64)> = self
            .constants
            .iter()
            .map(|(key, value)| (key.as_str(), *value))
            .collect();
        let wgpu_descriptor = wgpu::ComputePipelineDescriptor {
            label: self.descriptor.label.as_deref(),
            layout: self.layout.as_ref().map(|layout| &layout.layout),
            module: &self.module.module,
            entry_point: self.descriptor.compute.entry_point.as_deref(),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            cache: None,
        };
        let key = || ComputeKey::of(&wgpu_descriptor, self.layout.as_ref(), &self.module);
        Ok(shared.compute().get_or_make(device, key, || {
            shared.making(|cache| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    cache,
                    ..wgpu_descriptor.clone()
                })
            })
        }))
    }
}

/// A pipeline to make.
pub(crate) enum Job {
    Render(Box<RenderParts>),
    Compute(Box<ComputeParts>),
}

enum Made {
    Render(AppPipeline<wgpu::RenderPipeline>),
    Compute(AppPipeline<wgpu::ComputePipeline>),
}

type Answer = Result<Made, (web::GpuPipelineErrorReason, String)>;

/// What an async pipeline's ticket settles with: its handle, or why it was not made.
fn settled(kind: Kind, made: Result<u32, web::CreatePipelineError>) -> tickets::Answer {
    match kind {
        Kind::RenderPipeline => tickets::Answer::RenderPipeline(made.map(web::GpuRenderPipeline)),
        _ => tickets::Answer::ComputePipeline(made.map(web::GpuComputePipeline)),
    }
}

/// A pipeline being made for an app device's ticket.
pub(crate) struct Making {
    pub(super) ticket: u32,
    id: u64,
    kind: Kind,
    device: u32,
    label: Option<String>,
    /// Held while the ticket waits: a job whose `Making` is gone (its ticket was dropped, or
    /// the app stopped) is not made, and wakes nobody.
    _waiting: Arc<()>,
}

/// An app's async pipelines: those being made, and the answers of those made, in the order
/// they were made.
pub(crate) struct Pipelines {
    pub(super) making: Vec<Making>,
    answered: mpsc::Sender<(u64, Answer)>,
    answers: mpsc::Receiver<(u64, Answer)>,
    count: u64,
    #[cfg(not(target_arch = "wasm32"))]
    workers: Workers,
}

impl Default for Pipelines {
    fn default() -> Self {
        let (answered, answers) = mpsc::channel();
        Self {
            making: Vec::new(),
            answered,
            answers,
            count: 0,
            #[cfg(not(target_arch = "wasm32"))]
            workers: Workers::default(),
        }
    }
}

/// How many threads make an app's pipelines at most: an app that asks for thousands at once
/// waits for them in turn rather than taking the host's cores or its threads.
#[cfg(not(target_arch = "wasm32"))]
const WORKERS: usize = 2;

#[cfg(not(target_arch = "wasm32"))]
type Task = Box<dyn FnOnce() + Send>;

/// The threads making an app's pipelines, started with its first async pipeline. They stop
/// once the app's `Gpu` is dropped, which lets go of `queue`, after the job each is making.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Workers {
    queue: Option<mpsc::Sender<Task>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Workers {
    fn run(&mut self, task: Task) -> Result<(), String> {
        if self.queue.is_none() {
            let (queue, tasks) = mpsc::channel::<Task>();
            let tasks = Arc::new(std::sync::Mutex::new(tasks));
            let count =
                std::thread::available_parallelism().map_or(1, |count| count.get().min(WORKERS));
            let started = (0..count)
                .filter(|_| {
                    let tasks = Arc::clone(&tasks);
                    std::thread::Builder::new()
                        .name("app pipelines".to_owned())
                        .spawn(move || {
                            be_wasm_thread_priority::normal();
                            loop {
                                // The lock is let go of before the task runs.
                                let task = tasks
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .recv();
                                match task {
                                    Ok(task) => task(),
                                    Err(_) => return,
                                }
                            }
                        })
                        .is_ok()
                })
                .count();
            if started == 0 {
                return Err("no thread could be started to make the pipeline".to_owned());
            }
            self.queue = Some(queue);
        }
        self.queue
            .as_ref()
            .map_or(Err(()), |queue| queue.send(task).map_err(|_| ()))
            .map_err(|()| "the threads making pipelines stopped".to_owned())
    }
}

impl Job {
    /// Makes the pipeline inside scopes of its own, which on a native device are the making
    /// thread's alone, so they catch only what this pipeline got wrong, and nothing it gets
    /// wrong reaches the device's uncaptured errors. A panic in making it is contained, and
    /// answered as an internal error.
    fn made(self, device: &wgpu::Device, shared: &SharedPipelines) -> Answer {
        be_wasm_panic::contain(|| self.made_in_scopes(device, shared)).unwrap_or_else(|panic| {
            Err((
                web::GpuPipelineErrorReason::Internal,
                format!("making the pipeline panicked: {panic}"),
            ))
        })
    }

    fn made_in_scopes(self, device: &wgpu::Device, shared: &SharedPipelines) -> Answer {
        let filters = [
            (
                wgpu::ErrorFilter::Validation,
                web::GpuPipelineErrorReason::Validation,
            ),
            (
                wgpu::ErrorFilter::OutOfMemory,
                web::GpuPipelineErrorReason::Internal,
            ),
            (
                wgpu::ErrorFilter::Internal,
                web::GpuPipelineErrorReason::Internal,
            ),
        ];
        let scopes: Vec<(wgpu::ErrorScopeGuard, web::GpuPipelineErrorReason)> = filters
            .into_iter()
            .map(|(filter, reason)| (device.push_error_scope(filter), reason))
            .collect();
        let made = match self {
            Job::Render(parts) => parts.make(device, shared).map(Made::Render),
            Job::Compute(parts) => parts.make(device, shared).map(Made::Compute),
        };
        // Popped innermost first; an internal error is told before a validation one.
        let mut caught = None;
        for (scope, reason) in scopes.into_iter().rev() {
            if let Some(message) = crate::caught(scope.pop()) {
                caught.get_or_insert((reason, message));
            }
        }
        match (made, caught) {
            (Ok(made), None) => Ok(made),
            (Ok(_), Some(caught)) => Err(caught),
            (Err(failure), _) => Err((web::GpuPipelineErrorReason::Validation, failure.message)),
        }
    }
}

fn refused(reason: web::GpuPipelineErrorReason, message: String) -> web::CreatePipelineError {
    web::CreatePipelineError {
        kind: web::CreatePipelineErrorKind::GpuPipelineError(reason),
        message,
    }
}

impl Gpu {
    /// Makes `job`'s pipeline for `device`'s ticket: natively on one of the app's pipeline
    /// threads, settled by the poll once made (the thread wakes the app); at once in a browser.
    /// `kind` is the kind of pipeline `job` makes.
    pub(super) fn compile(
        &mut self,
        device: u32,
        kind: Kind,
        label: Option<String>,
        job: Result<Job, Failure>,
        ticket: u32,
    ) {
        let job = match job {
            // As in WebGPU, a lost device's pipeline is invalid rather than refused.
            _ if self.device_lost(device) => {
                let invalid = self.invalid_pipeline(kind, device, label.as_deref());
                self.web.settle(ticket, settled(kind, Ok(invalid)));
                return self.settling.wake();
            }
            Ok(job) => job,
            Err(failure) => {
                let refusal = refused(web::GpuPipelineErrorReason::Validation, failure.message);
                self.web.settle(ticket, settled(kind, Err(refusal)));
                return self.settling.wake();
            }
        };
        let pipelines = &mut self.web.pipelines;
        pipelines.count += 1;
        let id = pipelines.count;
        let answered = pipelines.answered.clone();
        let waiting = Arc::new(());
        #[cfg(not(target_arch = "wasm32"))]
        {
            let gpu = self.device.clone();
            let shared = self.shared.clone();
            let waker = self.settling.waker();
            let alive = Arc::downgrade(&waiting);
            let run = pipelines.workers.run(Box::new(move || {
                if alive.strong_count() == 0 {
                    return;
                }
                let answer = job.made(&gpu, &shared);
                drop((gpu, shared));
                if alive.strong_count() > 0 && answered.send((id, answer)).is_ok() {
                    waker.wake();
                }
            }));
            if let Err(message) = run {
                let refusal = refused(web::GpuPipelineErrorReason::Internal, message);
                self.web.settle(ticket, settled(kind, Err(refusal)));
                return self.settling.wake();
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = answered.send((id, job.made(&self.device, &self.shared)));
            self.settling.wake();
        }
        self.web.pipelines.making.push(Making {
            ticket,
            id,
            kind,
            device,
            label,
            _waiting: waiting,
        });
    }

    /// Settles every pipeline made since the last poll; with `wait`, when none was and one is
    /// being made, first blocks until one is.
    pub(super) fn settle_pipelines(&mut self, wait: bool) {
        let mut answers: Vec<(u64, Answer)> = self.web.pipelines.answers.try_iter().collect();
        if wait && answers.is_empty() && !self.web.pipelines.making.is_empty() {
            // Every job being made answers, or panics and answers so: the wait ends.
            answers.extend(self.web.pipelines.answers.recv().ok());
            answers.extend(self.web.pipelines.answers.try_iter());
        }
        for (id, answer) in answers {
            let making = &mut self.web.pipelines.making;
            // A dropped ticket's pipeline may still answer; it is let go of.
            if let Some(at) = making.iter().position(|making| making.id == id) {
                let making = making.remove(at);
                self.settle_pipeline(making, answer);
            }
        }
    }

    fn settle_pipeline(&mut self, making: Making, answer: Answer) {
        let Making {
            kind,
            device,
            label,
            ticket,
            ..
        } = making;
        let answer = match answer {
            // Lost while it was made: invalid, whatever making it met.
            _ if self.device_lost(device) => {
                Ok(self.invalid_pipeline(kind, device, label.as_deref()))
            }
            Err((reason, message)) => Err(refused(reason, message)),
            Ok(Made::Render(pipeline)) => {
                let handle = self.pipelines.insert(pipeline);
                self.own(Kind::RenderPipeline, handle, Some(device), label.as_deref());
                Ok(handle)
            }
            Ok(Made::Compute(pipeline)) => {
                let handle = self.compute_pipelines.insert(pipeline);
                self.own(
                    Kind::ComputePipeline,
                    handle,
                    Some(device),
                    label.as_deref(),
                );
                Ok(handle)
            }
        };
        self.web.settle(ticket, settled(kind, answer));
    }

    /// An invalid pipeline of `kind` (a handle with nothing behind it) on `device`, as WebGPU
    /// resolves a lost device's async pipeline with.
    fn invalid_pipeline(&mut self, kind: Kind, device: u32, label: Option<&str>) -> u32 {
        let handle = match kind {
            Kind::RenderPipeline => self.pipelines.skip(),
            _ => self.compute_pipelines.skip(),
        };
        self.own(kind, handle, Some(device), label);
        handle
    }
}
