use be_block_model::{Latest, LatestMap, Map, Model, Series};
use be_wasm_schema::Schema;

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(frozen, grows)]
pub enum Tone {
    #[default]
    #[schema(default)]
    Plain,
    Loud,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(frozen, grows, gains_critical)]
pub struct Voice {
    pub tone: Option<Tone>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)] //~ ERROR Accent.tone holds Tone, which may gain variants
#[schema(frozen, gains_critical)]
pub struct Accent {
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Schema)] //~ ERROR Sound::Spoken holds Vec<Voice>, which may gain variants
#[schema(frozen, closed)]
pub enum Sound {
    Spoken(Vec<Voice>),
}

#[derive(Clone, Debug, Default, PartialEq, Model)]
#[schema(unfrozen)]
pub struct Keeps {
    pub tone: Tone,
    pub voices: Map<u32, Voice>,
}

#[derive(Clone, Debug, Default, PartialEq, Model)] //~ ERROR SeriesDrops.tones drops what it cannot read
#[schema(unfrozen)]
pub struct SeriesDrops {
    pub tones: Series<Tone>,
}

#[derive(Clone, Debug, Default, PartialEq, Model)] //~ ERROR LatestDrops.tone drops what it cannot read
#[schema(unfrozen)]
pub struct LatestDrops {
    pub tone: Latest<Tone>,
}

#[derive(Clone, Debug, Default, PartialEq, Model)] //~ ERROR LatestMapDrops.tones drops what it cannot read
#[schema(unfrozen)]
pub struct LatestMapDrops {
    pub tones: LatestMap<u32, Tone>,
}

#[derive(Clone, Debug, Default, PartialEq, Model)] //~ ERROR KeyDrops.names drops what it cannot read
#[schema(unfrozen)]
pub struct KeyDrops {
    pub names: Map<Tone, u32>,
}
