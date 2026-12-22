//! What a Join member's editor has yet to hear of its block's host channel
//! (projects/be3/guides/blocks/hosted.md, "Hosting"). Each editor has its own, so one that takes
//! nothing holds back no other.

use be_host_stack::EVENTS_KEPT;
use be_sdk_api::blocks::ChannelEvent;

#[derive(Default)]
pub struct ChannelNews {
    waiting: Vec<ChannelEvent>,
    /// It fell `EVENTS_KEPT` behind and lost the channel: what is said on it passes it by until
    /// it opens again.
    lost: bool,
}

impl ChannelNews {
    pub fn hear(&mut self, event: ChannelEvent) {
        if self.lost {
            if !self.waiting.is_empty() || !matches!(event, ChannelEvent::Open(_)) {
                return;
            }
            self.lost = false;
        }
        self.lost = self.waiting.len() >= EVENTS_KEPT;
        self.waiting.push(match self.lost {
            true => ChannelEvent::Closed,
            false => event,
        });
    }

    /// Takes what waits, and whether it ends with the editor losing the channel, which is then to
    /// be opened again for it.
    pub fn take(&mut self) -> (Vec<ChannelEvent>, bool) {
        let taken = std::mem::take(&mut self.waiting);
        let lost = self.lost && !taken.is_empty();
        (taken, lost)
    }
}

#[cfg(test)]
mod tests;
