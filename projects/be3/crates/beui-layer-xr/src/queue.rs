//! The one lock on the Vulkan queue, which wgpu and the OpenXR runtime both use and Vulkan lets
//! one thread use at a time. wgpu has a lock of its own and offers no way to hold it, so the
//! device is made with functions that take this one (`device_proc_addr`): whatever submits,
//! presents or waits for the queue through wgpu, anywhere in the program, takes it with no code
//! of its own. The OpenXR calls that may use the queue are made `alone`.
//!
//! It is held for one call at a time and never across a wait for a frame or an image
//! (`xrWaitFrame`, `xrWaitSwapchainImage`). `xrBeginFrame` and `xrEndFrame` hold it for as long
//! as the runtime takes over them, and `vkQueueWaitIdle` and `vkDeviceWaitIdle` as they wait, as
//! Vulkan asks of them: wgpu calls those as a window's swapchain or a queue goes, not in a frame.

use std::{
    collections::BTreeMap,
    ffi::{CStr, c_char, c_void},
    mem::transmute,
    ptr::null_mut,
    sync::{
        Mutex, PoisonError, RwLock,
        atomic::{AtomicPtr, Ordering},
    },
};

use ash::vk;

static QUEUE: Mutex<()> = Mutex::new(());

/// Runs `call`, one of OpenXR's which may use the queue, while no other thread uses it. It calls
/// nothing of wgpu's, which waits for the queue holding locks of its own.
pub(crate) fn alone<R>(call: impl FnOnce() -> R) -> R {
    let _held = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    call()
}

/// The instance's own `vkGetDeviceProcAddr`.
static DEVICE_PROC_ADDR: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// One of the functions that use the queue as each device has it, by its `dispatch`.
type Real = RwLock<BTreeMap<usize, usize>>;

/// What tells a device from another by any handle of its own: the first word of each points at
/// the device's functions, which the Vulkan loader puts there for its layers to go by.
fn dispatch(handle: impl vk::Handle) -> usize {
    // unsafe(ffi)
    unsafe { *(handle.as_raw() as *const usize) }
}

/// `function` as the device `handle` is of has it.
fn real(function: &Real, handle: impl vk::Handle) -> usize {
    let real = function.read().unwrap_or_else(PoisonError::into_inner);
    real[&dispatch(handle)]
}

/// Declares the functions that use the queue, each calling the device's own `alone`, and
/// `locked`, which finds one by its name.
macro_rules! locked {
    ($($function:ident $real:ident $names:pat, $type:ty,
        ($handle:ident: $kind:ty $(, $argument:ident: $of:ty)*);)*) => {
        $(
            /// Each device's own.
            static $real: Real = RwLock::new(BTreeMap::new());

            // unsafe(ffi)
            unsafe extern "system" fn $function($handle: $kind $(, $argument: $of)*) -> vk::Result {
                let real: $type = unsafe { transmute(real(&$real, $handle)) };
                alone(|| unsafe { real($handle $(, $argument)*) })
            }
        )*

        fn locked(device: usize, name: &[u8], found: *const c_void) -> Option<*const c_void> {
            match name {
                $($names => {
                    let mut real = $real.write().unwrap_or_else(PoisonError::into_inner);
                    real.insert(device, found as usize);
                    Some($function as $type as *const c_void)
                })*
                _ => None,
            }
        }
    };
}

locked! {
    submit SUBMIT b"vkQueueSubmit", vk::PFN_vkQueueSubmit,
        (queue: vk::Queue, count: u32, submits: *const vk::SubmitInfo<'_>, fence: vk::Fence);
    submit2 SUBMIT2 b"vkQueueSubmit2" | b"vkQueueSubmit2KHR", vk::PFN_vkQueueSubmit2,
        (queue: vk::Queue, count: u32, submits: *const vk::SubmitInfo2<'_>, fence: vk::Fence);
    bind_sparse BIND_SPARSE b"vkQueueBindSparse", vk::PFN_vkQueueBindSparse,
        (queue: vk::Queue, count: u32, binds: *const vk::BindSparseInfo<'_>, fence: vk::Fence);
    present PRESENT b"vkQueuePresentKHR", vk::PFN_vkQueuePresentKHR,
        (queue: vk::Queue, presented: *const vk::PresentInfoKHR<'_>);
    queue_idle QUEUE_IDLE b"vkQueueWaitIdle", vk::PFN_vkQueueWaitIdle, (queue: vk::Queue);
    device_idle DEVICE_IDLE b"vkDeviceWaitIdle", vk::PFN_vkDeviceWaitIdle, (device: vk::Device);
}

// unsafe(ffi)
pub(crate) unsafe extern "system" fn device_proc_addr(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let real: vk::PFN_vkGetDeviceProcAddr =
        unsafe { transmute(DEVICE_PROC_ADDR.load(Ordering::Acquire)) };
    let found = unsafe { real(device, name) }?;
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    match locked(dispatch(device), name, found as *const c_void) {
        Some(locked) => unsafe { transmute::<*const c_void, vk::PFN_vkVoidFunction>(locked) },
        None => Some(found),
    }
}

/// The functions of `instance`, whose devices use their queues through the lock.
// unsafe(ffi)
pub(crate) fn instance(entry: &ash::Entry, instance: vk::Instance) -> ash::Instance {
    let find = |name: &CStr| -> *const c_void {
        unsafe {
            transmute::<vk::PFN_vkVoidFunction, _>(
                entry.get_instance_proc_addr(instance, name.as_ptr()),
            )
        }
    };
    let load = |name: &CStr| match name == c"vkGetDeviceProcAddr" {
        true => {
            DEVICE_PROC_ADDR.store(find(name).cast_mut(), Ordering::Release);
            device_proc_addr as vk::PFN_vkGetDeviceProcAddr as *const c_void
        }
        false => find(name),
    };
    unsafe { ash::Instance::load_with(load, instance) }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
