use std::collections::VecDeque;

use be_wasm_canonical::Memory;

#[derive(Default)]
pub struct Transport {
    pub inbox: VecDeque<Vec<u8>>,
    pub outbox: Vec<Vec<u8>>,
}

pub trait Transported: Memory {
    fn transport(&mut self) -> &mut Transport;
}

pub fn host_send(
    guest: &mut impl Transported,
    pointer: u32,
    length: u32,
) -> Result<(), String> {
    let frame = be_wasm_canonical::list(guest, pointer, length, 1, 1)?;
    guest.transport().outbox.push(frame);
    Ok(())
}

pub fn host_receive(
    guest: &mut impl Transported,
    pointer: u32,
    capacity: u32,
) -> Result<i64, String> {
    let Some(needed) = guest.transport().inbox.front().map(Vec::len) else {
        return Ok(be_wasm_guest_abi::NO_MESSAGE);
    };
    if needed as u32 > capacity {
        return Ok(needed as i64);
    }
    be_wasm_canonical::check(guest, pointer, needed as u64, 1)?;
    let mut frame = guest.transport().inbox.pop_front().unwrap_or_default();
    guest.write(pointer, &frame);
    // Copied into the guest, it lives on only there: it may hold a secret.
    be_wasm_ops::scrub(&mut frame);
    Ok(needed as i64)
}
