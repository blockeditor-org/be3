use be_sdk_api::ScreenDamage;

use crate::backend::ShownFrame;

pub struct SurfaceFrame {
    pub presents: u64,
    pub damage: Option<Vec<ScreenDamage>>,
}

impl ShownFrame for SurfaceFrame {
    fn presents(&self) -> u64 {
        self.presents
    }

    fn set_damage(&mut self, damage: Option<Vec<ScreenDamage>>) {
        self.damage = damage;
    }
}
