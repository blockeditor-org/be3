use be_tool_drive::Driven;
use beui_layer_drive::Reply;

const SIZE: &str = "1100x720";

fn run(fixture: &str, script: &str, delayed: bool) {
    let program = std::env::var("FIXTURES").expect(
        "FIXTURES names the fixtures program; run these through ./scripts/test //projects/be3/crates/beui-tests:test",
    );
    let mode = if delayed {
        " with delayed measurement"
    } else {
        ""
    };
    let mut arguments = vec![fixture];
    if delayed {
        arguments.push("--delay-measurement");
    }
    let program = Driven::start(be_tool_drive::Start {
        program,
        arguments: arguments.into_iter().map(str::to_owned).collect(),
        size: SIZE.to_owned(),
        libraries: std::env::var("HOST_LIBRARIES").ok(),
        ..be_tool_drive::Start::default()
    })
    .unwrap_or_else(|error| panic!("{fixture}{mode} did not start: {error}"));
    let commands = be_tool_drive::commands(script)
        .unwrap_or_else(|error| panic!("{fixture}'s script does not parse: {error}"));
    for (line, words) in commands {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match program.request(&words) {
            Ok(Reply::Text(_)) => {}
            Ok(_) => panic!("{fixture}{mode}: `{line}` answered with something other than text"),
            Err(error) => panic!(
                "{fixture}{mode}: `{line}` failed: {error}\n\n{}",
                program.log_report()
            ),
        }
    }
    if let Err(error) = program.close() {
        panic!("{fixture}{mode} did not exit cleanly: {error}");
    }
}

fn drive(fixture: &str, script: &str) {
    run(fixture, script, false);
    run(fixture, script, true);
}

mod back;
mod back_slide;
mod blank;
mod buttons;
mod canvas;
mod canvas_scrolled;
mod carry;
mod choices;
mod covered_scroll;
mod covering;
mod dates;
mod described;
mod dialogs;
mod docking;
mod docking_keys;
mod document_order;
mod drag;
mod drags;
mod editing;
mod fields;
mod filtered;
mod floating;
mod focus;
mod followed_reveal;
mod frame;
mod glided_reveal;
mod held_reorder;
mod held_selection;
mod host;
mod insets;
mod interactive;
mod layer_reports;
mod layered_text;
mod list;
mod list_items;
mod long_menus;
mod menus;
mod message_field;
mod modal_escape;
mod narrow_toast;
mod nested_paste;
mod nested_paste_field;
mod nested_stack_ties;
mod offset;
mod offset_moved;
mod overlay;
mod own_place;
mod palette;
mod pan_zoom;
mod paste;
mod picture;
mod pointer_lock;
mod popups;
mod portal;
mod press;
mod progress;
mod reorder;
mod reveal;
mod rows;
mod rows_missing;
mod scroll;
mod scroll_chain;
mod share;
mod sheet;
mod stack;
mod stack_ties;
mod stretch;
mod swipe_row;
mod table;
mod text;
mod text_area;
mod text_gap;
mod text_hooks;
mod text_input;
mod text_item;
mod text_moved;
mod text_rule;
mod threshold;
mod time_list;
mod toasts;
mod toggles;
mod tool_rows;
mod toolbar;
mod tree;
mod virtual_anchor;
mod virtual_handle;
mod virtual_list;
mod wheel_latch;
mod wrapping;
