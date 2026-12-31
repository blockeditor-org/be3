/// How much less of the page a browser's own bars leave as they show.
const BARS: f64 = 100.0;

/// The room a page has while no on-screen keyboard covers some of it: the most ever seen at the
/// width it has. A page turned, or put beside another, starts anew.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    width: f64,
    height: f64,
}

impl Room {
    /// Whether an on-screen keyboard covers some of the page, of which `width` by `height` shows,
    /// in pixels no zoom counts in. One that floats over the page covers none of it.
    pub fn covered(&mut self, width: f64, height: f64) -> bool {
        if (width - self.width).abs() > 1.0 {
            *self = Self { width, height };
        }
        self.height = self.height.max(height);
        height < self.height - BARS
    }
}

#[cfg(test)]
mod tests;
