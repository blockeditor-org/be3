use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_database_view::grid::Grid;

use crate::database_view::root::data::Data;
use crate::database_view::root::header::{Heading, HeadingScrolled};

#[component]
pub fn Spreadsheet(data: Data, heading: Memo<Heading>) -> NodeId {
    let fields = data.fields;
    let empty = create_memo(move || fields.with(Vec::is_empty));
    view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <Scroll @test_id={"database-view.spreadsheet"}>
                <HeadingScrolled data={data} heading={heading} />
                <Show
                    value={empty}
                    fallback={move || view! {
                        <ListItem grow=1.0>
                            <Grid data={data.table_view()} />
                        </ListItem>
                    }}
                >
                    <ListItem grow=1.0>
                        <EmptyState title="This database has no columns yet." />
                    </ListItem>
                </Show>
            </Scroll>
        </Frame>
    }
}
