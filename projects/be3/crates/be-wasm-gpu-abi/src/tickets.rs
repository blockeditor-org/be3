//! The calls wasi:webgpu makes asynchronous, each answering a `Ticket` for what it settles with.
//! `settle` is the only thing that asks the host what settled.

use core::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};

use crate::bindings::be3::gpu::tickets::{self, Answer};
use crate::webgpu::*;

#[derive(Default)]
struct Tickets {
    /// Every ticket a `Ticket` still holds.
    held: HashMap<u32, Slot>,
    /// Those let go of before they settled, which the host has yet to hear of.
    dropped: Vec<u32>,
}

#[derive(Default)]
struct Slot {
    answers: VecDeque<Answer>,
    /// Whether the host settles nothing more on it.
    done: bool,
    waker: Option<Waker>,
}

thread_local! {
    static TICKETS: RefCell<Tickets> = RefCell::new(Tickets::default());
}

/// What a call will settle with: once, except `on_uncaptured_error`'s, which settles with each
/// error and then with None. It is a future of the next, and dropping it is giving up on it.
pub struct Ticket<T> {
    ticket: u32,
    take: fn(Answer) -> T,
}

impl<T> Ticket<T> {
    fn new(ticket: u32, take: fn(Answer) -> T) -> Self {
        TICKETS.with_borrow_mut(|tickets| tickets.held.insert(ticket, Slot::default()));
        Self { ticket, take }
    }

    /// What it settled with, if it has.
    pub fn take(&mut self) -> Option<T> {
        self.slot(|slot| slot.answers.pop_front()).map(self.take)
    }

    fn slot<R>(&self, act: impl FnOnce(&mut Slot) -> R) -> R {
        TICKETS.with_borrow_mut(|tickets| act(tickets.held.entry(self.ticket).or_default()))
    }
}

impl<T> Future for Ticket<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        match self.take() {
            Some(value) => Poll::Ready(value),
            None => {
                self.slot(|slot| slot.waker = Some(context.waker().clone()));
                Poll::Pending
            }
        }
    }
}

impl<T> Drop for Ticket<T> {
    fn drop(&mut self) {
        // Dropped once the tickets are let go of: an answer may hold handles, whose drops call
        // the host.
        let _slot = TICKETS.with_borrow_mut(|tickets| {
            let slot = tickets.held.remove(&self.ticket);
            if slot.as_ref().is_some_and(|slot| !slot.done) {
                tickets.dropped.push(self.ticket);
            }
            slot
        });
    }
}

/// Whether anything is asked of the host that a `settle` could answer.
pub fn waiting() -> bool {
    TICKETS.with_borrow(|tickets| !tickets.held.is_empty() || !tickets.dropped.is_empty())
}

/// Takes what settled since the last call from the host, and wakes whoever waits on it. With
/// `wait`, blocks until something settles, where the host can.
pub fn settle(wait: bool) {
    let dropped = TICKETS.with_borrow_mut(|tickets| std::mem::take(&mut tickets.dropped));
    let settled = tickets::poll(wait, &dropped);
    let mut wakers = Vec::new();
    for tickets::Settled { ticket, answer } in settled {
        let unheld = TICKETS.with_borrow_mut(|tickets| match tickets.held.get_mut(&ticket) {
            Some(slot) => {
                slot.done = !matches!(answer, Answer::Uncaptured(Some(_)));
                slot.answers.push_back(answer);
                wakers.extend(slot.waker.take());
                None
            }
            None => Some(answer),
        });
        drop(unheld);
    }
    for waker in wakers {
        waker.wake();
    }
}

macro_rules! calls {
    ($($name:ident($($argument:ident: $ty:ty),*) -> $result:ty, $answer:pat => $value:expr;)*) => {$(
        pub fn $name($($argument: $ty),*) -> Ticket<$result> {
            Ticket::new(tickets::$name($($argument),*), |answer| match answer {
                $answer => $value,
                _ => unreachable!("the host settled a ticket with another call's answer"),
            })
        }
    )*};
}

calls! {
    request_adapter(this: &Gpu, options: Option<&GpuRequestAdapterOptions>)
        -> Option<GpuAdapter>, Answer::Adapter(adapter) => adapter;
    request_device(this: &GpuAdapter, descriptor: Option<GpuDeviceDescriptor>)
        -> Result<GpuDevice, RequestDeviceError>, Answer::Device(device) => device;
    map_async(this: &GpuBuffer, mode: GpuMapMode, offset: Option<u64>, size: Option<u64>)
        -> Result<(), MapAsyncError>, Answer::Mapped(mapped) => mapped;
    create_compute_pipeline_async(this: &GpuDevice, descriptor: GpuComputePipelineDescriptor<'_>)
        -> Result<GpuComputePipeline, CreatePipelineError>,
        Answer::ComputePipeline(pipeline) => pipeline;
    create_render_pipeline_async(this: &GpuDevice, descriptor: GpuRenderPipelineDescriptor<'_>)
        -> Result<GpuRenderPipeline, CreatePipelineError>,
        Answer::RenderPipeline(pipeline) => pipeline;
    lost(this: &GpuDevice) -> GpuDeviceLostInfo, Answer::Lost(info) => info;
    pop_error_scope(this: &GpuDevice)
        -> Result<Option<GpuError>, PopErrorScopeError>, Answer::Popped(popped) => popped;
    on_uncaptured_error(this: &GpuDevice)
        -> Option<GpuError>, Answer::Uncaptured(error) => error;
    on_submitted_work_done(this: &GpuQueue) -> (), Answer::WorkDone => ();
    get_compilation_info(this: &GpuShaderModule)
        -> GpuCompilationInfo, Answer::CompilationInfo(info) => info;
}
