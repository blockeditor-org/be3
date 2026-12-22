//! What an app's editor drags out of itself, drawn by its label beside the pointer that carries
//! it, over everything the root shows but that editor, until it glides to where it was put, or back where it
//! came from (`Embedding::carried`, `Embedding::take_landed`).

use super::*;
use beui::tween;

/// How long the glide to where it lands takes.
const GLIDE: Duration = Duration::from_millis(160);
/// Where the item's corner is from the pointer, clear of the cursor.
const BESIDE: beui::Vec2 = vec2(12.0, 12.0);
/// The most of its label it shows, in points.
const SIZE: beui::Vec2 = vec2(240.0, 40.0);

/// The item while it is shown, on a surface its layer moves.
pub(super) struct Item {
    surface: BeuiSurface,
    at: Pos2,
    lands: Option<Glide>,
}

/// Where the item goes once it landed, and when it set off from where it was let go.
struct Glide {
    to: Pos2,
    started: Duration,
}

impl Item {
    /// Where its corner is at `time`.
    fn corner(&self, time: Duration) -> Pos2 {
        match &self.lands {
            Some(glide) => self.at + (glide.to - self.at) * glide.along(time),
            None => self.at,
        }
    }
}

impl Glide {
    fn along(&self, time: Duration) -> f32 {
        tween(
            time.saturating_sub(self.started).as_secs_f32(),
            GLIDE.as_secs_f32(),
            Movement::Settle.easing(),
        )
    }
}

impl Root {
    /// Shows the item where its pointer is now, or sends it to where it landed, and lets go of
    /// it once it is there; and draws it.
    pub(super) fn settle_carried(&self) {
        let Some(beui) = self.beui.borrow().clone() else {
            return;
        };
        let time = beui.time();
        let mut embedding = self.embedding.borrow_mut();
        let mut shown = self.carried.borrow_mut();
        // It landed before another was lifted.
        if let Some(landed) = embedding.take_landed() {
            let glides = beui.preferences().motion != be_lib_ui_types::Motion::Instant;
            *shown = shown.take().filter(|_| glides).map(|item| Item {
                at: landed.from + BESIDE,
                lands: Some(Glide {
                    to: landed.to.min,
                    started: time,
                }),
                ..item
            });
        }
        match (embedding.carried(), &mut *shown) {
            (Some((_, at)), Some(item)) if item.lands.is_none() => item.at = at + BESIDE,
            (Some((label, at)), _) => {
                *shown = self.lift_item(&beui, label.to_owned(), at + BESIDE);
            }
            // Back over the editor it came from, which draws it.
            (None, _) => *shown = shown.take().filter(|item| item.lands.is_some()),
        }
        shown.take_if(|item| {
            item.lands
                .as_ref()
                .is_some_and(|glide| glide.along(time) >= 1.0)
        });
        if let Some(item) = &mut *shown {
            let _ = item.surface.frame();
        }
    }

    /// The item labelled `label` at `at`. Drawn without it, a drag still goes where it is let go.
    fn lift_item(&self, beui: &BeuiRoot, label: String, at: Pos2) -> Option<Item> {
        let raster = self.window.get().pixels_per_point;
        let pixels = SIZE * raster;
        let waker = self.waker.clone();
        let surface = BeuiSurface::new(
            beui,
            OwnSurface::new(CARRIED_SURFACE, (pixels.x as u32, pixels.y as u32)),
            raster,
            move || waker.wake(),
            move || {
                view! {
                    <Root clear_color=ColorRole::None>
                        <List spacing=Space::None align=Align::Start>
                            <Chip label={label.clone()} @test_id={"root.carried"} />
                        </List>
                    </Root>
                }
            },
        )
        .ok()?;
        Some(Item {
            surface,
            at,
            lands: None,
        })
    }

    /// The layer showing the item, which takes no input.
    pub(super) fn carried_layer(&self) -> Option<be_lib_layers::Layer> {
        let time = self.beui.borrow().as_ref()?.time();
        let shown = self.carried.borrow();
        let item = shown.as_ref()?;
        let mut layer = item.surface.layer(CARRIED_LAYER, item.corner(time));
        layer.input = LayerInput {
            hit: Area::Nowhere,
            focuses: false,
            ..LayerInput::default()
        };
        Some(layer)
    }

    /// When the item wants its next frame: at once while it glides, or once `embedding` lifted
    /// one or let go of it since it was last settled.
    pub(super) fn carried_next(&self, embedding: &Embedding) -> Option<Duration> {
        let shown = self.carried.borrow();
        let held = shown.as_ref().is_some_and(|item| item.lands.is_none());
        let gliding = shown.is_some() && !held;
        match gliding || held != embedding.carried().is_some() {
            true => Some(Duration::ZERO),
            false => shown.as_ref()?.surface.next(),
        }
    }

    /// What the item painted last, while it is shown.
    pub(super) fn carried_painted(&self) -> Option<(u64, Painting)> {
        let shown = self.carried.borrow();
        let surface = &shown.as_ref()?.surface;
        Some((u64::from(surface.id()), surface.painting()?))
    }

    /// Runs `each` on the item's surface, while it is shown.
    pub(super) fn carried_surface(&self, each: &mut dyn FnMut(&mut BeuiSurface)) {
        if let Some(item) = &mut *self.carried.borrow_mut() {
            each(&mut item.surface);
        }
    }
}
