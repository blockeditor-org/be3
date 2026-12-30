use crate::components::interactive::InteractiveProps;
use crate::reactive::Get;
use crate::reactive::NodeId;
use crate::reactive::create_binding;

use crate::types::region::Area;
use crate::types::{FingerClaim, FingerMoves};
use beui_core_html::document::{create, set_style, wrap};
use beui_core_html::interactive::{Handlers, Switches, TabStop};
use std::rc::Rc;

use super::bind;

pub(crate) fn interactive(props: InteractiveProps) -> NodeId {
    let InteractiveProps {
        focusable,
        tab_stop,
        yields_tab_stop,
        press_focus,
        focused,
        ime,
        caret,
        masked,
        keyboard,
        ime_cursor,
        ime_text,
        on_focus_change,
        on_activate_change,
        on_activate,
        on_step,
        on_text,
        on_ime,
        on_key,
        on_motion,
        cursor,
        cursor_image,
        pointer_locked,
        capture_presses,
        leaves_controls,
        presses,
        takes,
        touch_target,
        every_sample,
        grabs_pointer,
        takes_wheel,
        on_hover_change,
        on_hover_move,
        on_pointed_change,
        on_pointer,
        on_wheel,
        hit_area,
        on_forward,
        inhibits_shortcuts,
        clipboard_keys,
        forwards_wheel,
        claims,
        on_press_outside,
        children,
    } = props;
    // What the HTML core does not do yet (projects/be3/plans/deferred/html_core.md).
    let _ = (
        touch_target,
        inhibits_shortcuts,
        clipboard_keys,
        forwards_wheel,
        cursor_image,
    );
    // The browser sees to a password's keyboard: it is an `<input>` of its own
    // (`unstyled::TextInput`).
    let _ = masked;
    let node = match children {
        Some(child) => wrap("Interactive", child),
        None => create("Interactive", "div"),
    };
    set_style(node, "pointer-events", Some("auto".to_owned()));
    if focusable {
        let stop = TabStop::new(node, yields_tab_stop);
        bind(tab_stop, move |tab_stop| stop.set(tab_stop));
        // As natively: true takes the focus each time it is read, but leaves what was built
        // within this with the focus that, and a change to false gives it up if this holds it.
        let asked = std::cell::Cell::new(None);
        bind(focused, move |focused| {
            match (focused, asked.replace(Some(focused))) {
                (true, None) if beui_core_html::focus::wanted_within(node) => {}
                (true, _) => beui_core_html::focus::set_focus(Some(node)),
                (false, Some(true)) => beui_core_html::focus::release_focus(node),
                (false, _) => {}
            }
        });
    }
    bind(cursor, move |cursor| {
        set_style(node, "cursor", cursor.map(|cursor| cursor.css().to_owned()));
    });
    let switches = Rc::new(Switches::default());
    switches.leaves_controls.set(leaves_controls);
    switches
        .control
        .set(focusable && !yields_tab_stop && !leaves_controls);
    let held = switches.clone();
    bind(press_focus, move |press_focus| {
        held.press_focus.set(press_focus)
    });
    let held = switches.clone();
    bind(ime, move |ime| held.ime.set(ime));
    switches.caret.set(caret);
    let held = switches.clone();
    bind(hit_area, move |area| *held.hit_area.borrow_mut() = area);
    let held = switches.clone();
    bind(capture_presses, move |area| {
        *held.capture_presses.borrow_mut() = area
    });
    let held = switches.clone();
    bind(claims, move |claims| *held.claims.borrow_mut() = claims);
    let held = switches.clone();
    bind(presses, move |presses| held.set_presses(presses));
    let held = switches.clone();
    bind(every_sample, move |every| held.every_sample.set(every));
    let held = switches.clone();
    bind(grabs_pointer, move |grabs| held.grabs_pointer.set(grabs));
    let held = switches.clone();
    bind(takes_wheel, move |takes| held.takes_wheel.set(takes));
    let held = switches.clone();
    bind(pointer_locked, move |locked| {
        held.pointer_locked.set(locked);
        beui_core_html::interactive::lock_pointer(node, locked);
    });
    let held_switches = switches.clone();
    let held = switches.clone();
    bind(keyboard, move |keyboard| {
        held.keyboard.set(keyboard);
        beui_core_html::ime::keyboard(node, keyboard);
    });
    // A node a held finger is kept by keeps the browser's long-press callout and text
    // selection off, which would otherwise take the hold.
    create_binding(move || {
        // This core finds no caret handles, so a claim on them is none.
        let claim = match takes.get() {
            claim if claim.within == Area::CaretHandles => FingerClaim::none(),
            claim => claim,
        };
        set_style(
            node,
            "touch-action",
            touch_action(&claim).map(str::to_owned),
        );
        held_switches.set_claim(claim.moves, claim.hold, claim.within.clone());
        let held_lifts = claim.hold;
        for name in [
            "-webkit-touch-callout",
            "user-select",
            "-webkit-user-select",
        ] {
            set_style(node, name, held_lifts.then(|| "none".to_owned()));
        }
    });
    create_binding(move || beui_core_html::ime::sync(ime_text.get().as_ref()));
    create_binding(move || {
        beui_core_html::ime::place(ime_cursor.get().and_then(|cursor| cursor.rect));
    });
    beui_core_html::interactive::decorate(
        node,
        Handlers {
            on_focus_change,
            on_activate,
            on_key,
            on_text,
            on_ime,
            on_hover_change,
            on_hover_move,
            on_pointed_change,
            on_pointer,
            on_forward,
            on_wheel,
            on_activate_change,
            on_step,
            on_motion,
            on_press_outside,
        },
        switches,
    );
    node
}

/// The browser's own contender, its scroller, is told the claim ahead of time: what it may still
/// pan. `touch-action` covers the whole element, so a claim narrowed `within` part of it holds
/// the browser off the rest of it too. A claim after a hold leaves panning to the browser until
/// the hold, then the core blocks it (beui-core-html's `attach_hold`).
fn touch_action(claim: &FingerClaim) -> Option<&'static str> {
    if claim.within == Area::Nowhere {
        return None;
    }
    if claim.pinch {
        return Some("none");
    }
    match claim.moves {
        FingerMoves::None if claim.hold => Some("manipulation"),
        FingerMoves::None => None,
        FingerMoves::All | FingerMoves::Draws => Some("none"),
        FingerMoves::Along(crate::types::Direction::Horizontal) => Some("pan-y"),
        FingerMoves::Along(crate::types::Direction::Vertical) => Some("pan-x"),
    }
}
