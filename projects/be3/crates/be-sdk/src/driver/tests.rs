use be_lib_geometry::{Pos2, Rect, Region, vec2};

use super::*;
use crate::{EditorInstanceId, FrameSpec, View};

mod a_framework_that_stops_stops_every_shown_region;
mod a_move_meeting_other_damage_is_painted_where_it_landed;
mod a_region_laid_out_no_longer_lets_its_surface_go_without_a_frame;
mod a_region_with_damage_has_changed_and_keeps_its_surface_while_shown;
mod a_view_under_a_resting_pointer_is_not_the_one_last_used;
mod a_window_ask_goes_to_the_region_of_the_instance_that_made_it;

#[derive(Default)]
struct Plain {
    stopped: Option<Option<Stopped>>,
    asks: Vec<(ViewRef, WindowRequest)>,
    damage: Option<Damage>,
    active: Option<ViewRef>,
}

impl Regions for Plain {
    type Painter = ();

    fn input(&mut self, _region: &ShownView, _event: &TimedInput, _over: Option<(ViewRef, Pos2)>) {}

    fn frame(
        &mut self,
        _used: Option<Editor>,
        active: Option<ViewRef>,
        _regions: &[ShownView],
    ) -> Result<Ran, Option<Stopped>> {
        self.active = active;
        if let Some(stopped) = self.stopped.clone() {
            return Err(stopped);
        }
        Ok(Ran {
            asks: std::mem::take(&mut self.asks),
            ..Ran::default()
        })
    }

    fn framed(
        &mut self,
        surfaces: &mut Surfaces<()>,
        region: &ShownView,
        _keyboard: Option<ViewRef>,
    ) -> Frame {
        if let Some(damage) = self.damage.take() {
            surfaces.of(region.id()).damage(damage);
        }
        Frame {
            painted: vec![region.rect],
            ..Frame::default()
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn paint(
        _painter: &mut (),
        _gpu: &SurfaceGpu,
        target: &PaintTarget<'_>,
        _size: (u32, u32),
        _repaint: Damage,
    ) -> Option<Vec<SurfaceRect>> {
        Some(target.whole())
    }
}

fn shown(instance: u64) -> ShownView {
    let host = crate::host::Host::default();
    host.set_instance(EditorInstanceId(instance));
    // The view names it for as long as the test runs.
    let editor = **Box::leak(Box::new(crate::testing::open(&host, uuid::Uuid::nil())));
    ShownView {
        editor,
        view: View::MAIN,
        block: None,
        rect: Rect::from_min_size(Pos2::ZERO, vec2(40.0, 30.0)),
        visible: vec2(0.0, 0.0),
        scale_factor: 1.0,
        raster: 1.0,
        pixels: [40, 30],
        spec: FrameSpec::default(),
        describe: None,
        hidden: false,
        windows: true,
        fit: false,
        docked: false,
        covered: false,
        host_place: None,
        anchor_space: None,
        origin: None,
        insets: Default::default(),
        effects: Default::default(),
    }
}

fn driven(plain: Plain) -> Driver<Plain> {
    Driver::new(plain)
}

fn damaged() -> Damage {
    Damage::Region(Region::from(Rect::from_min_size(
        Pos2::ZERO,
        vec2(4.0, 4.0),
    )))
}
