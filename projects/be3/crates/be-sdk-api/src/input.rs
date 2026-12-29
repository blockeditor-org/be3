use crate::{AppInput, Input, InputBatch, TimedInput};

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
    /// Adds `incoming` to what waits for the app, merged as `InputBatch` says.
    pub fn queue(waiting: &mut Vec<Self>, incoming: Self) {
        if let (Some(Self::Batch(last)), Self::Batch(batch)) = (waiting.last_mut(), &incoming)
            && last.screen == batch.screen
            && batch.dismissed.is_empty()
        {
            last.merge(batch);
            return;
        }
        waiting.push(incoming);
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
        self.over == later.over
    }
}

#[cfg(test)]
mod tests;
