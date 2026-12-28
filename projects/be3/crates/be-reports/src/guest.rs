//! The root itself, built for the apps' platform alone: one beui document filling its window.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    future::Future,
    rc::Rc,
    time::Duration,
};

use be_lib_geometry::{Pos2, vec2};
use be_lib_layers::{LayerId, LayerList, WindowLayers};
use be_sdk_api::accessibility::{ActionRequest, Description};
use be_sdk_beui_root::{BeuiRoot, BeuiSurface};
use be_sdk_root::{Acted, Delivery, Embedding};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::{
    OpError,
    guest::{Executor, LocalFuture, spawn},
};
use be_wasm_root_api::{
    AskedOfWindow, FrameDone, FrameRequest, ImeShown, Reporting, SavedReports, frames,
    host::guest as host,
    input::{self, FileDrag},
    paintings,
    reports::guest as reports,
};
use beui::{
    Image, Sides,
    native::painting::ScreenPaintings,
    reactive::*,
    styled::{Root as Window, Theme},
};

mod view;
use view::Reports;

/// The one surface it draws, which fills its window.
const SURFACE: u32 = 0;
/// The layer the keys nobody takes go to, which shows nothing.
const ROOT_LAYER: LayerId = LayerId(0);
const LAYER: LayerId = LayerId(1);

#[derive(Clone)]
struct Root(Rc<State>);

struct State {
    waker: Waker,
    embedding: RefCell<Embedding>,
    /// Its document, once its first frame made it.
    document: RefCell<Option<Document>>,
    /// The accessibility tree its host holds of its window.
    tree: RefCell<be_sdk_api::SentTree>,
    ime: RefCell<Option<ImeShown>>,
    utc_offset: Cell<i32>,
}

struct Document {
    beui: BeuiRoot,
    surface: BeuiSurface,
    shown: Shown,
}

/// What the document shows.
#[derive(Clone, Copy)]
struct Shown {
    reporting: Signal<Reporting>,
    /// Seconds east of UTC.
    utc_offset: Signal<i32>,
    /// The pictures that came so far, by their reports.
    pictures: Signal<HashMap<u64, Image>>,
    save: Signal<Save>,
}

/// How far saving reports went.
#[derive(Clone, Debug, Default, PartialEq)]
enum Save {
    #[default]
    None,
    Asked,
    Done {
        reports: Vec<u64>,
        saved: SavedReports,
    },
    Failed(String),
}

impl Root {
    fn new(waker: Waker) -> Self {
        Self(Rc::new(State {
            waker,
            embedding: RefCell::new(Embedding::new(ROOT_LAYER)),
            document: RefCell::default(),
            tree: RefCell::default(),
            ime: RefCell::default(),
            utc_offset: Cell::default(),
        }))
    }

    /// Makes its document at its first frame, and starts hearing what to show.
    async fn start(&self, request: &FrameRequest) -> Result<(), String> {
        if self.0.document.borrow().is_some() {
            return Ok(());
        }
        let fonts = host::fonts()
            .await
            .map_err(|error| format!("the host gave no fonts: {error:?}"))?;
        let draws = host::draws().await.unwrap_or(true);
        let beui = BeuiRoot::new(
            &fonts,
            draws,
            Duration::from_nanos(request.time),
            Duration::from_nanos(request.wall_clock),
        )?;
        let delivers = host::paste_shortcut().await.unwrap_or(false);
        beui.set_paste_shortcut(delivers);
        self.0.embedding.borrow_mut().set_paste_shortcut(delivers);
        // What it shows first is there for its first frame.
        let first = reports::reporting(0)
            .await
            .map_err(|error| format!("the host has no reports: {error:?}"))?;
        let seen = first.generation;
        be_sdk_root::settings::go_by_kept(&first.kept);
        beui.set_preferences(be_sdk_root::settings::preferences(&request.preferences));
        let made = Rc::<Cell<Option<Shown>>>::default();
        let makes = Rc::clone(&made);
        let waker = self.0.waker.clone();
        let root = self.clone();
        let surface = BeuiSurface::new(
            &beui,
            SURFACE,
            (1, 1),
            1.0,
            move || waker.wake(),
            move || {
                let shown = Shown {
                    reporting: create_signal(first.clone()),
                    utc_offset: create_signal(0),
                    pictures: create_signal(HashMap::default()),
                    save: create_signal(Save::None),
                };
                makes.set(Some(shown));
                let pictures = root.clone();
                let saves = root.clone();
                view! {
                    <Window>
                        <Reports
                            shown
                            on_pictured={move |report: u64| spawn(pictures.clone().picture(report))}
                            on_save={move |reports: Vec<u64>| spawn(saves.clone().save(reports))}
                        />
                    </Window>
                }
            },
        )?;
        let shown = made.take().expect("the document was built");
        *self.0.document.borrow_mut() = Some(Document {
            beui,
            surface,
            shown,
        });
        spawn(self.clone().hear(seen));
        Ok(())
    }

    /// Runs `change` in the document.
    fn enter(&self, change: impl FnOnce(Shown)) {
        if let Some(Document { surface, shown, .. }) = &mut *self.0.document.borrow_mut() {
            let shown = *shown;
            surface.enter(|| change(shown));
        }
    }

    /// Hears each change of what to show, for its life.
    async fn hear(self, mut seen: u64) {
        while let Ok(reporting) = reports::reporting(seen).await {
            seen = reporting.generation;
            be_sdk_root::settings::go_by_kept(&reporting.kept);
            // Its next frame draws in them, whether or not the document shows anything else.
            self.0.waker.wake_by_ref();
            self.enter(|shown| shown.reporting.set(reporting));
        }
    }

    async fn picture(self, report: u64) {
        if let Ok(Some(picture)) = reports::picture(report).await {
            let image = Image::from_rgba(picture.width, picture.height, picture.pixels);
            self.enter(|shown| {
                shown.pictures.update(|pictures| {
                    pictures.insert(report, image);
                });
            });
        }
    }

    async fn save(self, reports: Vec<u64>) {
        self.enter(|shown| shown.save.set(Save::Asked));
        let save = match reports::save(reports.clone()).await {
            Ok(Ok(None)) => Save::None,
            Ok(Ok(Some(saved))) => Save::Done { reports, saved },
            Ok(Err(why)) => Save::Failed(why),
            Err(_) => Save::Failed("The app could not be asked.".to_owned()),
        };
        self.enter(|shown| shown.save.set(save));
    }

    fn heard(&self, told: &[Delivery]) {
        if let Some(document) = &mut *self.0.document.borrow_mut() {
            document.surface.input(told);
        }
    }

    async fn frame(&self, request: FrameRequest) -> Result<FrameDone, String> {
        self.start(&request).await?;
        let mut document = self.0.document.borrow_mut();
        let Document {
            beui,
            surface,
            shown,
        } = document.as_mut().expect("it started");
        beui.set_clock(
            Duration::from_nanos(request.time),
            Duration::from_nanos(request.wall_clock),
        );
        let shown = *shown;
        let preferences = be_sdk_root::settings::preferences(&request.preferences);
        let offset = request.utc_offset;
        if beui.set_preferences(preferences) || self.0.utc_offset.replace(offset) != offset {
            surface.enter(|| shown.utc_offset.set(offset));
        }
        let window = &request.windows[0];
        let raster = window.size.pixels_per_point;
        let pixels = |points: f32| (points * raster).round().max(1.0) as u32;
        let size = (pixels(window.size.width), pixels(window.size.height));
        if surface.size() != (size, raster) {
            surface.resize(size, raster);
        }
        let safe_area = &window.safe_area;
        surface.set_safe_area(Sides::new(
            safe_area.left,
            safe_area.top,
            safe_area.right,
            safe_area.bottom,
        ));
        surface.frame();

        let mut embedding = self.0.embedding.borrow_mut();
        surface.input(&embedding.own_surfaces(vec![surface.told()]));
        let drawn = embedding.drew(LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers: vec![surface.layer(LAYER, Pos2::ZERO)],
            }],
        });
        surface.input(&drawn.own);
        embedding.own_described(surface.take_descriptions());
        let size = vec2(window.size.width, window.size.height);
        let accessibility = self
            .0
            .tree
            .borrow_mut()
            .describe(embedding.describe(None, size))
            .map(|described| be_wasm_ops::encode(&Description::from(described)));
        let area = embedding
            .focused(None)
            .and_then(|focused| surface.ime(focused));
        let ime = match area {
            Some(area) => ImeShown::At(area.encode()),
            None => ImeShown::Hidden,
        };
        let unchanged = self.0.ime.replace(Some(ime.clone())).as_ref() == Some(&ime);
        let requests = embedding.requests(None, |_| Some(surface.requests().clone()));
        Ok(FrameDone {
            layers: drawn.layers,
            next: surface
                .next()
                .map(|at| u64::try_from(at.as_nanos()).unwrap_or(u64::MAX)),
            owes: Vec::new(),
            windows: vec![AskedOfWindow {
                background: Some(Theme::of(preferences.theme).background.to_array()),
                ime: match unchanged {
                    true => ImeShown::Unchanged,
                    false => ime,
                },
                pastes: surface.requests().pastes.clone(),
                every_sample: requests.every_sample,
                cursor: requests.cursor.name().to_owned(),
                handles_back: embedding.handles_back(None),
                masked: requests.masked,
                accessibility,
                ..AskedOfWindow::nothing(None)
            }],
            host_input: Vec::new(),
            apps_in_use: None,
            window_requests: Vec::new(),
            locked: false,
            // The strip alone is nothing to see, beside a root that has nothing yet.
            shows: match shown.reporting.with_untracked(|reporting| reporting.open) {
                true => be_wasm_root_api::Shows::Opened,
                false => be_wasm_root_api::Shows::Nothing,
            },
            unsaved: false,
            went_without: false,
            rounds: 0,
        })
    }
}

impl frames::exports::Guest for Root {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let root = self.clone();
        Box::pin(async move {
            root.frame(request)
                .await
                .expect("its host gives it fonts, reports and a device to draw on")
        })
    }
}

impl input::exports::Guest for Root {
    fn deliver(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let routed = self
            .0
            .embedding
            .borrow_mut()
            .input(window, scale, &events)
            .expect("its host hands it input");
        self.heard(&routed.own);
        Box::pin(async {})
    }

    fn act(&self, window: Option<u64>, request: Vec<u8>) -> LocalFuture<()> {
        if let Some(request) = be_wasm_ops::decode::<ActionRequest>(&request) {
            let acted = self.0.embedding.borrow_mut().act(window, request.into());
            if let Acted::Own(_, request, told) = acted {
                self.heard(&told);
                if let Some(document) = &mut *self.0.document.borrow_mut() {
                    document.surface.act(request);
                }
            }
        }
        Box::pin(async {})
    }

    /// Its host hands it no files.
    fn drag_files(&self, _window: Option<u64>, _drag: FileDrag) -> LocalFuture<()> {
        Box::pin(async {})
    }
}

impl paintings::exports::Guest for Root {
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        let document = self.0.document.borrow();
        let painted = ScreenPaintings {
            screens: document
                .as_ref()
                .map(|document| document.surface.paintings())
                .unwrap_or_default(),
            overflows: Vec::new(),
        };
        Box::pin(async move { painted.encode() })
    }

    fn hit(&self, _window: Option<u64>, _x: f32, _y: f32) -> LocalFuture<Option<u64>> {
        Box::pin(async { Some(LAYER.0) })
    }

    fn window(&self) -> LocalFuture<Option<paintings::WholeWindow>> {
        Box::pin(async { None })
    }
}

/// Asks the host something it answers at once: one that cannot hear it has stopped.
fn tell(said: impl Future<Output = Result<(), OpError>> + 'static) {
    spawn(async move {
        let _ = said.await;
    });
}

pub struct Shows {
    executor: Executor,
}

impl Guest for Shows {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            executor: be_wasm_root_api::executor(Root::new(waker), |_, _, _| None),
        })
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        be_wasm_gpu_guest::poll();
        self.executor.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Shows);
