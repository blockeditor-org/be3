use super::*;

mod a_freed_handle_is_the_next_given;
mod a_handle_is_of_one_type_and_gone_once_taken;
mod a_pointer_misaligned_or_past_the_memory_traps;
mod a_result_with_lists_asks_for_the_outer_before_the_inner;
mod a_result_without_lists_is_written_at_once;
mod lists_that_add_up_past_a_calls_budget_trap;
mod only_text_is_lifted_as_a_string_or_a_character;
mod room_the_guest_misplaces_traps;

/// A guest that is only its memory, whose `cabi_realloc` gives out what comes after its first
/// 32 bytes, or `places` when it has one.
struct Fake {
    memory: Vec<u8>,
    handles: Handles,
    budget: Budget,
    owed: Option<Owed>,
    room: u32,
    places: Option<u32>,
    /// The alignment and size of each room asked for.
    asked: Vec<(u32, u32)>,
}

impl Fake {
    fn new(size: usize) -> Self {
        Self {
            memory: vec![0; size],
            handles: Handles::default(),
            budget: Budget::default(),
            owed: None,
            room: 32,
            places: None,
            asked: Vec::new(),
        }
    }
}

impl Memory for Fake {
    fn size(&mut self) -> u64 {
        self.memory.len() as u64
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        into.copy_from_slice(&self.memory[at as usize..at as usize + into.len()]);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        self.memory[at as usize..at as usize + bytes.len()].copy_from_slice(bytes);
    }
}

impl Realloc for Fake {
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String> {
        self.asked.push((align, size));
        let at = self.places.unwrap_or(self.room.next_multiple_of(align));
        self.room = at + size;
        Ok(at)
    }
}

impl Guest for Fake {
    type Host = ();

    fn handles(&mut self) -> &mut Handles {
        &mut self.handles
    }

    fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }

    fn host<R>(
        &mut self,
        _function: &'static str,
        call: impl FnOnce(&mut ()) -> R,
    ) -> Result<R, String> {
        Ok(call(&mut ()))
    }

    fn owe(&mut self, owed: Owed) {
        self.owed = Some(owed);
    }
}
