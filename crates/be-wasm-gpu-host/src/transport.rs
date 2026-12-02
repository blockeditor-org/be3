use std::collections::VecDeque;

use be_wasm_gpu_abi::embed::host::Caller;

#[derive(Default)]
pub struct Transport {
    pub inbox: VecDeque<Vec<u8>>,
    pub outbox: Vec<Vec<u8>>,
}

pub trait Transported: Caller {
    fn transport(&mut self) -> &mut Transport;
}

pub fn host_send(caller: &mut impl Transported, pointer: u32, length: u32) {
    match caller.read(pointer, length) {
        Ok(frame) => caller.transport().outbox.push(frame),
        Err(message) => caller.refuse(format!("host_send: {message}")),
    }
}

pub fn host_receive(caller: &mut impl Transported, pointer: u32, capacity: u32) -> i64 {
    let Some(needed) = caller.transport().inbox.front().map(Vec::len) else {
        return be_wasm_guest_abi::NO_MESSAGE;
    };
    if needed as u32 > capacity {
        return needed as i64;
    }
    let mut frame = caller.transport().inbox.pop_front().unwrap_or_default();
    let written = caller.write(pointer, &frame);
    // Copied into the guest, it lives on only there: it may hold a secret.
    be_wasm_ops::scrub(&mut frame);
    if let Err(message) = written {
        caller.refuse(format!("host_receive: {message}"));
    }
    needed as i64
}
