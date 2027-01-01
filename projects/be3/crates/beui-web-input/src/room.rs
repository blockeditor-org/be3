/// How much less of the page a browser's own bars leave as they show.
const BARS: f64 = 100.0;

/// The room a page has while no on-screen keyboard covers some of it: what it had as none was
/// wanted, or the most seen since at the width it has.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    width: f64,
    height: f64,
    covered: bool,
}

impl Room {
    /// How much of the page an on-screen keyboard covers, of which `width` by `height` shows, in
    /// pixels no zoom counts in, while a keyboard is `wanted`: none is up otherwise, which is 0. One
    /// that floats over the page covers none of it.
    pub fn covered(&mut self, width: f64, height: f64, wanted: bool) -> f64 {
        if !wanted || (width - self.width).abs() > 1.0 {
            self.width = width;
            // A page turned under a keyboard keeps it: its room there is not known until it goes.
            self.height = match wanted && self.covered {
                true => height + 2.0 * BARS,
                false => height,
            };
        }
        self.height = self.height.max(height);
        self.covered = height < self.height - BARS;
        match self.covered {
            true => self.height - height,
            false => 0.0,
        }
    }
}

#[cfg(test)]
mod tests;
