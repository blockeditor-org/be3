use std::any::TypeId;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use be_block_content::presence::PresenceKind;
use be_sdk_api::blocks::{BlockCommand, HostingHere};
use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::network::guest as network;
use be_sdk_api::ops::OpError;
use be_sdk_api::shell_types::{EditorNotice, NoticeOffer, ShellMessage};
use be_sdk_api::{
    AccountRole, BlockParent, Definitions, Failure, FileFilter, FileSave, Focus, ImportedBlock, SavedFile,
    StandingWatch, Watched,
};
use uuid::Uuid;

use super::Editor;
use crate::asked::{Asked, Task};
use crate::host::{Pasted, PerformanceReporter, StoredFile};
use crate::live::{Live, Subject};
use crate::network::{Request, Response};
use crate::state::Subscription;
use crate::toolkit::hooks;

/// What another device shows of kind `P` (`Editor::peers`).
#[derive(Clone, Debug, PartialEq)]
pub struct Peer<P> {
    pub client: u64,
    /// The lowest place free as it came to the block, its own until it leaves and the same to
    /// every device.
    pub seat: u32,
    pub shown: P,
}

impl Editor {
    /// The account's role in its organization, none until the host said which it is.
    pub fn role(&self) -> Live<Option<AccountRole>> {
        self.watched::<StandingWatch>()
            .map(|standing| standing.and_then(|standing| standing.role))
    }

    /// What links to blocks start with, empty on a local server and until the host said.
    pub fn link_base(&self) -> Live<String> {
        self.watched::<StandingWatch>()
            .map(|standing| standing.unwrap_or_default().link_base)
    }

    /// The name of the organization open, where the account is in several.
    pub fn organization_among(&self) -> Live<Option<String>> {
        self.watched::<StandingWatch>()
            .map(|standing| standing.and_then(|standing| standing.among))
    }

    /// Whether the account's syncing is held up, or some of its changes were refused.
    pub fn held_up(&self) -> Live<bool> {
        self.watched::<StandingWatch>()
            .map(|standing| standing.is_some_and(|standing| standing.held_up))
    }

    pub fn client_id(&self) -> Uuid {
        self.host().client_id()
    }

    pub fn account_id(&self) -> Uuid {
        self.host().account_id()
    }

    pub fn organization_id(&self) -> Uuid {
        self.host().organization_id()
    }

    /// The origin of the web page the host runs in, empty where it is not a web page. On the
    /// web `fetch` is the browser's, so a server answers only if its CORS allows this origin.
    pub fn page_origin(&self) -> String {
        self.host().page_origin.borrow().clone()
    }

    pub fn view_block(&self) -> Option<Uuid> {
        self.host().view_block.get()
    }

    /// Where the person is, in any app.
    pub fn focused(&self) -> Live<Focus> {
        let editor = *self;
        Live::new(self.host().told(), Subject::Focus, move || {
            editor.host().focused.borrow().clone()
        })
    }

    /// Runs `run` with the place in its block the editor is opened at, each time it is: a search
    /// hit's. Like every `on_…` of what happens, it hears each event once, in the editor's turn and
    /// until the subscription is dropped, and one set while there is none hears first what came
    /// before it: of these the last.
    pub fn on_reveal(&self, run: impl Fn(be_sdk_api::SearchLocation) + 'static) -> Subscription {
        self.host().happened.reveals.on(run)
    }

    /// For a host component (`BeuiRoot::host`): runs `run` with each member of the block's host
    /// channel that comes, speaks or goes (projects/be3/guides/blocks/hosted.md, "Hosting"), in
    /// order. A member is known by the number the host gives it while it stays. `Joined` means to
    /// send it the block's state, and may come more than once.
    pub fn on_member(
        &self,
        run: impl Fn(be_sdk_api::blocks::MemberEvent) + 'static,
    ) -> Subscription {
        self.host().happened.members.on(run)
    }

    /// For a Join member: runs `run` with each change of the block's host channel, in order: opened
    /// to the account that hosts, closed, or what the host said. The host's state may come at any
    /// time, after changes to it too, and replaces what the editor had.
    pub fn on_channel(
        &self,
        run: impl Fn(be_sdk_api::blocks::ChannelEvent) + 'static,
    ) -> Subscription {
        self.host().happened.channel.on(run)
    }

    /// Whether this device hosts the editor's block (projects/be3/guides/blocks/hosted.md, "Hosting"): runs
    /// its host component, and keeps hosting it after its editors here close
    /// (`keep_hosting`). `No` until the host says otherwise.
    pub fn hosting(&self) -> Live<HostingHere> {
        let editor = *self;
        Live::new(self.host().told(), Subject::Hosting, move || {
            let hosting = editor.host().hosting.get();
            hosting.unwrap_or(HostingHere::No)
        })
    }

    /// Keeps this device hosting the block after its last editor here closes, or no longer.
    pub fn keep_hosting(&self, keep: bool) {
        self.command(BlockCommand::KeepHosting(keep));
    }

    /// A Join member tells the block's host `payload`, sealed on its channel: lost while the
    /// channel is not open, and refused when empty.
    pub fn tell_host(&self, payload: Vec<u8>) {
        self.command(BlockCommand::TellHost(payload));
    }

    /// A host component tells `member` of the block's host channel `payload`, sealed on the
    /// member's channel by the host; nothing when it is no member the component heard join.
    pub fn tell_member(&self, member: u64, payload: Vec<u8>) {
        let said = be_sdk_api::blocks::MemberSaid { member, payload };
        self.command(BlockCommand::TellMember(said));
    }

    /// Asks the host to act on the editor's own block.
    fn command(&self, command: BlockCommand) {
        self.host().command(self.block_id(), command);
    }

    /// What each other device that shows the editor's block shares there of kind `P`.
    pub fn peers<P: PresenceKind + 'static>(&self) -> Live<Vec<Peer<P>>> {
        self.host().hear_of();
        let editor = *self;
        Live::new(self.host().told(), Subject::Peers, move || {
            let host = editor.host();
            let peers = host.peers.borrow();
            let own = peers.get(&None).into_iter().flatten();
            own.filter(|peer| peer.kind == P::ID)
                .filter_map(|peer| {
                    Some(Peer {
                        client: peer.client,
                        seat: peer.seat,
                        shown: P::decoded(&peer.value)?,
                    })
                })
                .collect()
        })
    }

    /// Measures what the performance panel shows as `group`.
    pub fn measure(&self, group: impl Into<String>) -> PerformanceReporter {
        PerformanceReporter {
            group: Arc::from(group.into()),
            records: Arc::clone(&self.host().performance),
        }
    }

    /// Runs `answered` with the answer to `asked` once it comes, unless the editor closes first, or
    /// the task is cancelled, or what asked is gone (`Hooks::scope`).
    pub fn then<T: 'static>(
        &self,
        asked: impl std::future::Future<Output = Option<T>> + 'static,
        answered: impl FnOnce(T) + 'static,
    ) -> Task {
        let host = self.host();
        let (scope, told) = ((hooks().scope)(), host.clone());
        let task = crate::asked::spawn(async move {
            if let Some(answer) = asked.await {
                let answered = Cell::new(Some((answered, answer)));
                scope(&|| {
                    if let Some((answered, answer)) = answered.take() {
                        answered(answer);
                    }
                });
                told.changed();
            }
        });
        host.keep_task(&task);
        task
    }

    /// Asks the person for a file, which the host stores in this editor's block as a file
    /// dropped on it is: answered with it stored, none for a pick the person cancelled, or why
    /// it failed.
    pub fn pick_file(&self, filter: FileFilter) -> Asked<Result<Option<StoredFile>, String>> {
        Asked::of(self.host().ask(|| host_services::pick_file(filter))).map(|picked| {
            picked.and_then(|picked| match picked {
                Some(file) => StoredFile::of(file)
                    .map(Some)
                    .ok_or_else(|| "the host stored no part".to_owned()),
                None => Ok(None),
            })
        })
    }

    pub fn save_file(&self, file: SavedFile) -> Asked<FileSave> {
        Asked::of(self.host().ask(|| host_services::save_file(file)))
    }

    pub fn export_block(&self, block_id: Uuid) -> Asked<FileSave> {
        Asked::of(self.host().ask(|| host_services::export_block(block_id)))
    }

    pub fn read_plain_file(&self, block_id: Uuid) -> Asked<Result<SavedFile, Failure>> {
        Asked::of(self.host().ask(|| host_services::read_plain_file(block_id)))
    }

    /// `content`, of `block_type`, as the plain file its type writes it as, named after `name`
    /// unless the file names itself: what `read_plain_file` reads for a block holding it.
    pub fn file_of_content(
        &self,
        block_type: Uuid,
        content: Vec<u8>,
        name: String,
    ) -> Asked<Result<SavedFile, Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::file_of_content(block_type, content, name)),
        )
    }

    /// Asks the person for a file and makes a block of it under `parent`: of `kind`, of whose files
    /// one is chosen, or else of the type that takes the file. None where none was chosen; a
    /// file that `kind` does not take makes no block. Dropping the answer withdraws the pick.
    pub fn import_blocks(
        &self,
        parent: BlockParent,
        kind: Option<Uuid>,
    ) -> Asked<Result<Option<ImportedBlock>, Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::import_blocks(parent, kind)),
        )
    }

    /// Records a cut of references to `blocks` held in `holder`, when the
    /// editor may change `holder`: the first paste of a block whose parent
    /// `holder` was moves it, and of any other answers `cut_from`. With no
    /// `blocks` it forgets every cut, whatever `holder` is.
    pub fn cut_blocks(&self, blocks: &[Uuid], holder: Uuid) {
        self.host()
            .ask(|| host_services::cut_blocks(blocks.to_vec(), holder).detach());
    }

    /// Pastes `be3/blocks` into `parent`: the blocks the editor may view, or
    /// none when the paste failed, which is reported to the host
    /// (`report_failure`). The first paste after a cut moves a block cut from
    /// its parent here (`moved`), which an editor that `moves` it does itself, and names where the
    /// block or a reference to it was cut from (`cut_from`); otherwise the editor adds a reference.
    pub fn paste_blocks(
        &self,
        blocks: &[Uuid],
        parent: BlockParent,
        moves: bool,
    ) -> Asked<Vec<Pasted>> {
        let blocks = blocks.to_vec();
        let editor = *self;
        Asked::of(
            self.host()
                .ask(|| host_services::paste_blocks(blocks, parent, moves)),
        )
        .map(move |pasted| {
            pasted
                .unwrap_or_else(|failure| {
                    editor.report_failure(format!("The blocks could not be pasted. {failure}"));
                    Vec::new()
                })
                .into_iter()
                .map(|pasted| Pasted {
                    block: pasted.block_id,
                    block_type: pasted.block_type,
                    moved: pasted.moved,
                    cut_from: pasted.cut_from,
                })
                .collect()
        })
    }

    pub fn copy_blocks(
        &self,
        source: Uuid,
        parent: BlockParent,
    ) -> Asked<Result<Option<(Uuid, Uuid)>, Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::copy_blocks(source, parent)),
        )
        .map(|copied| {
            copied.map(|copied| copied.map(|copied| (copied.block_id, copied.block_type)))
        })
    }

    /// Sends `request` through the host, the app's only network on any platform, and answers
    /// with the response's status and headers once they arrive; the body follows as it
    /// arrives, with no limit on its length (`Response::chunk`, `bytes`, `json`). The host
    /// refuses an `http://` URL, or one whose host name the manifest's `network` does not
    /// list (`"*"` lists every one), and adds no credentials: a token is the app's own
    /// (`Request::bearer`). Canceling, or dropping the response, aborts the request.
    pub fn fetch(&self, request: Request) -> Asked<Result<Response, Failure>> {
        let fetch = self.host().ask(|| network::Fetch::new(request));
        let head = fetch.response();
        Asked::from_future(async move {
            match head.await {
                Ok(Ok(head)) => Some(Ok(Response::new(head, fetch))),
                Ok(Err(failure)) => Some(Err(failure)),
                // Canceled means the editor or the app is going away (the host ended the wait
                // or the resource with it): no one is left to tell, so the ask answers nothing,
                // as `Asked` does for every canceled call.
                Err(OpError::Canceled) => None,
                Err(error) => Some(Err(Failure::from(error))),
            }
        })
    }

    /// Opens `url`, an `http://` or `https://` link, in the system's browser or a new tab on
    /// the web. Where the browser blocks the tab, the host shows the link for the person to
    /// press instead, and still answers that it opened.
    pub fn open_url(&self, url: impl Into<String>) -> Asked<Result<(), Failure>> {
        let url = url.into();
        Asked::of(self.host().ask(|| network::open_url(url)))
    }

    /// What the host's English dictionary says of `text`, a word or a few that are one.
    pub fn look_up(&self, text: impl Into<String>) -> Asked<Result<Definitions, Failure>> {
        let text = text.into();
        Asked::of(self.host().ask(|| host_services::look_up(text)))
    }

    pub fn request_paste(&self) {
        self.host().tell_latest(ShellMessage::Paste);
    }

    /// Tells the host that a finger landed where one draws and did nothing, as canvas touch is off:
    /// it offers to turn it on.
    pub fn touch_ignored(&self) {
        self.host().tell_latest(ShellMessage::TouchIgnored);
        self.host().changed();
    }

    /// Tells the person that something they asked for failed: `message` says what and why,
    /// for them to read. The host shows it as it shows its own failures, so the editor draws
    /// nothing and keeps no error of its own.
    pub fn report_failure(&self, message: impl Into<String>) {
        self.fail_over(message.into(), None);
    }

    /// Tells of a failure as `report_failure` does, unless an editor told of `what` before: for
    /// one that every editor of a block meets, each time it opens.
    pub fn report_failure_once(&self, what: impl Into<String>, message: impl Into<String>) {
        self.fail_over(message.into(), Some(what.into()));
    }

    fn fail_over(&self, message: String, once: Option<String>) {
        self.host().tell(ShellMessage::Notify(EditorNotice {
            message,
            failure: true,
            once,
            offer: None,
        }));
        self.host().changed();
    }

    /// Tells the person `message`, with a button that says `label` and does `run`. The host shows
    /// it as `report_failure`'s, but it goes by itself.
    pub fn offer(
        &self,
        message: impl Into<String>,
        label: impl Into<String>,
        run: impl Fn() + 'static,
    ) {
        let message = message.into();
        let offer = NoticeOffer {
            id: self.host().offered(&message, Rc::new(run)),
            label: label.into(),
        };
        self.host().tell(ShellMessage::Notify(EditorNotice {
            message,
            failure: false,
            once: None,
            offer: Some(offer),
        }));
        self.host().changed();
    }

    /// Has the host ask again for what it could not list (`Editor::failing`), as the person
    /// wants it.
    pub fn try_again(&self) {
        self.host().tell(ShellMessage::TryAgain);
        self.host().changed();
    }

    pub fn present(&self, presenting: bool) {
        self.host().say(|said| said.presents = presenting);
    }

    /// Asks the host to open its command palette (`shell-message.open-palette`).
    pub fn open_palette(&self) {
        self.host().tell(ShellMessage::OpenPalette);
        self.host().changed();
    }

    /// Asks the host to attach the account, which has no server to share through
    /// (`Editor::offers_share`), to one that has.
    pub fn attach_account(&self) {
        self.host().tell(ShellMessage::AttachAccount);
        self.host().changed();
    }

    /// What the host says of `W`: none until it does, or where it has no such thing.
    pub(crate) fn watched<W: Watched>(&self) -> Live<Option<W::Value>> {
        let (editor, host) = (*self, self.host());
        host.watch::<W>();
        let watch = TypeId::of::<W>();
        Live::new(host.told(), Subject::Watch(watch), move || {
            let host = editor.host();
            let watches = host.watches.borrow();
            let value = watches.values.get(&watch)?;
            value.downcast_ref::<W::Value>().cloned()
        })
    }
}
