//! Exporting (projects/be3/guides/apps/editor.md, "Exporting"): an editor declares exporters, each making a
//! block of some type from its block and settings. One Export dialog runs any of them, to a
//! file, the clipboard or the workspace, where the block it makes is an artifact that the
//! exporter makes again whenever its source changes.

use be_lib_window_system::clip::Clip;
use std::cell::RefCell;
use std::rc::Rc;

use be_block_content::{BlockContent, LiveEdit};
use be_wasm_schema::{Decode, Encode};
use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::placer::Placer;
use crate::toolkit::Toolkit;
use crate::{
    Artifact, BlockParent, BlockQuery, Editor, ExportRequest, FileSave, LiveExt, NewBlock,
    OpenRequest, Regenerate, SavedFile, Task,
};
use be_block_content::BlockMetadata;

/// What an exporter made: the content of a block of its type, and what to call it. A file the
/// content becomes is named after `name` too, unless its type names it.
pub struct Made<C> {
    pub content: C,
    pub name: String,
    /// Each time the exporter makes its artifact again, the artifact is renamed `name`.
    pub renames: bool,
}

impl<C> Made<C> {
    pub fn named(content: C, name: impl Into<String>) -> Self {
        Self {
            content,
            name: name.into(),
            renames: false,
        }
    }
}

/// The settings an exporter's settings component edits: a copy, kept by whatever shows it
/// (the Export dialog, an artifact's settings dialog) until the person applies it.
pub struct ExportSettings<S: 'static> {
    value: Memo<S>,
    edit: Callback<S>,
}

impl<S: 'static> Clone for ExportSettings<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: 'static> Copy for ExportSettings<S> {}

impl<S: Clone + PartialEq + 'static> ExportSettings<S> {
    pub fn value(&self) -> Memo<S> {
        self.value
    }

    pub fn set(&self, settings: S) {
        self.edit.call(settings);
    }

    pub fn update(&self, change: impl FnOnce(&mut S)) {
        let mut settings = self.value.get_untracked();
        change(&mut settings);
        self.set(settings);
    }
}

/// What an exporter makes from its settings, once prepared on a source (`ExporterOf::new`).
pub type Maker<C, S> = Rc<dyn Fn(&S) -> Ready<Made<C>>>;

type Prepare<C, S> = Rc<dyn Fn(Editor) -> Maker<C, S>>;

type Note<S> = Rc<dyn Fn(&S) -> Option<String>>;

type Prepared<S> = Rc<dyn Fn(Editor) -> Note<S>>;

/// An exporter as its editor writes it: `C` is what it makes, `S` its settings, which it keeps
/// as JSON. Hand it to `BeuiRoot::exporters` with `.into()`.
pub struct ExporterOf<C, S: 'static> {
    name: &'static str,
    prepare: Prepare<C, S>,
    // The exporter's optional settings view, built from its settings handle.
    #[allow(clippy::type_complexity)]
    settings: Option<Rc<dyn Fn(ExportSettings<S>) -> Build<NodeId>>>,
    note: Option<Prepared<S>>,
    describe: Rc<dyn Fn(&S) -> String>,
    initial: Rc<dyn Fn(Editor) -> S>,
}

impl<C, S> ExporterOf<C, S>
where
    C: BlockContent + LiveEdit + Clone + Default + 'static,
    S: Encode + for<'de> Decode<'de> + Default + Clone + PartialEq + 'static,
{
    /// The exporter its manifest declares as `name`. `prepare` runs once on each source it
    /// exports, given an editor reading it as an editor reads its own block
    /// (`Editor::content`), in a scope that lasts as long as the export: whatever state it reads the
    /// source through, it makes there. What it returns makes the content from the settings,
    /// tracked: it runs again as what it read changes, and is `Loading` until all of it arrived.
    pub fn new<M>(name: &'static str, prepare: impl Fn(Editor) -> M + 'static) -> Self
    where
        M: Fn(&S) -> Ready<Made<C>> + 'static,
    {
        Self {
            name,
            prepare: Rc::new(move |editor| Rc::new(prepare(editor)) as Maker<C, S>),
            settings: None,
            note: None,
            describe: Rc::new(|_| String::new()),
            initial: Rc::new(|_| S::default()),
        }
    }

    /// What edits its settings, inside whichever dialog shows them:
    /// `|settings| Build::new(move || view! { .. })`.
    pub fn settings(
        mut self,
        component: impl Fn(ExportSettings<S>) -> Build<NodeId> + 'static,
    ) -> Self {
        self.settings = Some(Rc::new(component));
        self
    }

    /// What the Export dialog says of an export of the source with its settings, if there is
    /// something the person would not expect of it: what it leaves out, say. Prepared on the source
    /// as in `new`, and what that returns is tracked.
    pub fn note<N>(mut self, prepare: impl Fn(Editor) -> N + 'static) -> Self
    where
        N: Fn(&S) -> Option<String> + 'static,
    {
        self.note = Some(Rc::new(move |editor| Rc::new(prepare(editor)) as Note<S>));
        self
    }

    /// What an artifact's settings bar says it is made with.
    pub fn describe(mut self, describe: impl Fn(&S) -> String + 'static) -> Self {
        self.describe = Rc::new(describe);
        self
    }

    /// The settings an export started from the open editor (`editor.export.<name>`) starts
    /// from: what is selected, say. An export started elsewhere starts from the default.
    pub fn initial(mut self, initial: impl Fn(Editor) -> S + 'static) -> Self {
        self.initial = Rc::new(initial);
        self
    }

    /// Makes what it makes from `source` with `settings` once, calling `done` when it is made
    /// (or could not be). The scope returned runs it: keep it until `done` is called.
    pub fn once(
        &self,
        source: Editor,
        settings: S,
        done: impl FnOnce(Result<Made<C>, String>) + 'static,
    ) -> Scope {
        let scope = Scope::root();
        let prepare = Rc::clone(&self.prepare);
        scope.run(move || {
            let make = prepare(source);
            let done = RefCell::new(Some(done));
            create_effect(move || {
                if done.borrow().is_none() {
                    return;
                }
                let result = match make(&settings) {
                    Err(Pending::Loading) => return,
                    Err(Pending::Failed(error)) => Err(error),
                    Ok(made) => Ok(made),
                };
                if let Some(done) = done.borrow_mut().take() {
                    untrack(|| done(result));
                }
            });
        });
        scope
    }
}

/// Settings as they are stored: their `Schema` bytes, or nothing for the default.
fn decode<S: for<'de> Decode<'de> + Default>(data: &[u8]) -> Result<S, String> {
    match data.is_empty() {
        true => Ok(S::default()),
        false => be_wasm_schema::decode(data)
            .map_err(|error| format!("These export settings cannot be read. {error}")),
    }
}

fn encode<S: Encode>(settings: &S) -> Vec<u8> {
    be_wasm_schema::encode(settings).unwrap_or_default()
}

/// What an exporter made, encoded.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MadeBytes {
    pub(crate) block_type: Uuid,
    pub(crate) content: Vec<u8>,
    pub(crate) name: String,
    pub(crate) renames: bool,
}

type MakeBytes = Rc<dyn Fn(&[u8]) -> Ready<MadeBytes>>;

trait Export {
    fn name(&self) -> &'static str;
    fn made_type(&self) -> Uuid;
    fn initial(&self, editor: Editor) -> Vec<u8>;
    fn normalized(&self, data: &[u8]) -> Vec<u8>;
    fn describe(&self, data: &[u8]) -> Result<String, String>;
    fn settings(&self, value: Memo<Vec<u8>>, edit: Callback<Vec<u8>>) -> Option<NodeId>;
    /// `ExporterOf::note` of `source`, of the settings `value` holds.
    fn note(&self, source: Editor, value: Memo<Vec<u8>>) -> Memo<Option<String>>;
    /// Prepares it on `source`, in the current scope (`ExporterOf::new`).
    fn start(&self, source: Editor) -> MakeBytes;
}

impl<C, S> Export for ExporterOf<C, S>
where
    C: BlockContent + LiveEdit + Clone + Default + 'static,
    S: Encode + for<'de> Decode<'de> + Default + Clone + PartialEq + 'static,
{
    fn name(&self) -> &'static str {
        self.name
    }

    fn made_type(&self) -> Uuid {
        C::CONTENT_TYPE
    }

    fn initial(&self, editor: Editor) -> Vec<u8> {
        encode(&(self.initial)(editor))
    }

    fn normalized(&self, data: &[u8]) -> Vec<u8> {
        encode(&decode::<S>(data).unwrap_or_default())
    }

    fn describe(&self, data: &[u8]) -> Result<String, String> {
        decode::<S>(data).map(|settings| (self.describe)(&settings))
    }

    fn settings(&self, value: Memo<Vec<u8>>, edit: Callback<Vec<u8>>) -> Option<NodeId> {
        let component = self.settings.clone()?;
        let typed = create_memo(move || value.with(|data| decode::<S>(data).unwrap_or_default()));
        Some(
            component(ExportSettings {
                value: typed,
                edit: Callback::new(move |settings: S| edit.call(encode(&settings))),
            })
            .call(),
        )
    }

    fn note(&self, source: Editor, value: Memo<Vec<u8>>) -> Memo<Option<String>> {
        let note = self.note.as_ref().map(|prepare| prepare(source));
        create_memo(move || {
            let settings = value.with(|data| decode::<S>(data)).ok()?;
            note.as_ref()?(&settings)
        })
    }

    fn start(&self, source: Editor) -> MakeBytes {
        let make = (self.prepare)(source);
        Rc::new(move |data: &[u8]| {
            let settings = decode::<S>(data).map_err(Pending::Failed)?;
            let made = make(&settings)?;
            Ok(MadeBytes {
                block_type: C::CONTENT_TYPE,
                content: made.content.encode(),
                name: made.name,
                renames: made.renames,
            })
        })
    }
}

/// An exporter an editor declares (`BeuiRoot::exporters`), whatever it makes.
#[derive(Clone)]
pub struct Exporter(Rc<dyn Export>);

impl<C, S> From<ExporterOf<C, S>> for Exporter
where
    C: BlockContent + LiveEdit + Clone + Default + 'static,
    S: Encode + for<'de> Decode<'de> + Default + Clone + PartialEq + 'static,
{
    fn from(exporter: ExporterOf<C, S>) -> Self {
        Self(Rc::new(exporter))
    }
}

impl Exporter {
    pub fn name(&self) -> &'static str {
        self.0.name()
    }

    /// The block type it makes.
    pub fn made_type(&self) -> Uuid {
        self.0.made_type()
    }

    /// The settings an export from `editor`, open on its block, starts from.
    pub fn initial(&self, editor: Editor) -> Vec<u8> {
        self.0.initial(editor)
    }

    pub(crate) fn describe(&self, data: &[u8]) -> Result<String, String> {
        self.0.describe(data)
    }

    /// Prepares it on `source` in the current scope: what it returns makes what it makes from
    /// settings as stored, tracking what it reads.
    fn start(&self, source: Editor) -> MakeBytes {
        self.0.start(source)
    }
}

/// The exporter of `exporters` named `name`.
pub(crate) fn named(exporters: &[Exporter], name: &str) -> Option<Exporter> {
    exporters
        .iter()
        .find(|exporter| exporter.name() == name)
        .cloned()
}

/// What stands in for an exporter `named` found none of.
pub(crate) fn missing(name: &str) -> String {
    format!("This editor has no exporter named \"{name}\".")
}

/// The settings component of `exporter`, editing `value` through `edit`, or a line saying it
/// has none.
#[component]
pub(crate) fn ExporterSettings(
    exporter: Exporter,
    value: Memo<Vec<u8>>,
    edit: Callback<Vec<u8>>,
) -> NodeId {
    match exporter.0.settings(value, edit) {
        Some(settings) => settings,
        None => view! {
            <Text style=TextStyle::CAPTION>"This export has no settings."</Text>
        },
    }
}

/// Keeps `artifact` made, in the current scope: makes it again from the settings last applied
/// whenever its source, which `source` reads, changes, and replaces the artifact's content when
/// what it makes differs. It writes only the content, the fingerprint of it (`ARTIFACT_MADE`) and
/// the name an exporter keeps: never `ARTIFACT`, which the person changes (settings applied,
/// unlinked) while what it read of it is stale.
pub(crate) fn keep_made(artifact: Artifact, source: Editor, exporter: Option<Exporter>) {
    let target = artifact.block_id();
    let missing = missing(artifact.exporter());
    let saved = artifact.saved_settings().current();
    let first = exporter
        .as_ref()
        .map_or_else(Vec::new, |exporter| exporter.0.normalized(&saved));
    let settings = create_signal(first);
    let again = create_trigger();
    let asked = Rc::new(RefCell::new(None::<Regenerate>));
    let waiting = Rc::clone(&asked);
    artifact.on_regenerate(move |regenerate| {
        let applied = regenerate.settings.clone();
        // How it went with settings before these is no longer asked.
        *asked.borrow_mut() = Some(regenerate);
        settings.set(applied);
        again.notify();
    });
    let make = exporter.map(|exporter| exporter.start(source));
    let made = create_memo(move || match &make {
        Some(make) => settings.with(|data| make(data)),
        None => Err(Pending::Failed(missing.clone())),
    });
    // Whether the block is still an artifact, and the fingerprint of what was last made of it.
    let listed = source.blocks(BlockQuery::Block(target));
    let described = create_memo(move || {
        listed.get().map(|listed| {
            listed.into_iter().next().map_or((false, None), |info| {
                (
                    info.metadata.contains(&be_block_content::ARTIFACT),
                    info.metadata.get(&be_block_content::ARTIFACT_MADE),
                )
            })
        })
    });
    create_effect(move || {
        again.track();
        let result = match (made.get(), described.get()) {
            (Err(Pending::Loading), _) | (_, Err(Pending::Loading)) => return,
            // Unlinked: it keeps what was made, and nothing is made of it again.
            (_, Ok((false, _))) => Ok(()),
            (Err(Pending::Failed(error)), _) | (_, Err(Pending::Failed(error))) => Err(error),
            (Ok(made), Ok((true, last))) => {
                untrack(|| keep(source, target, made, last));
                Ok(())
            }
        };
        artifact.fail(result.as_ref().err().cloned());
        let asked = waiting.borrow_mut().take();
        if let Some(asked) = asked {
            asked.answer(result);
        }
    });
}

/// A fingerprint of made content, which an artifact keeps (`ARTIFACT_MADE`) to tell whether
/// what is made again differs.
fn fingerprint(content: &[u8]) -> u64 {
    use std::hash::BuildHasher;
    be_lib_stable_hash::State::default().hash_one(content)
}

/// Writes `made` into the artifact `target`, unless it is what was made last (`last`), and
/// renames it if the exporter says to.
fn keep(source: Editor, target: Uuid, made: MadeBytes, last: Option<u64>) {
    let fingerprint = fingerprint(&made.content);
    if last != Some(fingerprint) {
        let content = be_lib_parts::WrittenContent::whole(made.content);
        Toolkit::of(source).replace_written(target, made.block_type, content);
        source.define(
            target,
            be_block_content::ARTIFACT_MADE.definition(Some(&fingerprint)),
        );
    }
    if made.renames {
        rename(source, target, &made.name);
    }
}

fn rename(source: Editor, block: Uuid, name: &str) {
    let name = be_block_content::metadata::clip_name(name);
    let named = source
        .info(block)
        .current()
        .and_then(|info| info.metadata.name());
    if named.as_deref() != Some(name) {
        let _change = source.set_name(block, Some(name.to_owned()));
    }
}

/// Where the Export dialog sends what it made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Destination {
    File,
    Clipboard,
    Workspace,
}

/// The Export dialog of the block of `source`, in an instance opened for it
/// (`opening-kind.export`): the exporter's settings, and where to send what it makes.
#[component]
pub(crate) fn ExportDialog(
    source: Editor,
    exporter: Option<Exporter>,
    request: ExportRequest,
) -> NodeId {
    let source_type = Toolkit::of(source)
        .block_type()
        .expect("the Export dialog is told its block's type");
    let dismiss = Placer::of(source);
    let on_dismiss = move || dismiss.close(crate::DialogAnswer::Dismissed);
    let Some(exporter) = exporter else {
        let missing = missing(&request.exporter);
        return view! {
            <DialogBody
                title="Export"
                id="export"
                actions={vec![DialogAction::cancel("Close")]}
                on_dismiss={on_dismiss}
            >
                <Text style=TextStyle::CAPTION color=TextColor::Danger>{missing}</Text>
            </DialogBody>
        };
    };
    let name = request.exporter.clone();
    let title = create_memo(move || {
        let label = source
            .block_types()
            .get()
            .exporters(source_type)
            .iter()
            .find(|listed| listed.name == name)
            .map_or_else(|| name.clone(), |listed| listed.label.clone());
        format!("Export as {label}")
    });
    let settings = create_signal(exporter.0.normalized(&request.settings));
    let value = create_memo(move || settings.get());
    let edit = Callback::new(move |data: Vec<u8>| settings.set(data));
    let wanted = create_signal(None::<Destination>);
    let busy = create_signal(false);
    let tasks = store(RefCell::new(Vec::<Task>::new()));
    // Copied from the dialog's own effect, where its document is: an answer from the host
    // arrives outside it.
    let copying = create_signal(None::<SavedFile>);
    create_effect(move || {
        if let Some(file) = copying.get() {
            untrack(|| {
                copying.set(None);
                copy(clip_of(file));
                sent(source, busy);
            });
        }
    });
    let sending = Sending {
        source,
        source_type,
        tasks,
        busy,
        copying,
        exporter: exporter.name(),
        settings,
    };
    let make = exporter.start(source);
    let note = exporter.0.note(source, value);
    let noted = create_memo(move || note.get().unwrap_or_default());
    // What is asked for in the effect is the dialog's: its run is gone by the time the answer
    // comes.
    let dialog = owner_scope().expect("a component has a scope");
    create_effect(move || {
        let Some(to) = wanted.get() else {
            return;
        };
        let made = settings.with_untracked(|data| make(data));
        untrack(|| match made {
            Err(Pending::Loading) => {}
            Err(Pending::Failed(error)) => {
                wanted.set(None);
                sending.fail(&error);
            }
            Ok(made) => {
                wanted.set(None);
                dialog.run(|| sending.clone().send(to, made));
            }
        });
    });
    let send = move |to: Destination| {
        if !busy.get_untracked() {
            busy.set(true);
            wanted.set(Some(to));
        }
    };
    let working = move || busy.get();
    view! {
        <DialogBody
            title={title}
            id="export"
            actions={vec![
                DialogAction::secondary("Copy", move || send(Destination::Clipboard))
                    .named("copy")
                    .disabled(working),
                DialogAction::secondary("Add to workspace", move || send(Destination::Workspace))
                    .named("workspace")
                    .disabled(working),
                DialogAction::cancel("Cancel"),
                DialogAction::primary("Save…", move || send(Destination::File))
                    .named("save")
                    .busy(working),
            ]}
            on_dismiss={on_dismiss}
        >
            <ExporterSettings exporter value edit />
            <Show value={move || note.with(Option::is_some)}>
                <Text style=TextStyle::CAPTION @test_id={"export.note"}>{noted}</Text>
            </Show>
        </DialogBody>
    }
}

/// Where the Export dialog sends what it made, and how it says it is done.
#[derive(Clone)]
struct Sending {
    source: Editor,
    source_type: Uuid,
    tasks: Stored<RefCell<Vec<Task>>>,
    busy: Signal<bool>,
    copying: Signal<Option<SavedFile>>,
    exporter: &'static str,
    settings: Signal<Vec<u8>>,
}

impl Sending {
    fn send(self, to: Destination, made: MadeBytes) {
        match to {
            Destination::Workspace => self.make_artifact(made),
            Destination::File | Destination::Clipboard => {
                let asked = self
                    .source
                    .file_of_content(made.block_type, made.content, made.name);
                let filed = self.clone();
                let task = self.source.then(asked, move |file| match file {
                    Ok(file) if to == Destination::File => filed.save(file),
                    Ok(file) => filed.copying.set(Some(file)),
                    Err(failure) => filed.fail(&failure.to_string()),
                });
                self.keep(task);
            }
        }
    }

    fn save(self, file: SavedFile) {
        let asked = self.source.save_file(file);
        let saved = self.clone();
        let task = self.source.then(asked, move |save| match save {
            FileSave::Saved => saved.done(),
            FileSave::Cancelled => saved.busy.set(false),
            FileSave::Failed(failure) => saved.fail(&failure),
        });
        self.keep(task);
    }

    /// Makes the block in the account's Unfiled (`add_artifact`), and opens it.
    fn make_artifact(self, made: MadeBytes) {
        let block_type = made.block_type;
        let block = add_artifact(
            self.source,
            self.source_type,
            self.exporter,
            self.settings.get_untracked(),
            made,
        );
        self.source.open(OpenRequest::of(block, block_type));
        self.done();
    }

    fn keep(&self, task: Task) {
        self.tasks.with(|tasks| tasks.borrow_mut().push(task));
    }

    fn done(&self) {
        sent(self.source, self.busy);
    }

    fn fail(&self, error: &str) {
        self.busy.set(false);
        self.source
            .report_failure(format!("The block could not be exported. {error}"));
    }
}

/// Makes `made` a block in the account's Unfiled, as an artifact of `source` that `exporter`
/// makes again from `settings` whenever `source` changes. Its id.
fn add_artifact(
    source: Editor,
    source_type: Uuid,
    exporter: &str,
    settings: Vec<u8>,
    made: MadeBytes,
) -> Uuid {
    let mut metadata = BlockMetadata::named(be_block_content::metadata::clip_name(&made.name));
    metadata.insert(
        &be_block_content::ARTIFACT,
        &be_block_content::Artifact {
            source: source.block_id().into(),
            source_type,
            exporter: exporter.to_owned(),
            settings,
            rest: Default::default(),
        },
    );
    metadata.insert(
        &be_block_content::ARTIFACT_MADE,
        &fingerprint(&made.content),
    );
    let content = be_lib_parts::WrittenContent::whole(made.content);
    source.create_block(NewBlock {
        metadata,
        ..NewBlock::written(made.block_type, Some(content), BlockParent::Unfiled)
    })
}

/// Closes the Export dialog: what it made has gone where it was sent.
fn sent(source: Editor, busy: Signal<bool>) {
    busy.set(false);
    Placer::of(source).close(crate::DialogAnswer::Accepted);
}

/// `file` as the clipboard holds it: its own media type, and as text too when it is text.
fn clip_of(file: SavedFile) -> Clip {
    let textual = file.mime_type.starts_with("text/")
        || file.mime_type.ends_with("+xml")
        || file.mime_type.ends_with("+json")
        || file.mime_type == "application/json";
    let text = textual
        .then(|| String::from_utf8(file.data.clone()).ok())
        .flatten();
    let mut clip = Clip::new().with(ClipItem::new(file.mime_type, file.data));
    if let Some(text) = text {
        clip = clip.with(ClipItem::text(text));
    }
    clip
}
