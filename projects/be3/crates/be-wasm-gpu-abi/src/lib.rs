//! A guest's bindings to the gpu its host serves (projects/be3/decisions/be3_gpu_is_wasi_webgpu.md),
//! which wit-bindgen generates from `wit/`: wasi:webgpu as `webgpu`, what be3 adds to it as
//! `host`, and `tickets` over the calls wasi:webgpu makes asynchronous. A host's side of the same
//! WIT (be-wasm-gpu-host) shares the types here that hold no handle.

pub mod tickets;

#[allow(warnings, clippy::all)]
mod bindings {
    // What it leaves out a guest calls through `tickets`.
    be_wasm_canonical_bindgen::guest!(path: "wit", world: "gpu");
}

use std::{cell::RefCell, sync::Arc};

pub use bindings::be3::gpu::host;
pub use bindings::wasi::webgpu::webgpu;

thread_local! {
    static APP_DEVICE: RefCell<Option<Arc<webgpu::GpuDevice>>> = const { RefCell::new(None) };
}

/// The device an app's surfaces are configured with: the one its wgpu backend
/// (be-wasm-gpu-guest) or a root drawing through these bindings itself requested last.
pub fn app_device() -> Option<Arc<webgpu::GpuDevice>> {
    APP_DEVICE.with_borrow(Option::clone)
}

pub fn set_app_device(device: Arc<webgpu::GpuDevice>) {
    APP_DEVICE.with_borrow_mut(|current| *current = Some(device));
}
