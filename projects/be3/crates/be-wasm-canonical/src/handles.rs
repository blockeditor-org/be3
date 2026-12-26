/// A guest's table of the handles it owns, each of one resource type (the number the generator
/// gave it) and standing for one of the host's objects. A handle the guest does not have, or has
/// of another type, traps. The host never lends a guest a handle, so every one here is owned.
pub struct Handles {
    slots: Vec<Option<Slot>>,
    free: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Slot {
    kind: u32,
    object: u32,
}

/// The most handles a guest holds at once.
const MOST: usize = (1 << 28) - 1;

impl Default for Handles {
    /// No handle is 0.
    fn default() -> Self {
        Self {
            slots: vec![None],
            free: Vec::new(),
        }
    }
}

impl Handles {
    /// Gives the guest a handle of its own to `object`.
    pub fn add(&mut self, kind: u32, object: u32) -> Result<u32, String> {
        let slot = Some(Slot { kind, object });
        if let Some(handle) = self.free.pop() {
            self.slots[handle as usize] = slot;
            return Ok(handle);
        }
        if self.slots.len() > MOST {
            return Err("the guest holds too many handles".to_owned());
        }
        self.slots.push(slot);
        Ok(self.slots.len() as u32 - 1)
    }

    /// The object a handle the guest lends stands for.
    #[inline]
    pub fn object(&self, kind: u32, handle: u32) -> Result<u32, String> {
        match self.slots.get(handle as usize) {
            Some(Some(slot)) if slot.kind == kind => Ok(slot.object),
            Some(Some(_)) => Err(format!("handle {handle} is of another resource type")),
            _ => Err(format!("the guest has no handle {handle}")),
        }
    }

    /// Takes a handle from the guest, which gave it up or dropped it.
    pub fn take(&mut self, kind: u32, handle: u32) -> Result<u32, String> {
        let object = self.object(kind, handle)?;
        self.slots[handle as usize] = None;
        self.free.push(handle);
        Ok(object)
    }
}
