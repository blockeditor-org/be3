//! Whether the host draws the command palette (`open-block.host-palette`).

use std::cell::Cell;


thread_local! {
    /// Whether the host whose runtime runs on this thread draws the palette, as its runtime's
    /// state is the thread's.
    static DRAWS_PALETTE: Cell<bool> = const { Cell::new(false) };
}

/// Whether the host draws the command palette, which every editor opened from now on hears.
pub fn draw_palette(draws: bool) {
    DRAWS_PALETTE.with(|palette| palette.set(draws));
}

pub(crate) fn host_draws_palette() -> bool {
    DRAWS_PALETTE.with(Cell::get)
}

