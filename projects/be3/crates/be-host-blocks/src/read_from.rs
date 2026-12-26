//! What something was last read from, by identity: the stack's instance reads the catalog of
//! the apps staged again only once they are others (`StackEditors::changed_block_types`).

use std::sync::Arc;

/// The source a read was last made from.
pub struct ReadFrom<T>(Option<Arc<T>>);

impl<T> Default for ReadFrom<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> ReadFrom<T> {
    /// Whether `now` is another source than the last read was made from (the same `Arc` is
    /// not), which it then holds as read from.
    pub fn changed(&mut self, now: &Arc<T>) -> bool {
        if self.0.as_ref().is_some_and(|read| Arc::ptr_eq(read, now)) {
            return false;
        }
        self.0 = Some(Arc::clone(now));
        true
    }
}

#[cfg(test)]
mod tests;
