use crate::{AppInput, Input, InputBatch, TimedInput, shell_types::SurfaceEvent};

impl InputBatch {
    pub fn new(screen: crate::ScreenId, every_sample: bool) -> Self {
        Self {
            screen,
            events: Vec::new(),
            every_sample,
            dismissed: Vec::new(),
        }
    }

    pub fn merge(&mut self, incoming: &InputBatch) {
        self.every_sample |= incoming.every_sample;
        for event in &incoming.events {
            self.push(event.clone());
        }
    }

    pub fn push(&mut self, event: impl Into<TimedInput>) {
        be_lib_ui_types::input::enqueue(&mut self.events, event.into(), self.every_sample);
    }
}

impl AppInput {
    /// Adds `incoming` to what waits for the app, merged with the last of it as `AppInput` says.
    pub fn queue(waiting: &mut Vec<Self>, mut incoming: Self) {
        match (waiting.last_mut(), &mut incoming) {
            (Some(Self::Batch(last)), Self::Batch(batch))
                if last.screen == batch.screen && batch.dismissed.is_empty() =>
            {
                last.merge(batch);
            }
            (
                Some(Self::Surface {
                    instance: before,
                    event: SurfaceEvent::Drag(Some(last)),
                }),
                Self::Surface {
                    instance,
                    event: SurfaceEvent::Drag(Some(drag)),
                },
            ) if before == instance && last.view == drag.view && !last.dropped && !drag.dropped => {
                drag.items = drag.items.take().or_else(|| last.items.take());
                std::mem::swap(last, drag);
            }
            _ => waiting.push(incoming),
        }
    }
}

impl be_lib_ui_types::input::Queued for TimedInput {
    fn input(&self) -> Option<&Input> {
        Some(&self.input)
    }

    fn input_mut(&mut self) -> Option<&mut Input> {
        Some(&mut self.input)
    }

    fn joins(&self, later: &Self) -> bool {
        self.over.map(|over| over.screen) == later.over.map(|over| over.screen)
    }
}

#[cfg(test)]
mod tests;
