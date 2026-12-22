use beui::reactive::Get;
use beui::reactive::Set;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

use be_sdk::{
    Artifact, EditorHost, EditorInstanceId, HostView, Instance, ParentView, View as ShownView,
    ViewPlacement,
};
use be_sdk_beui_platform_api::{Report, View};
use beui::WindowId;
use beui::native::Document;
use beui::reactive::{NodeId, RenderFn};
use beui::styled::WindowHandle;
use uuid::Uuid;

use crate::beui_frame::{self, BeuiFrame, FrameBar, FrameChrome};
use crate::dialog::{AppDialog, DialogControl, SettingsDialog};
use crate::docked::{DockedTabBody, DockedTabs};
use crate::export::{ExportDialog, ExporterSettings};
use crate::module::{Module, Shown};
use crate::picking::Pickers;
use crate::{Artifacts, BeuiRoot, Creation, Editor, OwnedEditor};

pub struct BeuiApp<A: BeuiRoot>(PhantomData<A>);

impl<A: BeuiRoot> be_sdk::App for BeuiApp<A> {
    fn open(host: EditorHost) -> Box<dyn Instance> {
        Box::new(BeuiInstance::<A>::new(host))
    }
}

pub(crate) struct BeuiInstance<A: BeuiRoot> {
    host: EditorHost,
    parts: Rc<Parts<A>>,
    keeps_accessibility: bool,
    shown: Option<(Rc<Module>, EditorInstanceId)>,
    /// A host component's run (`BeuiRoot::host`), kept for as long as it is open.
    hosting: Option<beui::reactive::Scope>,
}

struct Parts<A: BeuiRoot> {
    host: EditorHost,
    dialog: Rc<Cell<Option<beui::NodeId>>>,
    dialog_control: Rc<Cell<Option<DialogControl>>>,
    settings: Rc<Cell<Option<beui::NodeId>>>,
    settings_control: Rc<Cell<Option<DialogControl>>>,
    scale: Rc<Cell<crate::PointScale>>,
    views: RefCell<Views<A>>,
    generation: beui::reactive::OwnedSignal<u64>,
    docked: Rc<DockedTabs>,
    /// What the preview view still waits for (`crate::loading::Loads`).
    preview_loads: crate::loading::Loads,
}

struct Views<A: BeuiRoot> {
    creating: bool,
    chrome: Rc<BeuiFrame>,
    view: Option<crate::headless::View>,
    editor: Option<OwnedEditor>,
    preview: Option<OwnedEditor>,
    creation: Option<Creation>,
    artifacts: Option<Artifacts>,
    /// What the artifact instance keeps made (`connect_artifact`), until it shows a view.
    artifact_run: Option<crate::export::ArtifactRun>,
    /// The Export dialog this instance draws, with an editor reading its block
    /// (`connect_export`).
    exporting: Option<(be_sdk::ExportDialogRequest, OwnedEditor)>,
    root: PhantomData<A>,
}

impl<A: BeuiRoot> Views<A> {
    fn empty() -> Self {
        Self {
            creating: false,
            chrome: Rc::default(),
            editor: None,
            preview: None,
            creation: None,
            artifacts: None,
            artifact_run: None,
            exporting: None,
            view: None,
            root: PhantomData,
        }
    }
}

impl<A: BeuiRoot> Parts<A> {
    fn rebuild(&self) {
        self.generation
            .handle()
            .update(|generation| *generation += 1);
    }

    fn frame_content(&self, docked: bool) -> RenderFn<WindowHandle, NodeId> {
        let mut views = self.views.borrow_mut();
        if let Some((request, source)) = &views.exporting {
            let (request, source) = (request.clone(), source.editor());
            let dialog = Rc::clone(&self.dialog);
            let control = Rc::clone(&self.dialog_control);
            let host = self.host.clone();
            return RenderFn::new(move |_: WindowHandle| {
                let request = request.clone();
                let host = host.clone();
                let control = Rc::clone(&control);
                let exporter = crate::export::named(&A::exporters(), &request.exporter);
                let node = beui::reactive::view! {
                    <beui::styled::Root clear_color=beui::styled::ColorRole::Surface>
                        <AppDialog host={host.clone()} control>|| {
                            let (host, request, exporter) =
                                (host.clone(), request.clone(), exporter.clone());
                            beui::reactive::view! {
                                <ExportDialog host source exporter request />
                            }
                        }</AppDialog>
                    </beui::styled::Root>
                }
                .child();
                dialog.set(Some(node));
                node
            });
        }
        if views.creating {
            let Some(creation) = views.creation.clone() else {
                return empty();
            };
            let dialog = Rc::clone(&self.dialog);
            let control = Rc::clone(&self.dialog_control);
            let host = self.host.clone();
            return RenderFn::new(move |_: WindowHandle| {
                let creation = creation.clone();
                let host = host.clone();
                let control = Rc::clone(&control);
                let node = beui::reactive::view! {
                    <beui::styled::Root clear_color=beui::styled::ColorRole::Surface>
                        <AppDialog host control>|| {
                            let creation = creation.clone();
                            let children = creation.children();
                            beui::reactive::view! {
                                <beui::styled::Layers>
                                    <A::Creation creation />
                                    <Pickers editor=children />
                                </beui::styled::Layers>
                            }
                        }</AppDialog>
                    </beui::styled::Root>
                }
                .child();
                dialog.set(Some(node));
                node
            });
        }
        let Some(editor) = views.editor.as_deref().copied() else {
            return empty();
        };
        let custom = Rc::new(RefCell::new(views.view.take()));
        let chrome = Rc::clone(&views.chrome);
        let tabs = Rc::clone(&self.docked);
        let host = self.host.clone();
        RenderFn::new(move |_: WindowHandle| {
            let link = tabs.link(host.clone(), editor, chrome.listed(), docked);
            tabs.provide_slot(link, docked, &host, editor);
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

    fn preview_content(&self) -> RenderFn<WindowHandle, NodeId> {
        let Some(editor) = self.views.borrow().preview.as_deref().copied() else {
            return empty();
        };
        let loads = self.preview_loads.clone();
        RenderFn::new(move |_: WindowHandle| {
            beui::reactive::provide_context(loads.clone());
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
        let Some(editor) = self.views.borrow().editor.as_deref().copied() else {
            return empty();
        };
        RenderFn::new(move |_: WindowHandle| {
            beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::None>
                    <A::Display editor display />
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
            scrims: document.overlay_scrims(window),
            drawing: document.drawing_rects(window),
            claims: document
                .press_claims(window)
                .into_iter()
                .map(|(modifiers, rect)| be_sdk::Claim { modifiers, rect })
                .collect(),
            work_area: document.work_area(window),
            fitted: document.fitted_window_size(window),
            shows_through: false,
            loading: false,
        }
    }

    fn settings_content(&self) -> RenderFn<WindowHandle, NodeId> {
        let Some(artifacts) = self.views.borrow().artifacts.clone() else {
            return empty();
        };
        let settings = Rc::clone(&self.settings);
        let control = Rc::clone(&self.settings_control);
        let host = self.host.clone();
        RenderFn::new(move |_: WindowHandle| {
            let artifacts = artifacts.clone();
            let host = host.clone();
            let control = Rc::clone(&control);
            let node = beui::reactive::view! {
                <beui::styled::Root clear_color=beui::styled::ColorRole::Surface>
                    <AppDialog host control>|| {
                        let outer = artifacts.clone();
                        let inner = artifacts.clone();
                        beui::reactive::view! {
                            <SettingsDialog artifacts={outer}>|| {
                                let artifacts = inner.clone();
                                let settings = artifacts.settings();
                                let value = beui::reactive::create_memo(move || settings.get());
                                let edit = beui::reactive::Callback::new(move |data: Vec<u8>| {
                                    artifacts.edit_settings(data);
                                });
                                match crate::export::named(&A::exporters(), inner.exporter()) {
                                    Some(exporter) => beui::reactive::view! {
                                        <ExporterSettings exporter value edit />
                                    },
                                    None => beui::reactive::view! {
                                        <beui::styled::Text style=beui::styled::TextStyle::CAPTION>
                                            "This editor no longer makes this artifact."
                                        </beui::styled::Text>
                                    },
                                }
                            }</SettingsDialog>
                        }
                    }</AppDialog>
                </beui::styled::Root>
            }
            .child();
            settings.set(Some(node));
            node
        })
    }

    fn frame_report(
        &self,
        view: &View,
        context: &beui::native::Context,
        document: &mut Document,
        window: WindowId,
    ) -> (Report, bool) {
        let views = self.views.borrow();
        let editor = views.editor.as_deref().copied();
        if let Some(editor) = &editor {
            editor.end_frame(document, window);
            editor.fit_intrinsic(document, context);
        }
        let fitted = document.fitted_window_size(window);
        let rect = beui::Rect::from_min_size(beui::Pos2::ZERO, fitted.unwrap_or(view.size));
        let report = Report {
            content: views
                .chrome
                .content()
                .and_then(|content| document.node_rect(content)),
            painted: vec![rect],
            floating: document.overlay_rects(window),
            floating_painted: document.overlay_painted_rects(window),
            marks: document.mark_rects(window),
            marks_painted: document.mark_painted_rects(window),
            scrims: document.overlay_scrims(window),
            drawing: document.drawing_rects(window),
            claims: document
                .press_claims(window)
                .into_iter()
                .map(|(modifiers, rect)| be_sdk::Claim { modifiers, rect })
                .collect(),
            work_area: document.work_area(window),
            fitted,
            shows_through: shows_through(editor.as_ref()),
            loading: false,
        };
        (report, views.chrome.exit().take())
    }
}

/// An editor that took its placer's frame shows the placer's world around its content.
fn shows_through(editor: Option<&crate::Editor>) -> bool {
    editor.is_some_and(|editor| editor.placed_content().get_untracked().is_some())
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
    fn host(&self) -> EditorHost {
        self.host.clone()
    }

    fn generation(&self) -> u64 {
        self.generation.get()
    }

    fn docked_key(&self, docked: bool) -> bool {
        self.docked.key(docked)
    }

    fn content(&self, view: ShownView, docked: bool) -> RenderFn<WindowHandle, NodeId> {
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) => self.frame_content(docked),
            ViewPlacement::Parent(ParentView::Preview) => self.preview_content(),
            ViewPlacement::Parent(ParentView::ArtifactSettings) => self.settings_content(),
            ViewPlacement::Host(HostView::Display(display)) => self.display_content(display),
            ViewPlacement::Dock => self.tab_content(view.id.0),
            ViewPlacement::Host(HostView::Window) | ViewPlacement::Anchored => empty(),
        }
    }

    fn fit(&self) -> beui::native::WindowFit {
        let views = self.views.borrow();
        let Some(editor) = views.editor.as_deref() else {
            return beui::native::WindowFit::Content;
        };
        match (editor.fitted_node(), editor.intrinsic_size()) {
            (Some(node), _) => beui::native::WindowFit::Node(node),
            (None, Some(size)) => beui::native::WindowFit::Size(size),
            (None, None) => beui::native::WindowFit::Content,
        }
    }

    fn window_id(&self, view: ShownView) -> Option<WindowId> {
        match view.placement {
            ViewPlacement::Dock => Some(self.docked.window_id(view.id.0)),
            _ => None,
        }
    }

    fn floated(&self, document: &mut Document, window: WindowId, size: beui::Vec2) -> Report {
        let editor = self.views.borrow().editor.as_deref().copied();
        if let Some(editor) = &editor {
            editor.end_frame(document, window);
        }
        Report {
            shows_through: shows_through(editor.as_ref()),
            ..Self::window_report(size, document, window)
        }
    }

    fn before(&self, view: &View, context: &beui::native::Context, document: &mut Document) {
        self.scale.set(crate::PointScale {
            ratio: view.ratio,
            pixels_per_point: context.pixels_per_point(),
        });
        let views = self.views.borrow();
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) if views.exporting.is_some() => {
                steer(document, self.dialog_control.get(), &self.host, view);
                if let Some((_, source)) = &views.exporting {
                    source.begin_frame();
                }
            }
            ViewPlacement::Parent(ParentView::Main) if views.creating => {
                steer(document, self.dialog_control.get(), &self.host, view);
                if let Some(creation) = &views.creation {
                    creation.begin_frame();
                }
            }
            ViewPlacement::Parent(ParentView::Main) => {
                let spec = &view.spec;
                views.chrome.bar().set(FrameBar {
                    shown: view.chrome_drawn() && (spec.top_bar.shown() || spec.content.is_some()),
                    framed: view.chrome_drawn(),
                    closable: spec.content.is_some(),
                    on_phone: spec.phone,
                    docked: view.docked,
                });
                let picks = self.host.take_menu_picks(be_sdk::ViewId::MAIN);
                if !picks.is_empty() {
                    let menu = views.chrome.menu();
                    beui::native::with_reactive_scope(document, || {
                        for id in &picks {
                            beui_frame::run_menu_pick(&menu, id);
                        }
                    });
                }
                if let Some(editor) = views.editor.as_deref() {
                    editor.begin_frame();
                }
            }
            ViewPlacement::Parent(ParentView::Preview) => {
                if let Some(editor) = views.preview.as_deref() {
                    editor.begin_frame();
                }
            }
            ViewPlacement::Dock => {
                // A joined editor may show no main view: the dock tab view holding its content,
                // the one given a frame (with its chrome), carries the phone flag.
                let phone = view.spec.phone;
                if view.chrome_drawn()
                    && views.chrome.bar().with_untracked(|bar| bar.on_phone) != phone
                {
                    views.chrome.bar().update(|bar| bar.on_phone = phone);
                }
                if let Some(editor) = views.editor.as_deref() {
                    editor.begin_frame();
                }
            }
            ViewPlacement::Host(_) | ViewPlacement::Anchored => {}
            ViewPlacement::Parent(ParentView::ArtifactSettings) => {
                if let (Some(artifacts), Some(settings)) =
                    (views.artifacts.as_ref(), self.host.settings_draft())
                {
                    beui::native::with_reactive_scope(document, || {
                        artifacts.receive_settings(&settings.saved, &settings.draft);
                    });
                }
                steer(document, self.settings_control.get(), &self.host, view);
            }
        }
    }

    fn after(
        &self,
        view: &View,
        context: &beui::native::Context,
        document: &mut Document,
        window: WindowId,
    ) -> Report {
        let creating = self.views.borrow().creating;
        let exporting = self.views.borrow().exporting.is_some();
        match view.placement {
            ViewPlacement::Parent(ParentView::Main) if creating || exporting => {
                if let Some(creation) = &self.views.borrow().creation {
                    creation.children().end_frame(document, window);
                }
                if let Some((_, source)) = &self.views.borrow().exporting {
                    source.end_frame(document, window);
                }
                if self.dialog_control.get().is_some() {
                    context.want_keyboard();
                }
                Report {
                    content: measured(document, context, self.dialog.get(), view.size.x),
                    ..Report::default()
                }
            }
            ViewPlacement::Parent(ParentView::Main) => {
                let (report, exit) = self.frame_report(view, context, document, window);
                if exit {
                    self.host.leave_frame();
                }
                report
            }
            ViewPlacement::Parent(ParentView::Preview) => {
                if let Some(editor) = self.views.borrow().preview.as_deref() {
                    editor.end_frame(document, window);
                }
                Report {
                    loading: self.preview_loads.loading(),
                    ..Report::default()
                }
            }
            ViewPlacement::Anchored => Report::default(),
            ViewPlacement::Host(_) | ViewPlacement::Dock => {
                let editor = self.views.borrow().editor.as_deref().copied();
                if let Some(editor) = &editor {
                    editor.end_frame(document, window);
                }
                Report {
                    shows_through: shows_through(editor.as_ref()),
                    ..Self::window_report(view.size, document, window)
                }
            }
            ViewPlacement::Parent(ParentView::ArtifactSettings) => {
                if let Some(artifacts) = self.views.borrow().artifacts.as_ref() {
                    let draft = artifacts
                        .take_settings_edit()
                        .unwrap_or_else(|| artifacts.settings().get_untracked());
                    self.host.set_settings_draft(draft);
                }
                context.want_keyboard();
                Report {
                    content: measured(document, context, self.settings.get(), view.size.x),
                    ..Report::default()
                }
            }
        }
    }
}

impl<A: BeuiRoot> BeuiInstance<A> {
    pub(crate) fn adopting(adopted: crate::headless::Adopted) -> Self {
        let mut instance = Self::new(adopted.host());
        instance.keeps_accessibility = true;
        {
            let mut views = instance.parts.views.borrow_mut();
            match adopted {
                crate::headless::Adopted::Editor(editor, view) => {
                    views.editor = Some(editor);
                    views.view = view;
                }
                crate::headless::Adopted::Preview(editor) => views.preview = Some(editor),
                crate::headless::Adopted::Creation(creation) => views.creation = Some(creation),
                crate::headless::Adopted::Artifacts(artifacts) => {
                    views.artifacts = Some(artifacts);
                }
            }
        }
        instance
    }

    pub(crate) fn editor(&self) -> Option<Editor> {
        self.parts.views.borrow().editor.as_deref().copied()
    }

    fn new(host: EditorHost) -> Self {
        Self {
            parts: Rc::new(Parts {
                host: host.clone(),
                dialog: Rc::default(),
                dialog_control: Rc::default(),
                settings: Rc::default(),
                settings_control: Rc::default(),
                scale: Rc::default(),
                views: RefCell::new(Views::empty()),
                generation: beui::reactive::OwnedSignal::new(0),
                docked: Rc::default(),
                preview_loads: crate::loading::Loads::default(),
            }),
            host,
            keeps_accessibility: false,
            shown: None,
            hosting: None,
        }
    }
}

impl<A: BeuiRoot> Drop for BeuiInstance<A> {
    fn drop(&mut self) {
        if let Some((module, instance)) = self.shown.take() {
            module.hide(instance);
        }
    }
}

impl<A: BeuiRoot> Instance for BeuiInstance<A> {
    fn connect(&mut self, block_id: Uuid) {
        let mut views = self.parts.views.borrow_mut();
        let fresh = |editor: &Option<OwnedEditor>| {
            editor
                .as_ref()
                .is_none_or(|editor| editor.block_id() != block_id)
        };
        let contents = [&views.editor, &views.preview]
            .into_iter()
            .flatten()
            .find(|editor| editor.block_id() == block_id)
            .map(OwnedEditor::contents)
            .unwrap_or_default();
        let scaled = |host: EditorHost| {
            OwnedEditor::scaled(
                host,
                block_id,
                Rc::clone(&self.parts.scale),
                Rc::clone(&contents),
            )
        };
        let mut rebuilt = false;
        if fresh(&views.editor) {
            views.editor = Some(scaled(self.host.clone()));
            views.view = None;
            views.chrome = Rc::default();
            rebuilt = true;
        }
        if fresh(&views.preview) {
            views.preview = Some(scaled(self.host.clone()));
            rebuilt = true;
        }
        if let Some(editor) = &views.editor {
            editor.set_exporters(Rc::from(A::exporters()));
        }
        drop(views);
        if rebuilt {
            self.parts.rebuild();
        }
    }

    fn connect_host(&mut self, block_id: Uuid) {
        self.connect(block_id);
        let Some(editor) = self.parts.views.borrow().editor.as_deref().copied() else {
            return;
        };
        let scope = beui::reactive::Scope::root();
        scope.run(|| A::host(editor));
        self.hosting = Some(scope);
    }

    fn pass(&mut self) {
        if let Some(run) = &self.parts.views.borrow().artifact_run {
            run.pass();
        }
        let Some(scope) = &self.hosting else {
            return;
        };
        let Some(editor) = self.parts.views.borrow().editor.as_deref().copied() else {
            return;
        };
        // Inside an entry, so the effects woken by what arrived run as it ends, as in a frame.
        scope.run(|| editor.begin_frame());
    }

    fn connect_creation(&mut self, template: String) {
        let mut views = self.parts.views.borrow_mut();
        views.creating = true;
        let creation = views
            .creation
            .take()
            .unwrap_or_else(|| Creation::for_template(self.host.clone(), template));
        views.creation = Some(creation);
        drop(views);
        self.parts.rebuild();
    }

    fn create_block(&mut self) -> Result<Uuid, String> {
        let views = self.parts.views.borrow();
        let creation = views
            .creation
            .as_ref()
            .ok_or("this editor is not creating a block")?;
        A::create_block(creation)
    }

    fn connect_artifact(&mut self, artifact: Artifact, data: &[u8]) {
        let mut views = self.parts.views.borrow_mut();
        let artifacts = match views.artifacts.take() {
            Some(artifacts) if *artifacts.artifact() == artifact => artifacts,
            _ => Artifacts::new(self.host.clone(), artifact),
        };
        let exporter = crate::export::named(&A::exporters(), artifacts.exporter());
        views.artifact_run = Some(crate::export::ArtifactRun::start(
            &artifacts, exporter, data,
        ));
        views.artifacts = Some(artifacts);
    }

    fn connect_export(&mut self, export: be_sdk::ExportDialogRequest) {
        let mut views = self.parts.views.borrow_mut();
        let source = OwnedEditor::reading(self.host.clone(), export.source);
        source.set_exporters(Rc::from(A::exporters()));
        views.exporting = Some((export, source));
        drop(views);
        self.parts.rebuild();
    }

    fn describe_artifact(&mut self, data: &[u8]) -> Result<String, String> {
        let views = self.parts.views.borrow();
        let artifacts = views
            .artifacts
            .as_ref()
            .ok_or("this instance makes no artifact")?;
        match crate::export::named(&A::exporters(), artifacts.exporter()) {
            Some(exporter) => exporter.describe(data),
            None => Err(format!(
                "This editor has no exporter named \"{}\".",
                artifacts.exporter()
            )),
        }
    }

    fn regenerate_artifact(&mut self, data: &[u8]) {
        if let Some(artifacts) = &self.parts.views.borrow().artifacts {
            artifacts.regenerate(data);
        }
    }

    fn artifact_failure(&mut self) -> Option<String> {
        self.parts
            .views
            .borrow()
            .artifact_run
            .as_ref()
            .and_then(crate::export::ArtifactRun::failure)
    }

    fn poll_artifact(&mut self) -> Option<Result<(), String>> {
        self.parts.views.borrow().artifacts.as_ref()?.poll()
    }

    fn intrinsic_size(&mut self) -> Option<beui::Vec2> {
        let views = self.parts.views.borrow();
        views
            .editor
            .as_deref()
            .and_then(Editor::intrinsic_size)
            .or_else(|| views.preview.as_deref().and_then(Editor::intrinsic_size))
            .or_else(A::intrinsic_size)
    }

    fn resized(&mut self, size: beui::Vec2) {
        if let Some(editor) = &self.parts.views.borrow().editor {
            editor.report_resize(size);
        }
    }

    fn presence_visible(&mut self, visible: bool) {
        if let Some(editor) = &self.parts.views.borrow().editor {
            editor.report_presence_visible(visible);
        }
    }

    fn open_view(&mut self, _view: ShownView) {
        // An artifact instance with a view shows the settings, for a draft of them: the one with
        // none keeps the artifact made, and two would each undo what the other made.
        self.parts.views.borrow_mut().artifact_run = None;
        if self.shown.is_some() {
            return;
        }
        let (Some(module), Some(instance)) = (Module::of(&self.host), self.host.instance()) else {
            return;
        };
        let parts: Rc<dyn Shown> = self.parts.clone();
        module.show(instance, parts, &self.host, self.keeps_accessibility);
        self.shown = Some((module, instance));
    }
}

#[cfg(test)]
mod tests;
