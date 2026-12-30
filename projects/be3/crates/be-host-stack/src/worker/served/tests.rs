use be_block_graph::BlockParent;

use super::*;
use crate::replies::Reply;

mod a_command_on_a_block_waits_behind_a_deferred_move_into_it;
mod a_move_goes_on_while_the_lane_reads_a_tree;
mod a_restore_waits_for_no_call;
mod a_version_admitted_while_the_lane_is_busy_waits_for_it;
mod an_edit_waits_only_behind_what_its_editor_needs;
