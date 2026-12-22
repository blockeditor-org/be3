use beui_core::painter::Shape;
use beui_view::reactive::view;

use super::*;
use crate::cursor::{Cursor, HOTSPOT, Look, SIZE};
use crate::sheet::Sheet;

#[test]
fn the_cursor_draws_its_icon_around_its_hotspot() {
    let window = WindowId::next();
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut cursor = Sheet::new(
        window,
        &context,
        Look::Icon(CursorIcon::Text),
        |look| view! {
            <Cursor look />
        },
    );
    assert!(cursor.draw(Look::Icon(CursorIcon::Text), SIZE, 1.0));
    assert!(!cursor.draw(Look::Icon(CursorIcon::Text), SIZE, 1.0));
    let beam = cursor.output();
    assert_eq!((beam.id, beam.size), (window, SIZE));
    let upright = beam.shapes().iter().any(|shape| {
        matches!(shape, Shape::Line { from, to, .. }
            if from.x == HOTSPOT.x && to.x == HOTSPOT.x && from.y < HOTSPOT.y && to.y > HOTSPOT.y)
    });
    assert!(upright, "the text beam stands on the hotspot");

    assert!(cursor.draw(Look::Icon(CursorIcon::Default), SIZE, 2.0));
    let glyphs: Vec<Pos2> = cursor
        .output()
        .shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text { origin, .. } => Some(*origin),
            _ => None,
        })
        .collect();
    assert!(!glyphs.is_empty(), "the arrow is the icon font's pointer");
    assert!(
        glyphs
            .iter()
            .all(|origin| origin.x < HOTSPOT.x && origin.y < HOTSPOT.y),
        "the arrow's tip, not its corner, is on the hotspot"
    );

    cursor.draw(Look::Icon(CursorIcon::None), SIZE, 1.0);
    assert!(
        cursor.output().shapes().is_empty(),
        "a hidden cursor draws nothing"
    );
}
