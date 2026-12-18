use super::*;

/// Machado, Oliveira & Fernandes (2009) colour-vision-deficiency transforms at severity 1.0,
/// on linear RGB: what the chart palette is checked against (projects/be3/guides/beui/components.md).
const PROTAN: [[f64; 3]; 3] = [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
];
const DEUTAN: [[f64; 3]; 3] = [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.011820, 0.042940, 0.968881],
];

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

fn simulated(color: Color32, deficiency: &[[f64; 3]; 3]) -> [f64; 3] {
    let [r, g, b] = linear(color);
    deficiency.map(|row| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0))
}

fn oklab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// Distance in OKLab, ×100.
fn delta_e(one: [f64; 3], other: [f64; 3]) -> f64 {
    let (one, other) = (oklab(one), oklab(other));
    100.0
        * ((one[0] - other[0]).powi(2) + (one[1] - other[1]).powi(2) + (one[2] - other[2]).powi(2))
            .sqrt()
}

fn contrast(one: Color32, other: Color32) -> f64 {
    let luminance = |color| {
        let [r, g, b] = linear(color);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn chart(theme: &Theme) -> [Color32; 6] {
    [
        theme.chart_1,
        theme.chart_2,
        theme.chart_3,
        theme.chart_4,
        theme.chart_5,
        theme.chart_6,
    ]
}

/// Every pair of a coloured theme's six chart colours stays apart for a reader with protanopia
/// or deuteranopia (ΔE 8, the target) and for everyone else (ΔE 15), and each stands out from
/// the chart's fill and the surface around it (3:1); e-paper's greys, which have no hue to tell
/// apart, stay apart in lightness from each other and from muted text.
#[test]
fn every_themes_chart_colours_stay_apart_for_every_eye_and_on_their_fill() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT] {
        let colors = chart(&theme);
        for (at, one) in colors.iter().enumerate() {
            for other in &colors[at + 1..] {
                for (eye, deficiency) in [("protan", &PROTAN), ("deutan", &DEUTAN)] {
                    let apart = delta_e(simulated(*one, deficiency), simulated(*other, deficiency));
                    assert!(
                        apart >= 8.0,
                        "{:?} {eye}: {one:?} and {other:?} are ΔE {apart:.1}",
                        theme.kind
                    );
                }
                let apart = delta_e(linear(*one), linear(*other));
                assert!(
                    apart >= 15.0,
                    "{:?}: {one:?} and {other:?} are ΔE {apart:.1}",
                    theme.kind
                );
            }
            for (name, fill) in [("shade", theme.shade), ("surface", theme.surface)] {
                let ratio = contrast(*one, fill);
                assert!(
                    ratio >= 3.0,
                    "{:?}: {one:?} on the {name} is {ratio:.2}:1",
                    theme.kind
                );
            }
        }
    }
    let theme = Theme::EPAPER;
    let greys = chart(&theme);
    for (at, one) in greys.iter().enumerate() {
        for other in &greys[at + 1..] {
            let apart = delta_e(linear(*one), linear(*other));
            assert!(
                apart >= 9.5,
                "e-paper: {one:?} and {other:?} are ΔE {apart:.1}"
            );
        }
        let apart = delta_e(linear(*one), linear(theme.text_muted));
        assert!(
            apart >= 9.5,
            "e-paper: {one:?} is ΔE {apart:.1} from muted text"
        );
    }
}
