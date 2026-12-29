use beui::reactive::Get;
use beui::reactive::Set;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use be_sdk::toolkit::Toolkit;
use be_sdk::{
    Artifact, EditorInstanceId, HostView, Opening, ParentView, View as ShownView, ViewHandler,
    ViewPlacement,
};
use be_sdk_beui_platform_api::{Report, View};
use beui::WindowId;
use beui::native::Document;
use beui::reactive::{NodeId, RenderFn, Scope};
use beui::styled::WindowHandle;

use crate::beui_frame::{BeuiFrame, FrameBar, FrameChrome};
use crate::dialog::{AppDialog, DialogControl, SettingsDialog};
use crate::docked::{DockedTabBody, DockedTabs};
use crate::editor::{beside, state};
use crate::export::{ExportDialog, ExporterSettings, keep_made, missing, named};
use crate::headless::Adopted;
use crate::module::{Module, Shown};
use crate::picking::Pickers;
use crate::{BeuiRoot, Creation, Editor, ExportRequest, LiveExt, OwnedEditor};

pub struct BeuiApp<A: BeuiRoot>(PhantomData<A>);

impl<A: BeuiRoot> be_sdk::App for BeuiApp<A> {
    fn open(opening: Opening) -> Box<dyn Any> {
        Self::opened(opening, None).1
    }

    fn views(module: &be_sdk::Module) -> Box<dyn ViewHandler> {
        crate::module::views(module)
    }
}

impl<A: BeuiRoot> BeuiApp<A> {
    /// The editor `opening` opens, showing `adopted` if one is given, and what keeps it open.
    pub(crate) fn opened(opening: Opening, adopted: Option<Adopted>) -> (Editor, Box<dyn Any>) {
        crate::editor::install();
        let editor = opening.editor();
        let toolkit = Toolkit::of(editor);
        if let Some(size) =
            A::intrinsic_size().filter(|_| toolkit.intrinsic_size().current().is_none())
        {
            editor.set_intrinsic_size(size);
        }
        match opening {
            Opening::Editor(editor) => Self::framed(editor, adopted, false, |editor| {
                A::View().editor(editor).build()
            }),
            Opening::Join(editor) => Self::framed(editor, None, true, |editor| {
                A::Join().editor(editor).build()
            }),
            Opening::Picker(editor, open) => Self::framed(editor, None, false, move |editor| {
                A::Picker().editor(editor).open(open.clone()).build()
            }),
            Opening::Rename(editor, open) => Self::framed(editor, None, false, move |editor| {
                // A form that draws its own sheet shows what is beneath around it.
                let clear_color = match open.sheet {
                    Some(_) => beui::styled::ColorRole::None,
                    None => beui::styled::ColorRole::Surface,
                };
                beui::reactive::view! {
                    <beui::styled::Root clear_color>
                        <AppDialog editor>|| beui::reactive::view! {
                            <A::Rename editor open />
                        }</AppDialog>
                    </beui::styled::Root>
                }
            }),
            Opening::Host(editor) => run(editor, A::host),
            Opening::Creation(creation) => {
                creation.on_create(A::create_block);
                Self::show(editor, None, Shows::Creation(creation))
            }
            Opening::Artifact(artifact) => {
                let exporter = Self::exporter_of(&artifact);
                run(editor, |source| keep_made(artifact, source, exporter))
            }
            Opening::ArtifactSettings(artifact) => {
                Self::exporter_of(&artifact);
                Self::show(editor, None, Shows::Settings(artifact))
            }
            Opening::Export(editor, request) => Self::show(editor, None, Shows::Export(request)),
        }
    }

    /// `editor`, or the one `adopted` holds, whose frame shows `view`.
    fn framed(
        editor: Editor,
        adopted: Option<Adopted>,
        joined: bool,
        view: impl Fn(Editor) -> beui::styled::Root + 'static,
    ) -> (Editor, Box<dyn Any>) {
        let (editor, owned, preview, own) = match adopted {
            None => (editor, None, beside(editor), None),
            Some(Adopted::Editor(owned, own)) => {
                let editor = *owned;
                (editor, Some(owned), beside(editor), own)
            }
            Some(Adopted::Preview(preview)) => {
                let owned = beside(*preview);
                (*owned, Some(owned), preview, None)
            }
        };
        state(editor).exporters.replace(Rc::from(A::exporters()));
        // A test's own view is for the first window that shows it.
        let own = Cell::new(own);
        let shows = Shows::Editor {
            preview,
            chrome: Rc::default(),
            joined,
            view: Rc::new(move || match own.take() {
                Some(own) => own(),
                None => view(editor),
            }),
        };
        Self::show(editor, owned, shows)
    }

    /// The exporter that makes `artifact`, which describes it.
    fn exporter_of(artifact: &Artifact) -> Option<crate::Exporter> {
        let exporter = named(&A::exporters(), artifact.exporter());
        let (describing, missing) = (exporter.clone(), missing(artifact.exporter()));
        artifact.on_describe(move |settings| match &describing {
            Some(exporter) => exporter.describe(settings),
            None => Err(missing.clone()),
        });
        exporter
    }

    /// Has the app's views show `editor`, which `owned` holds, or what `shows` has does.
    fn show(editor: Editor, owned: Option<OwnedEditor>, shows: Shows) -> (Editor, Box<dyn Any>) {
        let toolkit = Toolkit::of(editor);
        let module = Module::of(toolkit).expect("an editor belongs to a module");
        let instance = toolkit.instance().expect("an editor is an instance");
        let parts = Parts::<A> {
            toolkit,
            editor,
            _owned: owned,
            shows,
            dialog: Rc::default(),
            dialog_control: Rc::default(),
            docked: Rc::default(),
            main_loads: crate::loading::Loads::default(),
            preview_loads: crate::loading::Loads::of_preview(),
            covers: Rc::default(),
            root: PhantomData,
        };
        module.show(instance, Rc::new(parts));
        (editor, Box::new(Showing { module, instance }))
    }
}

/// An editor the app's views show, until it is dropped.
struct Showing {
    module: Rc<Module>,
    instance: EditorInstanceId,
}

impl Drop for Showing {
    fn drop(&mut self) {
        self.module.hide(self.instance);
    }
}

/// Runs `work` on `editor`, which nothing shows, in a scope of its own.
fn run(editor: Editor, work: impl FnOnce(Editor)) -> (Editor, Box<dyn Any>) {
    let toolkit = Toolkit::of(editor);
    let scope = Rc::new(Scope::root());
    let turns = Rc::downgrade(&scope);
    toolkit.on_turn(move || {
        if let Some(scope) = turns.upgrade() {
            // Inside an entry, so the effects woken by what arrived run as it ends, as in a frame.
            scope.run(|| toolkit.begin_frame());
        }
    });
    scope.run(|| work(editor));
    (editor, Box::new(scope))
}

struct Parts<A: BeuiRoot> {
    toolkit: Toolkit,
    editor: Editor,
    /// What keeps `editor`, where a test hands it one of its own.
    _owned: Option<OwnedEditor>,
    shows: Shows,
    /// The content of the dialog it shows, but for an editor.
    dialog: Rc<Cell<Option<beui::NodeId>>>,
    dialog_control: Rc<Cell<Option<DialogControl>>>,
    docked: Rc<DockedTabs>,
    /// What the editor's frame, in every view that shows it, and the preview still wait for (`crate::loading::Loads`).
    main_loads: crate::loading::Loads,
    preview_loads: crate::loading::Loads,
    /// How far from the edges of each view its placer draws over it (`View::insets`).
    covers: Rc<RefCell<HashMap<be_sdk::ViewId, beui::reactive::Signal<beui::Sides>>>>,
    root: PhantomData<A>,
}

/// What the views of an instance show, by how it opened.
enum Shows {
    Editor {
        preview: OwnedEditor,
        chrome: Rc<BeuiFrame>,
        joined: bool,
        /// What its frame holds.
        view: Rc<dyn Fn() -> beui::styled::Root>,
    },
    Creation(Creation),
    Settings(Artifact),
    /// The Export dialog, of the block the editor reads.
    Export(ExportRequest),
}

impl<A: BeuiRoot> Parts<A> {
    /// The dialog `body` shows, in the frame its host gives it.
    fn dialog(&self, body: impl Fn() -> NodeId + 'static) -> RenderFn<WindowHandle, NodeId> {
        let dialog = Rc::clone(&self.dialog);
        let control = Rc::clone(&self.dialog_control);
        let editor = self.editor;
        let body = Rc::new(body);
        RenderFn::new(move |_: WindowHandle| {
            let (control, body) = (Rc::clone(&control), Rc::clone(&body));
            let node = beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::Surface>
                    <AppDialog editor control>|| { body() }</AppDialog>
                </beui::styled::Root>
            }
            .child();
            dialog.set(Some(node));
            node
        })
    }

    fn export_dialog(&self, request: &ExportRequest) -> RenderFn<WindowHandle, NodeId> {
        let (source, request) = (self.editor, request.clone());
        let exporter = named(&A::exporters(), &request.exporter);
        self.dialog(move || {
            let (request, exporter) = (request.clone(), exporter.clone());
            beui::reactive::view! {
                <ExportDialog source exporter request />
            }
        })
    }

    fn creation_dialog(&self, creation: &Creation) -> RenderFn<WindowHandle, NodeId> {
        let creation = creation.clone();
        self.dialog(move || {
            let creation = creation.clone();
            let children = creation.editor();
            beui::reactive::view! {
                <beui::styled::Layers>
                    <A::Creation creation />
                    <Pickers editor=children />
                </beui::styled::Layers>
            }
        })
    }

    fn settings_dialog(&self, artifact: &Artifact) -> RenderFn<WindowHandle, NodeId> {
        let artifact = artifact.clone();
        self.dialog(move || {
            let (outer, inner) = (artifact.clone(), artifact.clone());
            beui::reactive::view! {
                <SettingsDialog artifact={outer}>|| {
                    let artifact = inner.clone();
                    let value = artifact.settings().signal();
                    match named(&A::exporters(), artifact.exporter()) {
                        Some(exporter) => {
                            let edit = beui::reactive::Callback::new(move |data: Vec<u8>| {
                                artifact.set_settings(data);
                            });
                            beui::reactive::view! {
                                <ExporterSettings exporter value edit />
                            }
                        }
                        None => beui::reactive::view! {
                            <beui::styled::Text style=beui::styled::TextStyle::CAPTION>
                                "This editor no longer makes this artifact."
                            </beui::styled::Text>
                        },
                    }
                }</SettingsDialog>
            }
        })
    }

    fn frame_content(
        &self,
        chrome: &Rc<BeuiFrame>,
        joined: bool,
        view: &Rc<dyn Fn() -> beui::styled::Root>,
        docked: bool,
    ) -> RenderFn<WindowHandle, NodeId> {
        let editor = self.editor;
        let (chrome, view) = (Rc::clone(chrome), Rc::clone(view));
        let tabs = Rc::clone(&self.docked);
        let loads = self.main_loads.clone();
        RenderFn::new(move |_: WindowHandle| {
            beui::reactive::provide_context(loads.clone());
            beui::reactive::provide_text_scale(state(editor).text_scale());
            tabs.provide_slot(editor, chrome.listed(), docked);
            let (chrome, view) = (Rc::clone(&chrome), Rc::clone(&view));
            let docked = Rc::clone(&tabs);
            beui::reactive::view! {
                <FrameChrome chrome editor joined docked view />
            }
            .child()
        })
    }

    /// `content` in the view `view`, clear of what its placer draws over its edges but for what takes
    /// that as insets.
    fn clear_of_covers(
        &self,
        view: be_sdk::ViewId,
        content: RenderFn<WindowHandle, NodeId>,
    ) -> RenderFn<WindowHandle, NodeId> {
        let covers = Rc::clone(&self.covers);
        RenderFn::new(move |window: WindowHandle| {
            let cover = beui::reactive::create_signal(beui::Sides::ZERO);
            covers.borrow_mut().insert(view, cover);
            let covers = Rc::clone(&covers);
            beui::reactive::on_cleanup(move || {
                let mut covers = covers.borrow_mut();
                if covers.get(&view) == Some(&cover) {
                    covers.remove(&view);
                }
            });
            let content = content.call(window);
            beui::reactive::view! {
                <beui::styled::Frame padding={move || beui::styled::Padding::custom(cover.get())}>
                    {content}
                </beui::styled::Frame>
            }
        })
    }

    fn preview_content(&self, editor: Editor) -> RenderFn<WindowHandle, NodeId> {
        let loads = self.preview_loads.clone();
        RenderFn::new(move |_: WindowHandle| {
            beui::reactive::provide_context(loads.clone());
            beui::reactive::provide_text_scale(state(editor).text_scale());
            beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::None>
                    <A::Preview editor />
                </beui::styled::Root>
            }
            .child()
        })
    }

    fn tab_content(&self, tab: u64) -> RenderFn<WindowHandle, NodeId> {
        let tabs = Rc::clone(&self.docked);
        RenderFn::new(move |_: WindowHandle| {
            let tabs = Rc::clone(&tabs);
            let clear = match tabs.is_bar(tab) {
                true => beui::styled::ColorRole::None,
                false => beui::styled::ColorRole::Background,
            };
            beui::reactive::view! {
                <beui::styled::Root clear_color=clear>
                    <DockedTabBody tabs tab />
                </beui::styled::Root>
            }
            .child()
        })
    }

    fn display_content(&self, display: u32) -> RenderFn<WindowHandle, NodeId> {
        let editor = self.editor;
        RenderFn::new(move |_: WindowHandle| {
            let shown = state(editor).on_displays;
            beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::None>
                    <beui::reactive::Show
                        value={shown}
                        fallback={|| beui::reactive::view! {
                            <beui::styled::Frame />
                        }}
                    >|shown: beui::reactive::ReadSignal<crate::editor::OnDisplays>| {
                        shown.get_untracked().on(display)
                    }</beui::reactive::Show>
                </beui::styled::Root>
            }
            .child()
        })
    }

    fn window_report(view_size: beui::Vec2, document: &Document, window: WindowId) -> Report {
        Report {
            content: None,
            painted: vec![beui::Rect::from_min_size(beui::Pos2::ZERO, view_size)],
            floating: document.overlay_rects(window),
            floating_painted: document.overlay_painted_rects(window),
            marks: document.mark_rects(window),
            marks_painted: document.mark_painted_rects(window),
            drawing: document.drawing_rects(window),
            claims: document
                .press_claims(window)
                .into_iter()
                .map(|(modifiers, rect)| be_sdk::Claim { modifiers, rect })
                .collect(),
            keeps_focus: document.press_keeps_focus(window),
            fitted: document.fitted_window_size(window),
            shows_through: false,
            loading: false,
        }
    }

    fn frame_report(
        &self,
        chrome: &BeuiFrame,
        view: &View,
        context: &beui::native::Context,
        document: &mut Document,
        window: WindowId,
    ) -> (Report, bool) {
        state(self.editor).end_frame(document, window);
        state(self.editor).fit_intrinsic(document, context);
        self.docked.measure_bars(document, context);
        let fitted = document.fitted_window_size(window);
        let rect = beui::Rect::from_min_size(beui::Pos2::ZERO, fitted.unwrap_or(view.size));
        let report = Report {
            content: chrome
                .content()
                .and_then(|content| document.node_rect(content)),
            painted: vec![rect],
            floating: document.overlay_rects(window),
            floating_painted: document.overlay_painted_rects(window),
            marks: document.mark_rects(window),
            marks_painted: document.mark_painted_rects(window),
            drawing: document.drawing_rects(window),
            claims: document
                .press_claims(window)
                .into_iter()
                .map(|(modifiers, rect)| be_sdk::Claim { modifiers, rect })
                .collect(),
            keeps_focus: document.press_keeps_focus(window),
            fitted,
            shows_through: shows_through(self.editor),
            loading: false,
        };
        (report, chrome.exit().take())
    }
}

/// Has `editor` take in what came, inside the document, as its callbacks change what it shows.
fn take_turn(editor: Editor, document: &mut Document) {
    beui::native::with_reactive_scope(document, || Toolkit::of(editor).begin_frame());
}

/// An editor that took its placer's frame shows the placer's world around its content.
fn shows_through(editor: Editor) -> bool {
    editor.placed_content().current().is_some()
}

fn steer(document: &mut Document, control: Option<DialogControl>, view: &View) {
    if let Some(control) = control {
        beui::native::with_reactive_scope(document, || control.frame(view.spec.dialog));
    }
}

fn measured(
    document: &mut Document,
    context: &beui::native::Context,
    node: Option<beui::NodeId>,
    width: f32,
) -> Option<beui::Rect> {
    document
        .measure_node(context, node?, beui::vec2(width, f32::INFINITY))
        .filter(|measured| measured.y.is_finite())
        .map(|measured| beui::Rect::from_min_size(beui::Pos2::ZERO, beui::vec2(width, measured.y)))
}

/// A view with nothing to show yet. Its `Root` clears to nothing, so it reports no backdrop and
/// the host backs it as it backs a view not yet drawn (its placer's), never with beui's default
/// black.
fn empty() -> RenderFn<WindowHandle, NodeId> {
    RenderFn::new(|_: WindowHandle| {
        beui::reactive::view! {
            <beui::styled::Root clear_color=beui::styled::ColorRole::None>
                <beui::styled::Frame />
            </beui::styled::Root>
        }
        .child()
    })
}

impl<A: BeuiRoot> Shown for Parts<A> {
    fn toolkit(&self) -> Toolkit {
        self.toolkit
    }

    fn docked_key(&self, docked: bool) -> bool {
        self.docked.key(docked)
    }

    fn content(&self, view: ShownView, docked: bool) -> RenderFn<WindowHandle, NodeId> {
        let main = view.placement == ViewPlacement::Parent(ParentView::Main);
        let settings = view.placement == ViewPlacement::Parent(ParentView::ArtifactSettings);
        let shown = match &self.shows {
            Shows::Editor {
                preview,
                chrome,
                joined,
                view: framed,
            } => match view.placement {
                ViewPlacement::Parent(ParentView::Main) => {
                    self.frame_content(chrome, *joined, framed, docked)
                }
                ViewPlacement::Parent(ParentView::Preview) => {
                    return self.preview_content(**preview);
                }
                ViewPlacement::Host(HostView::Display(display)) => {
                    return self.display_content(display);
                }
                ViewPlacement::Dock => self.tab_content(view.id.0),
                _ => return empty(),
            },
            Shows::Creation(creation) if main => self.creation_dialog(creation),
            Shows::Export(request) if main => self.export_dialog(request),
            Shows::Settings(artifact) if settings => return self.settings_dialog(artifact),
            _ => return empty(),
        };
        self.clear_of_covers(view.id, shown)
    }

    fn fit(&self) -> beui::native::WindowFit {
        state(self.editor).fitted()
    }

    fn window_id(&self, view: ShownView) -> Option<WindowId> {
        match view.placement {
            ViewPlacement::Dock => Some(self.docked.window_id(view.id.0)),
            _ => None,
        }
    }

    fn floated(&self, document: &mut Document, window: WindowId, size: beui::Vec2) -> Report {
        state(self.editor).end_frame(document, window);
        Report {
            shows_through: shows_through(self.editor),
            ..Self::window_report(size, document, window)
        }
    }

    fn before(&self, view: &View, document: &mut Document) {
        self.toolkit.set_scale(crate::PointScale {
            ratio: view.ratio,
            pixels_per_point: view.pixels_per_point(),
        });
        let cover = self.covers.borrow().get(&view.id.view).copied();
        if let Some(cover) = cover.filter(|cover| cover.get_untracked() != view.insets) {
            beui::native::with_reactive_scope(document, || cover.set(view.insets));
        }
        let Shows::Editor {
            preview, chrome, ..
        } = &self.shows
        else {
            steer(document, self.dialog_control.get(), view);
            return take_turn(self.editor, document);
        };
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) => {
                let spec = &view.spec;
                chrome.bar().set(FrameBar {
                    shown: view.chrome_drawn() && (spec.top_bar.shown() || spec.content.is_some()),
                    framed: view.chrome_drawn(),
                    closable: spec.content.is_some(),
                    docked: view.docked,
                });
                take_turn(self.editor, document);
            }
            ViewPlacement::Parent(ParentView::Preview) => take_turn(**preview, document),
            ViewPlacement::Dock => take_turn(self.editor, document),
            _ => {}
        }
    }

    fn after(
        &self,
        view: &View,
        context: &beui::native::Context,
        document: &mut Document,
        window: WindowId,
    ) -> Report {
        let Shows::Editor {
            preview, chrome, ..
        } = &self.shows
        else {
            state(self.editor).end_frame(document, window);
            if self.dialog_control.get().is_some() {
                context.text_input().want_keyboard();
            }
            return Report {
                content: measured(document, context, self.dialog.get(), view.size.x),
                ..Report::default()
            };
        };
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) => {
                let (report, exit) = self.frame_report(chrome, view, context, document, window);
                if exit {
                    self.toolkit.leave_frame();
                }
                Report {
                    loading: self.main_loads.loading(document, window),
                    ..report
                }
            }
            ViewPlacement::Parent(ParentView::Preview) => {
                state(**preview).end_frame(document, window);
                Report {
                    loading: self.preview_loads.loading(document, window),
                    ..Report::default()
                }
            }
            ViewPlacement::Host(_) | ViewPlacement::Dock => {
                state(self.editor).end_frame(document, window);
                Report {
                    loading: self.main_loads.loading(document, window),
                    shows_through: shows_through(self.editor),
                    ..Self::window_report(view.size, document, window)
                }
            }
            ViewPlacement::Anchored | ViewPlacement::Parent(ParentView::ArtifactSettings) => {
                Report::default()
            }
        }
    }
}

#[cfg(test)]
mod tests;
