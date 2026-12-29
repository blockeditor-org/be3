use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::icons::{ICON_LAYOUT_GRID, ICON_TERMINAL};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Image, NodeId};
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{Editor, HostProgram, ProgramAction, ProgramCatalog};

const ICON_POINTS: f32 = 32.0;
const RUN: &str = "run";
const COLUMNS: usize = 4;
const RESULTS_HEIGHT: Size = Size::Custom(320.0);

#[derive(Clone, Copy)]
pub(crate) struct Programs {
    editor: Editor,
    scale: Memo<f32>,
    query: Signal<String>,
    highlighted: Signal<Option<String>>,
    catalog: Memo<ProgramCatalog>,
    pub(crate) offered: Memo<bool>,
}

impl Programs {
    pub(crate) fn new(editor: Editor) -> Self {
        let desktop = Desktop::of(editor);
        let programs = Self {
            editor,
            scale: pixels_per_point(),
            query: create_signal(String::new()),
            highlighted: create_signal(None),
            offered: create_memo(move || desktop.programs().get().is_some()),
            catalog: create_memo(move || desktop.programs().get().unwrap_or_default()),
        };
        // Listed before the panel first opens, which then shows them in its first frame.
        create_effect(move || {
            if programs.offered.get() {
                untrack(|| programs.list());
            }
        });
        programs
    }

    /// The panel opens with the programs last listed, and they are listed again.
    pub(crate) fn opened(&self) {
        self.query.set(String::new());
        self.highlighted.set(None);
        if self.offered.get_untracked() {
            self.list();
        }
    }

    fn list(&self) {
        let icon_size = (ICON_POINTS * self.scale.get_untracked()).ceil() as u32;
        Desktop::of(self.editor).request_program(ProgramAction::List { icon_size });
    }

    fn choose(&self, key: String) {
        let query = self.query.get_untracked();
        let action = match key == RUN {
            true => ProgramAction::Exec {
                command: self.catalog.with_untracked(|catalog| {
                    catalog
                        .shell
                        .iter()
                        .cloned()
                        .chain([query.trim().to_owned()])
                        .collect()
                }),
                launch: None,
            },
            false => ProgramAction::Launch {
                program: key,
                launch: None,
            },
        };
        Desktop::of(self.editor).request_program(action);
    }
}

fn item(program: &HostProgram) -> CommandPaletteItem {
    let detail = match program.comment.is_empty() {
        true => program.generic_name.clone(),
        false => program.comment.clone(),
    };
    let id = program.id.trim_end_matches(".desktop").to_owned();
    CommandPaletteItem {
        key: program.id.clone(),
        title: program.name.clone(),
        detail,
        terms: std::iter::once(program.generic_name.clone())
            .chain(program.keywords.iter().cloned())
            .chain(std::iter::once(id))
            .collect(),
        glyph: Some(ICON_LAYOUT_GRID),
        image: program
            .icon
            .as_ref()
            .filter(|icon| icon.is_whole())
            .map(|icon| Image::from_rgba(icon.width, icon.height, icon.rgba.clone())),
        ..CommandPaletteItem::default()
    }
}

fn run_item(query: &str) -> CommandPaletteItem {
    CommandPaletteItem {
        key: RUN.to_owned(),
        title: format!("Run \u{201c}{}\u{201d}", query.trim()),
        detail: "Run it as a command".to_owned(),
        glyph: Some(ICON_TERMINAL),
        ranked: Some(0),
        ..CommandPaletteItem::default()
    }
}

#[component]
pub(super) fn ProgramSearch(
    programs: Programs,
    focused: Memo<bool>,
    close: Callback<()>,
) -> NodeId {
    let catalog = programs.catalog;
    let query = programs.query;
    let searching = create_memo(move || !query.with(|query| query.trim().is_empty()));
    let items = create_memo(move || {
        let query = query.get();
        catalog.with(|catalog| {
            catalog
                .programs
                .iter()
                .map(item)
                // A typed line runs through the shell the host names, so only once it has.
                .chain(
                    (!query.trim().is_empty() && !catalog.shell.is_empty())
                        .then(|| run_item(&query)),
                )
                .collect::<Vec<_>>()
        })
    });
    let waiting = create_memo(move || !searching.get() && catalog.with(|catalog| !catalog.listed));
    let none = create_memo(move || {
        !searching.get() && catalog.with(|catalog| catalog.listed && catalog.programs.is_empty())
    });
    let steady = create_memo(move || catalog.with(|catalog| !catalog.programs.is_empty()));
    view! {
        <List spacing=Space::Sm>
            <SearchList
                items
                query
                highlighted={programs.highlighted}
                columns={move || match searching.get() {
                    true => 1,
                    false => COLUMNS,
                }}
                focused
                list_height={move || match steady.get() {
                    true => Length::Size(RESULTS_HEIGHT),
                    false => Length::AtMost(RESULTS_HEIGHT),
                }}
                placeholder="Search programs, or type a command"
                label="Search programs"
                id="desktop.apps"
                on_select={move |key: String| {
                    programs.choose(key);
                    close.call(());
                }}
            />
            <Show value={waiting}>
                <LoadingState label="Loading programs" />
            </Show>
            <Show value={none}>
                <EmptyState title="No programs found." />
            </Show>
        </List>
    }
}
