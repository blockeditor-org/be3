use crate::MainPointer;

/// How many times as large as drawn text is shown: the text's own size, beside the scale of the
/// display, which makes everything larger.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct TextScale(u32);

const SMALLEST: u32 = 500;
const LARGEST: u32 = 3000;

impl TextScale {
    /// How large body text is drawn, in points, which every size of the code is given beside.
    pub const BODY: f32 = 14.0;

    /// What a device pointed at with `pointer` shows body text at, where nobody chose a size: a
    /// phone is read at the size its own apps have.
    pub fn usual(pointer: MainPointer) -> Self {
        Self::of_body(match pointer {
            MainPointer::Fine => Self::BODY,
            MainPointer::Coarse => 16.0,
        })
    }

    /// The one body text is shown `points` large at.
    pub fn of_body(points: f32) -> Self {
        Self::new(points / Self::BODY)
    }

    /// How large body text is shown, in whole points.
    pub fn body(self) -> u32 {
        (self.get() * Self::BODY).round() as u32
    }

    /// This one of another, as a system's own of what a device usually shows.
    fn of(self, usual: Self) -> Self {
        Self::new(self.get() * usual.get())
    }

    /// What text is shown at: the size `chosen` for it, or what the system says of the size its
    /// `pointer` has it.
    pub(crate) fn resolve(chosen: Option<Self>, system: Option<Self>, pointer: MainPointer) -> Self {
        chosen.unwrap_or_else(|| system.unwrap_or_default().of(Self::usual(pointer)))
    }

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
