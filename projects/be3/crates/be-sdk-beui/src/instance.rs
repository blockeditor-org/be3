use beui::reactive::Get;
use beui::reactive::Set;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use be_sdk::{
    Artifact, EditorHost, EditorInstanceId, HostView, Opening, ParentView, View as ShownView,
    ViewHandler, ViewPlacement,
};
use be_sdk_beui_platform_api::{Report, View};
use beui::WindowId;
use beui::native::Document;
use beui::reactive::{NodeId, RenderFn, Scope};
use beui::styled::WindowHandle;

use crate::beui_frame::{self, BeuiFrame, FrameBar, FrameChrome};
use crate::dialog::{AppDialog, DialogControl, SettingsDialog};
use crate::docked::{DockedTabBody, DockedTabs};
use crate::export::{ExportDialog, ExporterSettings, keep_made, missing, named};
use crate::headless::Adopted;
use crate::module::{Module, Shown};
use crate::picking::Pickers;
use crate::{BeuiRoot, Creation, Editor, LiveExt, OpenExport, OwnedEditor};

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
        let core = opening.editor();
        if core.intrinsic_size().is_none() {
            core.set_intrinsic_size(A::intrinsic_size());
        }
        match opening {
            Opening::Editor(core)
            | Opening::Join(core)
            | Opening::Picker(core)
            | Opening::Rename(core) => {
                let (editor, preview, view) = match adopted {
                    None => {
                        let editor = OwnedEditor::of(core);
                        let preview = editor.beside();
                        (editor, preview, None)
                    }
                    Some(Adopted::Editor(editor, view)) => {
                        let preview = editor.beside();
                        (editor, preview, view)
                    }
                    Some(Adopted::Preview(preview)) => (preview.beside(), preview, None),
                };
                editor.set_exporters(Rc::from(A::exporters()));
                let shows = Shows::Editor {
                    preview,
                    chrome: Rc::default(),
                    view: RefCell::new(view),
                };
                Self::show(editor.editor(), Some(editor), shows)
            }
            Opening::Host(core) => {
                let editor = OwnedEditor::of(core);
                editor.set_exporters(Rc::from(A::exporters()));
                run(editor, A::host)
            }
            Opening::Creation(core) => {
                let creation = Creation::new(core);
                creation.makes(A::create_block);
                Self::show(creation.children(), None, Shows::Creation(creation))
            }
            Opening::Artifact(artifact) => {
                let exporter = Self::exporter_of(&artifact);
                let source = OwnedEditor::reading(artifact.editor().clone());
                run(source, |source| keep_made(artifact, source, exporter))
            }
            Opening::ArtifactSettings(artifact) => {
                Self::exporter_of(&artifact);
                let source = OwnedEditor::reading(artifact.editor().clone());
                Self::show(source.editor(), Some(source), Shows::Settings(artifact))
            }
            Opening::Export(core, open) => {
                let source = OwnedEditor::reading(core);
                source.set_exporters(Rc::from(A::exporters()));
                Self::show(source.editor(), Some(source), Shows::Export(open))
            }
        }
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
        let host = editor.host();
        let module = Module::of(&host).expect("an editor belongs to a module");
        let instance = host.instance().expect("an editor is an instance");
        let parts = Parts::<A> {
            host,
            editor,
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
        let showing = Showing {
            module,
            instance,
            _editor: owned,
        };
        (editor, Box::new(showing))
    }
}

/// An editor the app's views show, until it is dropped.
struct Showing {
    module: Rc<Module>,
    instance: EditorInstanceId,
    _editor: Option<OwnedEditor>,
}

impl Drop for Showing {
    fn drop(&mut self) {
        self.module.hide(self.instance);
    }
}

/// An editor nothing shows, and what it does.
struct Running {
    _scope: Rc<Scope>,
    _editor: OwnedEditor,
}

/// Runs `work` on `editor`, which nothing shows, in a scope of its own.
fn run(owned: OwnedEditor, work: impl FnOnce(Editor)) -> (Editor, Box<dyn Any>) {
    let editor = owned.editor();
    let scope = Rc::new(Scope::root());
    let turns = Rc::downgrade(&scope);
    editor.core().on_turn(move || {
        if let Some(scope) = turns.upgrade() {
            // Inside an entry, so the effects woken by what arrived run as it ends, as in a frame.
            scope.run(|| editor.begin_frame());
        }
    });
    scope.run(|| work(editor));
    let running = Running {
        _scope: scope,
        _editor: owned,
    };
    (editor, Box::new(running))
}

struct Parts<A: BeuiRoot> {
    host: EditorHost,
    editor: Editor,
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
        /// A test's own view, in place of `BeuiRoot::View`, for the first window that shows it.
        view: RefCell<Option<crate::headless::View>>,
    },
    Creation(Creation),
    Settings(Artifact),
    /// The Export dialog, of the block the editor reads.
    Export(OpenExport),
}

impl<A: BeuiRoot> Parts<A> {
    /// The dialog `body` shows, in the frame its host gives it.
    fn dialog(&self, body: impl Fn() -> NodeId + 'static) -> RenderFn<WindowHandle, NodeId> {
        let dialog = Rc::clone(&self.dialog);
        let control = Rc::clone(&self.dialog_control);
        let host = self.host.clone();
        let body = Rc::new(body);
        RenderFn::new(move |_: WindowHandle| {
            let (host, control, body) = (host.clone(), Rc::clone(&control), Rc::clone(&body));
            let node = beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::Surface>
                    <AppDialog host control>|| { body() }</AppDialog>
                </beui::styled::Root>
            }
            .child();
            dialog.set(Some(node));
            node
        })
    }

    fn export_dialog(&self, open: &OpenExport) -> RenderFn<WindowHandle, NodeId> {
        let (host, source, open) = (self.host.clone(), self.editor, open.clone());
        let exporter = named(&A::exporters(), &open.request.exporter);
        self.dialog(move || {
            let (host, open, exporter) = (host.clone(), open.clone(), exporter.clone());
            beui::reactive::view! {
                <ExportDialog host source exporter open />
            }
        })
    }

    fn creation_dialog(&self, creation: &Creation) -> RenderFn<WindowHandle, NodeId> {
        let creation = creation.clone();
        self.dialog(move || {
            let creation = creation.clone();
            let children = creation.children();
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
        view: &RefCell<Option<crate::headless::View>>,
        docked: bool,
    ) -> RenderFn<WindowHandle, NodeId> {
        let editor = self.editor;
        let custom = Rc::new(RefCell::new(view.borrow_mut().take()));
        let chrome = Rc::clone(chrome);
        let tabs = Rc::clone(&self.docked);
        let host = self.host.clone();
        let loads = self.main_loads.clone();
        RenderFn::new(move |_: WindowHandle| {
            beui::reactive::provide_context(loads.clone());
            beui::reactive::provide_text_scale(editor.text_scale());
            tabs.provide_slot(&host, editor, chrome.listed(), docked);
            let custom = Rc::clone(&custom);
            let view: Rc<dyn Fn() -> beui::styled::Root> =
                Rc::new(move || match custom.borrow_mut().take() {
                    Some(view) => view(),
                    None => beui::reactive::view! {
                        <A::View editor />
                    },
                });
            let docked = Rc::clone(&tabs);
            beui::reactive::view! {
                <FrameChrome chrome={Rc::clone(&chrome)} editor docked view />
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
            beui::reactive::provide_text_scale(editor.text_scale());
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
            let shown = editor.shown_on_displays();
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
        self.editor.end_frame(document, window);
        self.editor.fit_intrinsic(document, context);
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
    beui::native::with_reactive_scope(document, || editor.begin_frame());
}

/// An editor that took its placer's frame shows the placer's world around its content.
fn shows_through(editor: Editor) -> bool {
    editor.placed_content().current().is_some()
}

fn steer(document: &mut Document, control: Option<DialogControl>, host: &EditorHost, view: &View) {
    let Some(control) = control else {
        return;
    };
    let dismissed = host.take_dismiss_request();
    beui::native::with_reactive_scope(document, || {
        control.frame(view.spec.dialog);
        if dismissed {
            control.dismiss();
        }
    });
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
    fn host(&self) -> &EditorHost {
        &self.host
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
                view: custom,
                ..
            } => match view.placement {
                ViewPlacement::Parent(ParentView::Main) => {
                    self.frame_content(chrome, custom, docked)
                }
                ViewPlacement::Parent(ParentView::Preview) => {
                    return self.preview_content(preview.editor());
                }
                ViewPlacement::Host(HostView::Display(display)) => {
                    return self.display_content(display);
                }
                ViewPlacement::Dock => self.tab_content(view.id.0),
                _ => return empty(),
            },
            Shows::Creation(creation) if main => self.creation_dialog(creation),
            Shows::Export(open) if main => self.export_dialog(open),
            Shows::Settings(artifact) if settings => return self.settings_dialog(artifact),
            _ => return empty(),
        };
        self.clear_of_covers(view.id, shown)
    }

    fn fit(&self) -> beui::native::WindowFit {
        self.editor.fitted()
    }

    fn window_id(&self, view: ShownView) -> Option<WindowId> {
        match view.placement {
            ViewPlacement::Dock => Some(self.docked.window_id(view.id.0)),
            _ => None,
        }
    }

    fn floated(&self, document: &mut Document, window: WindowId, size: beui::Vec2) -> Report {
        self.editor.end_frame(document, window);
        Report {
            shows_through: shows_through(self.editor),
            ..Self::window_report(size, document, window)
        }
    }

    fn before(&self, view: &View, document: &mut Document) {
        let cover = self.covers.borrow().get(&view.id.view).copied();
        if let Some(cover) = cover.filter(|cover| cover.get_untracked() != view.insets) {
            beui::native::with_reactive_scope(document, || cover.set(view.insets));
        }
        let Shows::Editor {
            preview, chrome, ..
        } = &self.shows
        else {
            steer(document, self.dialog_control.get(), &self.host, view);
            return take_turn(self.editor, document);
        };
        self.editor.core().set_scale(crate::PointScale {
            ratio: view.ratio,
            pixels_per_point: view.pixels_per_point(),
        });
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) => {
                let spec = &view.spec;
                chrome.bar().set(FrameBar {
                    shown: view.chrome_drawn() && (spec.top_bar.shown() || spec.content.is_some()),
                    framed: view.chrome_drawn(),
                    closable: spec.content.is_some(),
                    docked: view.docked,
                });
                let picks = self.host.take_menu_picks(be_sdk::ViewId::MAIN);
                if !picks.is_empty() {
                    let menu = chrome.menu();
                    beui::native::with_reactive_scope(document, || {
                        for id in &picks {
                            beui_frame::run_menu_pick(&menu, id);
                        }
                    });
                }
                take_turn(self.editor, document);
            }
            ViewPlacement::Parent(ParentView::Preview) => take_turn(preview.editor(), document),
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
            self.editor.end_frame(document, window);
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
                    self.host.leave_frame();
                }
                Report {
                    loading: self.main_loads.loading(document, window),
                    ..report
                }
            }
            ViewPlacement::Parent(ParentView::Preview) => {
                preview.end_frame(document, window);
                Report {
                    loading: self.preview_loads.loading(document, window),
                    ..Report::default()
                }
            }
            ViewPlacement::Host(_) | ViewPlacement::Dock => {
                self.editor.end_frame(document, window);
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
