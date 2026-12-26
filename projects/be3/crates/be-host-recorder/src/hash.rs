use be_wasm_host::tape::Called;
use xxhash_rust::xxh3::xxh3_64;

/// What a guest did in a step so far: the imports it called, with the arguments that are no
/// pointers, and the frames it sent, in order. Both sides of a replay keep it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Hash(u64);

impl Hash {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    pub(crate) fn called(&mut self, called: &Called<'_>) {
        self.add(called.import.into());
        for (index, argument) in called.arguments.iter().enumerate() {
            if called.pointers >> index & 1 == 0 {
                self.add(*argument);
            }
        }
    }

    pub(crate) fn sent(&mut self, frame: &[u8]) {
        self.add(xxh3_64(frame));
    }

    pub(crate) fn whole(self) -> u64 {
        self.0
    }

    /// Its better-mixed bits, kept with each answer, so a replay stops at the call that differs
    /// rather than at the end of its step.
    pub(crate) fn tag(self) -> u16 {
        (self.0 >> 48) as u16
    }
}
