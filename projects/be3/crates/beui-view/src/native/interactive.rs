use crate::components::interactive::InteractiveProps;
use crate::native::reactive::bind_prop;
use crate::reactive::Callback;
use crate::reactive::Get;
use crate::reactive::create_binding;
use crate::reactive::create_effect_on;
use crate::reactive::on_cleanup;
use beui_core::base::interactive::InteractiveNode;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

use std::cell::Cell;
use std::rc::Rc;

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
    assert!(
        focusable
            || (on_focus_change.is_empty()
                && on_activate_change.is_empty()
                && on_activate.is_empty()
                && on_step.is_empty()
                && on_text.is_empty()
                && on_ime.is_empty()
                && on_key.is_empty()
                && on_motion.is_empty()),
        "an Interactive handed focus callbacks has to be focusable"
    );
    let on_focus_change = match on_focus_change.is_empty() {
        true => on_focus_change,
        false => {
            let held = Rc::new(Cell::new(false));
            let holding = Rc::clone(&held);
            on_cleanup(move || {
                let live = beui_core::current::try_with_document(|_| ()).is_some();
                if held.get() && live {
                    on_focus_change.call(false);
                }
            });
            Callback::new(move |focused: bool| {
                holding.set(focused);
                on_focus_change.call(focused);
            })
        }
    };
    let interactive = with_document(|document| {
        let interactive = document.create_interactive(focusable);
        let node = document.arena.state_mut_as::<InteractiveNode>(interactive);
        if let Some(focus) = node.focus.as_mut() {
            focus.yields_tab_stop = yields_tab_stop;
            focus.caret = caret;
            focus.on_focus_change = on_focus_change;
            focus.on_activate_change = on_activate_change;
            focus.on_activate = on_activate;
            focus.on_step = on_step;
            focus.on_ime = on_ime;
            focus.on_key = on_key;
            focus.on_motion = on_motion;
        }
        node.leaves_controls = leaves_controls;
        node.on_hover_change = on_hover_change;
        node.on_hover_move = on_hover_move;
        node.on_pointed_change = on_pointed_change;
        node.on_pointer = on_pointer;
        node.on_wheel = on_wheel;
        node.on_forward = on_forward;
        document.set_interactive_on_press_outside(interactive, on_press_outside);
        if focusable {
            document.set_interactive_on_text(interactive, on_text);
        }
        if let Some(child) = children {
            document.set_interactive_child(interactive, child);
        }
        interactive
    });
    if focusable {
        create_binding(move || {
            let (tab_stop, ime) = (tab_stop.get(), ime.get());
            let (masked, keyboard) = (masked.get(), keyboard.get());
            with_document(|document| {
                document.set_focusable_tab_stop(interactive, tab_stop);
                document.set_focusable_ime(interactive, ime);
                document.set_focusable_masked(interactive, masked);
                document.set_focusable_keyboard(interactive, keyboard);
            })
        });
        create_binding(move || {
            let cursor = ime_cursor.get();
            with_document(|document| document.set_focusable_ime_cursor(interactive, cursor))
        });
        create_binding(move || {
            let text = ime_text.get();
            with_document(|document| document.set_focusable_ime_text(interactive, text))
        });
        create_effect_on(
            move || focused.get(),
            move |&wanted, asked| {
                if !wanted && asked != Some(&true) {
                    return;
                }
                with_document(|document| match wanted {
                    // What was built within it with the focus keeps that.
                    true if asked.is_none() && document.focus_is_within(interactive.id()) => {}
                    true => document.focus_focusable(interactive.id()),
                    false if document.input().focused() == Some(interactive.id()) => {
                        document.update_focus(None)
                    }
                    false => {}
                });
            },
        );
    }
    bind_prop(
        interactive,
        pointer_locked,
        Document::set_interactive_locks_pointer,
    );
    bind_prop(interactive, cursor, Document::set_interactive_cursor);
    bind_prop(
        interactive,
        cursor_image,
        Document::set_interactive_cursor_image,
    );
    create_binding(move || {
        let pressing = press_focus.get();
        let (target, grabs) = (touch_target.get(), grabs_pointer.get());
        let takes_wheel = takes_wheel.get();
        let every = every_sample.get();
        let inhibits = inhibits_shortcuts.get();
        let wheel = forwards_wheel.get();
        let clipboard = clipboard_keys.get();
        with_document(|document| {
            document.set_interactive_clipboard_keys(interactive, clipboard);
            document.set_interactive_press_focus(interactive, pressing);
            document.set_interactive_touch_target(interactive, target);
            document.set_interactive_every_sample(interactive, every);
            document.set_interactive_grabs_pointer(interactive, grabs);
            document.set_interactive_takes_wheel(interactive, takes_wheel);
            document.set_interactive_inhibits_shortcuts(interactive, inhibits);
            document.set_interactive_forwards_wheel(interactive, wheel);
        })
    });
    create_binding(move || {
        let (hit, captures) = (hit_area.get(), capture_presses.get());
        let (claim, claimed) = (takes.get(), claims.get());
        let presses = presses.get();
        with_document(|document| {
            document.set_interactive_hit_area(interactive, hit);
            document.set_interactive_captures(interactive, captures);
            document.set_interactive_presses(interactive, presses);
            document.set_interactive_takes(interactive, claim);
            document.set_interactive_claims(interactive, claimed);
        })
    });
    interactive.id()
}
