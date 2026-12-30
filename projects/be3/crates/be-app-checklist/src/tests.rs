use be_sdk_beui::be_block_content::{Edit, ObjectId};
use be_sdk_beui::beui::native::Document;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_checklist::{Checklist as ChecklistModel, ChecklistContent};
use uuid::Uuid;

use crate::root::ChecklistRoot;

mod a_checklist_drawn_at_a_finer_raster_is_sharper_where_it_was;
mod a_checklist_this_build_cannot_read_says_so_rather_than_loading;
mod a_long_checklist_scrolls_under_its_add_bar_on_a_phone;
mod a_new_checklist_asks_only_for_its_first_task;
mod a_preview_shows_the_tasks_with_nothing_to_press;
mod adding_an_item_puts_it_on_the_list;
mod an_edit_from_elsewhere_leaves_the_other_rows_alone;
mod every_control_of_a_checklist_has_its_own_place_in_a_narrow_pane;
mod filtering_to_open_hides_the_items_that_are_done;
mod the_checklist_waits_for_its_content;

struct Harness {
    editor: BeuiTest<ChecklistRoot>,
}

impl Harness {
    fn new(items: &[(&str, bool)]) -> Self {
        let block = Uuid::new_v4();
        let mut content = ChecklistContent::default();
        for (text, done) in items {
            let (id, add) = ChecklistModel::add(*text);
            content.apply(&add);
            if *done {
                content.apply(&ChecklistModel::set_done(id, true));
            }
        }
        let mut harness = Self {
            editor: BeuiTest::editing(block),
        };
        harness
            .editor
            .store()
            .register(be_type_checklist::registrations());
        harness.editor.hold(None, content);
        harness.run();
        harness
    }

    fn run(&mut self) {
        self.editor.run();
    }

    fn arrive(&mut self, operation: Edit) {
        self.editor.edit::<ChecklistContent>(None, &operation);
    }

    fn click(&mut self, test_id: &str) {
        self.editor.click(test_id);
        self.run();
    }

    fn type_text(&mut self, text: &str) {
        self.editor.type_text(text);
        self.run();
    }

    fn document(&self) -> std::cell::Ref<'_, Document> {
        self.editor.document()
    }

    fn snapshot(&mut self, name: &str) {
        self.editor.snapshot(name);
    }

    fn content(&self) -> ChecklistContent {
        self.editor.content(None)
    }

    fn items(&self) -> Vec<(String, bool)> {
        self.content()
            .root()
            .items
            .iter()
            .map(|item| (item.text.clone(), item.done))
            .collect()
    }

    fn place(&mut self, size: be_sdk_beui::beui::Vec2, raster: f32) {
        self.editor.set_size(size);
        self.editor.set_raster(raster);
    }

    fn id(&self, index: usize) -> ObjectId {
        self.content().root().items[index].id
    }
}
