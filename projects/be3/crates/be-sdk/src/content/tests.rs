use std::cell::Cell;
use std::rc::Rc;

use be_block_content::{Edit, LiveEdit, ObjectId, Touched};
use be_type_checklist::{Checklist, ChecklistContent};

use super::LiveContent;
use crate::Subscription;
use crate::host::Host;
use crate::host::HostContent;

fn arrived(operation: Vec<u8>, mine: bool) -> crate::EditorOperation {
    crate::EditorOperation {
        landed: be_block_content::Landed::On {
            operation,
            unsettled: 0,
        },
        mine,
    }
}

mod a_block_is_projected_as_one_content_type;
mod a_foreign_edit_during_an_edit_in_flight_keeps_both;
mod a_foreign_edit_during_an_edit_in_flight_runs_only_what_either_touched;
mod a_gesture_the_replica_ended_is_cancelled_and_its_later_edits_dropped;
mod a_peer_edit_beneath_the_hosts_unsettled_edits_runs_only_what_either_touched;
mod a_snapshot_carries_where_removed_items_were;
mod an_edit_answered_as_it_was_made_asks_for_no_frame;
mod an_edit_before_the_content_arrives_is_dropped;
mod an_edit_coming_back_as_mine_runs_nothing_again;
mod an_edit_in_a_gesture_that_is_not_open_is_dropped;
mod an_edit_rereads_only_the_objects_it_touched;
mod an_operation_runs_only_the_watchers_of_what_it_touched;
mod an_undecodable_operation_asks_for_a_fresh_snapshot;
mod another_block_takes_edits_by_its_own_access;
mod content_asked_for_as_the_editor_joins_is_the_first_views;
mod lacking_edits_a_read_takes_are_announced_at_the_next_pump;
mod two_editors_of_one_instance_share_a_blocks_projection;
mod updates_for_another_block_reach_only_its_projection;

struct Fixture {
    host: Host,
    projection: LiveContent<ChecklistContent>,
    first: ObjectId,
    second: ObjectId,
    runs: [Rc<Cell<u32>>; 3],
    _watching: Vec<Subscription>,
}

impl Fixture {
    fn new() -> Self {
        let host = Host::default();
        host.set_editable(true);
        let (first, add_first) = Checklist::add("milk");
        let (second, add_second) = Checklist::add("eggs");
        let mut content = ChecklistContent::default();
        content.apply(&add_first);
        content.apply(&add_second);
        host.set_block_content(HostContent::of(&content));
        let projection =
            LiveContent::<ChecklistContent>::new(host.clone(), None, uuid::Uuid::nil());
        let runs = [
            Rc::new(Cell::new(0)),
            Rc::new(Cell::new(0)),
            Rc::new(Cell::new(0)),
        ];
        let watching = [
            Touched::Subtree(first),
            Touched::Subtree(second),
            Touched::Field(ObjectId::ROOT, Checklist::ITEMS.index()),
        ]
        .into_iter()
        .zip(runs.iter().cloned())
        .map(|(key, count)| projection.on_touched(key, move |_, _| count.set(count.get() + 1)))
        .collect();
        projection.pump();
        assert_eq!(host.take_content_resend_requests(), [None]);
        let fixture = Self {
            host,
            projection,
            first,
            second,
            runs,
            _watching: watching,
        };
        fixture.reset();
        fixture
    }

    fn reset(&self) {
        for count in &self.runs {
            count.set(0);
        }
    }

    fn runs(&self) -> [u32; 3] {
        self.runs.clone().map(|count| count.get())
    }

    fn arrive(&self, edits: &[(Edit, bool)]) {
        self.host.push_content_operations(
            edits
                .iter()
                .map(|(edit, mine)| arrived(ChecklistContent::encode_operation(edit), *mine))
                .collect(),
        );
        self.projection.pump();
    }

    fn text(&self, id: ObjectId) -> String {
        self.projection
            .read(|content| content.root().items.get(id).map(|item| item.text.clone()))
            .ok()
            .flatten()
            .unwrap_or_default()
    }
}
