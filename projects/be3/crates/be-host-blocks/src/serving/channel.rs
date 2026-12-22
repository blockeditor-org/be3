//! What a Join member's editor has yet to hear of its block's host channel
//! (projects/be3/guides/blocks/hosted.md, "Hosting"). Each editor has its own, so one that takes
//! nothing holds back no other.

use be_host_stack::EVENTS_KEPT;
use be_sdk_api::blocks::ChannelEvent;
use uuid::Uuid;

#[derive(Default)]
pub struct ChannelNews {
    waiting: Vec<ChannelEvent>,
    /// It heard the channel open and everything since. One just opened has not, nor has one that
    /// fell `EVENTS_KEPT` behind: what is said on the channel passes it by until it opens for it.
    following: bool,
}

impl ChannelNews {
    pub fn hear(&mut self, event: ChannelEvent) {
        if !self.following {
            if !self.waiting.is_empty() || !matches!(event, ChannelEvent::Open(_)) {
                return;
            }
            self.following = true;
        }
        self.following = self.waiting.len() < EVENTS_KEPT;
        self.waiting.push(match self.following {
            true => event,
            false => ChannelEvent::Closed,
        });
    }

    pub fn take(&mut self) -> Vec<ChannelEvent> {
        std::mem::take(&mut self.waiting)
    }

    /// Opens the channel, already open to `host`, for an editor that does not follow it and took
    /// all it heard before: whether it did, so the host is to be asked for the block's state.
    pub fn follow(&mut self, host: Uuid) -> bool {
        let opens = !self.following && self.waiting.is_empty();
        if opens {
            self.hear(ChannelEvent::Open(host.into_bytes()));
        }
        opens
    }
}

#[cfg(test)]
mod tests;
