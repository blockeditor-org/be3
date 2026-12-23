use beui::Input;

use super::*;

mod a_cancelled_laser_lets_go_of_what_it_pressed;
mod only_a_click_on_the_content_focuses_its_window;

/// What `inputs` do on `content`, lasers taken everywhere.
fn heard(content: &mut Content, inputs: Vec<Input>) -> Vec<Act> {
    let now = Instant::now();
    content.heard(inputs.into_iter().map(|input| (input, now)), |_| true)
}

fn button(pos: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    }
}
