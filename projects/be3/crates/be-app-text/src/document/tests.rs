use be_sdk_beui::be_block_content::block_url::block_url;
use uuid::Uuid;

use be_type_text::TextBlock;
use beui_text_editor_core::{Document, TextChanges};

use super::{BlockDocument, History, TextBody, inside_block_url};

mod a_text_in_a_language_the_editor_does_not_know_is_plain_and_keeps_its_name;
mod block_urls_have_no_cursor_stops_inside_them;
mod choosing_the_language_and_width_a_text_has_edits_nothing;
mod edits_go_out_as_body_changes_and_foreign_edits_land_where_they_were_made;
mod undo_and_redo_are_asked_of_the_host;
