use crate::frame::{ColorRole, Frame};
use beui_components_unstyled::{TextInputApi, on_back};

use beui_text_editor_core::FindDirection;

use crate::Button;
use crate::Icon;
use crate::TextInput;
use crate::ToggleButton;
use crate::back_slide::Ground;
use crate::text::{Text, TextColor, TextStyle};
use beui_components_unstyled::TextAreaState;
use beui_view::reactive::NodeId;
use beui_view::types::BackGesture;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_CASE_SENSITIVE, ICON_CHEVRON_DOWN, ICON_CHEVRON_UP, ICON_SEARCH, ICON_X,
};

use crate::list::List;
use crate::place::Place;
use crate::tokens::{Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

const BAR_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Sm);
const BAR_SPACING: Space = Space::Sm;
const QUERY_WIDTH: Size = Size::Custom(180.0);

#[component]
pub fn FindBar(state: TextAreaState, #[prop(default = false)] read_only: Prop<bool>) -> NodeId {
    Place::Line.provide();
    let open = state.find_open();
    let read_only = read_only.memo();
    let bar = view! {
        <List spacing=Space::None>
            <Show value={open}>
                <FindBarRows state={state} read_only />
            </Show>
        </List>
    };
    on_back(open, move |gesture| {
        if gesture == BackGesture::Invoked {
            state.leave_find();
        }
    });
    bar
}

#[component]
fn FindBarRows(state: TextAreaState, read_only: Memo<bool>) -> NodeId {
    Ground::Filled(ColorRole::Surface).provide();
    let summary = create_memo(move || state.find_summary());
    let no_matches = create_memo(move || !state.find_has_matches());
    let no_current = create_memo(move || !state.find_has_current());

    let query = state.find().query;
    let case_sensitive = state.find().case_sensitive;
    // `select_on_focus` makes it a text area's line in a browser too: the browser's own field takes
    // neither the focus nor a selection from here.
    let field = ComponentRef::new();
    let asked = state.find().asked;
    create_effect(move || {
        asked.track();
        let field: TextInputApi = field.get();
        field.state().focus();
        untrack(|| field.set_selection(0..field.value().len()));
    });
    let show_replace = state.find().show_replace;
    view! {
        <Frame fill=ColorRole::Surface>
            <List spacing=Space::None>
                <Frame padding=BAR_PADDING>
                    <List direction=Direction::Horizontal align=Align::Center spacing=BAR_SPACING>
                        <Text color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph=ICON_SEARCH />
                        </Text>
                        <Frame width=QUERY_WIDTH>
                            <TextInput
                                value={Binding::new(query, move |value: String| state.set_find_query(value))}
                                placeholder="Find"
                                label="Find"
                                api={field}
                                select_on_focus=true
                                @test_id={"text.find.query"}
                                on_submit={move |_: String| state.find_step(FindDirection::Next)}
                            />
                        </Frame>
                        <ToggleButton
                            glyph=ICON_CASE_SENSITIVE
                            icon_only=true
                            label="Match case"
                            pressed={Binding::new(case_sensitive, move |pressed: bool| state.set_find_case_sensitive(pressed))}
                            @test_id={"text.find.match-case"}
                        />
                        <Text style=TextStyle::CAPTION>{summary}</Text>
                        <Button
                            icon_only=true
                            glyph=ICON_CHEVRON_UP
                            label="Previous match"
                            disabled={no_matches}
                            @test_id={"text.find.previous"}
                            on_click={move || state.find_step(FindDirection::Previous)}
                        />
                        <Button
                            icon_only=true
                            glyph=ICON_CHEVRON_DOWN
                            label="Next match"
                            disabled={no_matches}
                            @test_id={"text.find.next"}
                            on_click={move || state.find_step(FindDirection::Next)}
                        />
                        <Button
                            icon_only=true
                            glyph=ICON_X
                            label="Close"
                            @test_id={"text.find.close"}
                            on_click={move || state.leave_find()}
                        />
                    </List>
                </Frame>
                <Show value={move || show_replace.get() && !read_only.get()}>
                    <ReplaceRow state={state} no_current={no_current} no_matches={no_matches} />
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn ReplaceRow(state: TextAreaState, no_current: Memo<bool>, no_matches: Memo<bool>) -> NodeId {
    let replacement = state.find().replacement;
    view! {
        <Frame padding=BAR_PADDING>
            <List direction=Direction::Horizontal align=Align::Center spacing=BAR_SPACING>
                <Frame width=QUERY_WIDTH>
                    <TextInput
                        value={Binding::new(replacement, move |value: String| state.set_find_replacement(value))}
                        placeholder="Replace"
                        label="Replace"
                        @test_id={"text.find.replacement"}
                    />
                </Frame>
                <Button
                    label="Replace"
                    disabled={no_current}
                    @test_id={"text.find.replace"}
                    on_click={move || state.replace_match()}
                />
                <Button
                    label="Replace All"
                    disabled={no_matches}
                    @test_id={"text.find.replace-all"}
                    on_click={move || state.replace_all_matches()}
                />
            </List>
        </Frame>
    }
}
