/// How much larger than drawn the person has their system show text (Android's font size, GNOME's
/// large text, Windows' text size): the text's own size, beside the scale of the display, which
/// makes everything larger.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct TextScale(u32);

const SMALLEST: u32 = 500;
const LARGEST: u32 = 3000;

impl TextScale {
    /// As a system gives it, 1 its usual size; one it cannot mean is the usual size.
    pub fn new(scale: f32) -> Self {
        match scale.is_finite() && scale > 0.0 {
            true => Self(((scale * 1000.0).round() as u32).clamp(SMALLEST, LARGEST)),
            false => Self::default(),
        }
    }

    pub fn get(self) -> f32 {
        self.0.clamp(SMALLEST, LARGEST) as f32 / 1000.0
    }
}

impl Default for TextScale {
    fn default() -> Self {
        Self(1000)
    }
}
