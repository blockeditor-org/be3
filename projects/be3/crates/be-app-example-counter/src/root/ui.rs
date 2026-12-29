use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{ContentExt, Editor};
use be_type_example_counter::{Counter as CounterModel, CounterContent};
use beui::{Align, Direction};

const BUTTON_WIDTH: f32 = 44.0;

#[component]
pub fn Counter(editor: Editor) -> NodeId {
    let counter = editor.content::<CounterContent>(editor.block_id()).signal();
    let count = counter.field(ObjectId::ROOT, CounterModel::COUNT);
    // A host's tests check with one that what an app stops on whenever it opens stays closed.
    let opened = StoredCell::new(false);
    create_effect(move || {
        let count = count.get().get();
        if counter.ready().is_ok() && !opened.replace(true) {
            assert!(count >= 0, "a counter below zero stops its app as it opens");
        }
    });
    let shown = create_memo(move || count.get().get().to_string());
    let decrement = move || counter.operate(CounterModel::add(-1));
    let increment = move || counter.operate(CounterModel::add(1));
    let reset = move || {
        if let Ok(edit) = counter.read(|content| content.root().reset()) {
            counter.operate(edit);
        }
    };
    view! {
        <Page>
            <Text style=TextStyle::DISPLAY @test_id={"counter.value"}>{shown}</Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ListItem length=BUTTON_WIDTH>
                    <Button
                        label="-"
                        role=ButtonRole::Primary
                        @test_id={"counter.decrement"}
                        on_click={decrement}
                    />
                </ListItem>
                <ListItem length=BUTTON_WIDTH>
                    <Button
                        label="+"
                        role=ButtonRole::Primary
                        @test_id={"counter.increment"}
                        on_click={increment}
                    />
                </ListItem>
                <Button label="Reset" @test_id={"counter.reset"} on_click={reset} />
            </List>
        </Page>
    }
}
