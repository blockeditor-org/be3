use beui_types::Weight;
use harfrust::ShaperInstance;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider, Tag};

const AXIS: Tag = Tag::new(b"wght");

/// Where on its axes a face is each `Weight`, and whether it has one as heavy.
pub(crate) struct Weights {
    instances: [ShaperInstance; Weight::ALL.len()],
    varies: bool,
    /// The heaviest it has.
    heaviest: f32,
}

impl Weights {
    pub(crate) fn new(font: &FontRef) -> Self {
        let axis = font.axes().get_by_tag(AXIS);
        let instance = |weight: Weight| match axis {
            Some(_) => {
                ShaperInstance::from_variations(font, [("wght", f32::from(weight.number()))])
            }
            None => ShaperInstance::default(),
        };
        let own = || font.os2().map_or(400, |os2| os2.us_weight_class());
        Self {
            instances: Weight::ALL.map(instance),
            varies: axis.is_some(),
            heaviest: axis.map_or_else(|| f32::from(own()), |axis| axis.max_value()),
        }
    }

    pub(crate) fn instance(&self, weight: Weight) -> &ShaperInstance {
        &self.instances[weight as usize]
    }

    /// Whether the face's outlines are thickened for text of `weight`, as it has none so heavy:
    /// for the weights at which a browser does it too.
    pub(crate) fn thickened(&self, weight: Weight) -> bool {
        weight >= Weight::Semibold && self.heaviest < f32::from(Weight::Semibold.number())
    }

    /// The weight that draws as `weight` does, one for all that draw the same.
    pub(crate) fn drawn(&self, weight: Weight) -> Weight {
        match weight {
            weight if self.varies => weight,
            weight if self.thickened(weight) => Weight::Bold,
            _ => Weight::Regular,
        }
    }
}
