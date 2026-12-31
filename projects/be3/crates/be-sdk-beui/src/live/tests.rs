use be_sdk::{BlockInfo, BlockParent, BlockQuery};
use uuid::Uuid;

use super::*;

mod a_boundary_waits_for_the_editors_own_content_and_no_others;
mod a_boundary_waits_for_what_is_read_under_it_until_it_arrives;
mod a_read_in_a_memo_runs_it_again_only_as_the_value_changes;
