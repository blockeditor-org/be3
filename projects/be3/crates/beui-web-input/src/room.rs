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
    /// Whether an on-screen keyboard covers some of the page, of which `width` by `height` shows,
    /// in pixels no zoom counts in, while a keyboard is `wanted`: none is up otherwise. One that
    /// floats over the page covers none of it.
    pub fn covered(&mut self, width: f64, height: f64, wanted: bool) -> bool {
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
        self.covered
    }
}

#[cfg(test)]
mod tests;
