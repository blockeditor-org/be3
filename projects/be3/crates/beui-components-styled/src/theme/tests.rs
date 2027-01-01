use super::*;

mod every_themes_chart_colours_stay_apart_for_every_eye_and_on_their_fill;
mod every_themes_fill_behind_text_lets_it_be_read;
mod every_themes_icon_of_a_kind_stands_out;
mod every_themes_muted_text_can_be_read_wherever_it_lies;
mod every_themes_warning_can_be_read;

fn linear(color: Color32) -> [f64; 3] {
    let [r, g, b, _] = color.to_array();
    [r, g, b].map(|channel| {
        let channel = f64::from(channel) / 255.0;
        match channel <= 0.04045 {
            true => channel / 12.92,
            false => ((channel + 0.055) / 1.055).powf(2.4),
        }
    })
}

fn contrast(one: Color32, other: Color32) -> f64 {
    let luminance = |color| {
        let [r, g, b] = linear(color);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// What `ink` may lie on that is written on a page, in a row or on a control.
fn grounds(theme: &Theme) -> [(&'static str, Color32); 8] {
    [
        ("background", theme.background),
        ("surface", theme.surface),
        ("control", theme.control),
        ("shade", theme.shade),
        ("hover", theme.hover),
        ("pressed", theme.pressed),
        ("picked", theme.picked),
        ("picked and hovered", theme.picked_hover),
    ]
}
