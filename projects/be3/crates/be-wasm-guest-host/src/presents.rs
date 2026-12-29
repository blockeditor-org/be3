use crate::Presented;

/// What a guest presented that does not show yet. A picture shows once who shows it heard of the
/// present, by the frames that came with it: its place may change with it, so no frame shows the
/// one without the other.
pub struct Presents<P> {
    /// Those whose frames are yet to be handed on, the latest of each surface.
    came: Vec<P>,
    /// Those whose frames were (`handed_on`), so too.
    heard: Vec<P>,
}

impl<P> Default for Presents<P> {
    fn default() -> Self {
        Self {
            came: Vec::new(),
            heard: Vec::new(),
        }
    }
}

impl<P: Presented> Presents<P> {
    /// `presented` came with the guest's latest frames.
    pub fn came(&mut self, presented: impl IntoIterator<Item = P>) {
        for presented in presented {
            replace(&mut self.came, presented);
        }
    }

    /// Every frame the guest sent so far was handed on.
    pub fn handed_on(&mut self) {
        for presented in self.came.drain(..) {
            replace(&mut self.heard, presented);
        }
    }

    /// Those whose frames were handed on, which show from now on.
    pub fn take_heard(&mut self) -> Vec<P> {
        std::mem::take(&mut self.heard)
    }

    pub fn holds(&self, surface: u32) -> bool {
        let mut all = self.came.iter().chain(&self.heard);
        all.any(|presented| presented.surface() == surface)
    }

    /// Lets go of what was presented to `surface`.
    pub fn forget(&mut self, surface: u32) {
        for presents in [&mut self.came, &mut self.heard] {
            presents.retain(|presented| presented.surface() != surface);
        }
    }
}

fn replace<P: Presented>(presents: &mut Vec<P>, presented: P) {
    presents.retain(|held| held.surface() != presented.surface());
    presents.push(presented);
}
