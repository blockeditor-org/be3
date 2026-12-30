use std::cell::RefCell;
use std::collections::HashMap;

use beui::Image;
use beui::reactive::*;

use crate::apps::Apps;
use crate::builds::Builds;
use crate::github::{Commit, Entry, Filter, PullRequest, timeline_images};
use crate::pictures::{HELD_PIXELS, MAX_PICTURES, Pixels, githubs};
use crate::tasks::{Event, Tasks};
use crate::time::now;

/// How old, in seconds, what is shown is before coming back to the launcher asks for it again.
const STALE: i64 = 10 * 60;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Loaded<T> {
    Loading,
    Ready(T),
    Failed(String),
}

/// What the page over the first one shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Opened {
    PullRequest(PullRequest),
    /// The commits of a branch, or those up to the commit of a hash.
    Commits(String),
}

pub(crate) type Cache<K, T> = Stored<RefCell<HashMap<K, Signal<Loaded<T>>>>>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Viewer {
    pub(crate) images: Vec<String>,
    pub(crate) index: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Model {
    tasks: Stored<Tasks>,
    owner: Stored<Option<ScopeContext>>,
    pub(crate) filter: Signal<Filter>,
    pub(crate) listing: Signal<Loaded<()>>,
    pub(crate) pull_requests: KeyedStore<u64, PullRequest>,
    pub(crate) query: Signal<String>,
    pub(crate) opened: Signal<Option<Opened>>,
    /// The repository's branches, which are asked for once something is looked for.
    pub(crate) branches: Signal<Option<Loaded<Vec<String>>>>,
    commits: Cache<String, Vec<Commit>>,
    timelines: Cache<u64, Vec<Entry>>,
    /// Those of the conversation read last.
    images: Cache<String, Image>,
    /// How many pixels they have.
    held: Signal<u64>,
    /// The number of the pull request read last.
    read: Signal<Option<u64>>,
    pub(crate) viewer: Signal<Option<Viewer>>,
    pub(crate) apps: Apps,
    pub(crate) builds: Builds,
    pub(crate) asked: Signal<i64>,
}

impl Model {
    pub(crate) fn new(tasks: Tasks) -> Self {
        let apps = Apps::new(tasks.clone());
        let builds = Builds::new(tasks.clone(), apps);
        Self {
            tasks: store(tasks),
            owner: store(owner_scope()),
            filter: create_signal(Filter::Open),
            listing: create_signal(Loaded::Loading),
            pull_requests: KeyedStore::new(),
            query: create_signal(String::new()),
            opened: create_signal(None),
            branches: create_signal(None),
            commits: store(RefCell::default()),
            timelines: store(RefCell::default()),
            images: store(RefCell::default()),
            held: create_signal(0),
            read: create_signal(None),
            viewer: create_signal(None),
            apps,
            builds,
            asked: create_signal(0),
        }
    }

    pub(crate) fn show(&self, filter: Filter) {
        if self.filter.get_untracked() == filter {
            return;
        }
        self.filter.set(filter);
        self.list();
    }

    pub(crate) fn refresh(&self) {
        self.asked.set(now());
        self.apps.refresh();
        if self.branches.with_untracked(Option::is_some) {
            self.list_branches();
        }
        self.list();
    }

    fn list(&self) {
        self.listing.set(Loaded::Loading);
        self.tasks.value().list(self.filter.get_untracked());
    }

    fn list_branches(&self) {
        self.branches.set(Some(Loaded::Loading));
        self.tasks.value().branches();
    }

    /// Looks for `query` among the pull requests and the branches.
    pub(crate) fn search(&self, query: String) {
        if !query.is_empty() && self.branches.with_untracked(Option::is_none) {
            self.list_branches();
        }
        self.query.set(query);
    }

    /// Hears whether the person sees the launcher.
    pub(crate) fn seen(&self, seen: bool) {
        self.apps.seen(seen);
        if seen {
            self.builds.seen();
        }
        if seen && now() - self.asked.get_untracked() > STALE {
            self.refresh();
        }
    }

    pub(crate) fn open_commits(&self, reference: String) {
        self.opened.set(Some(Opened::Commits(reference)));
    }

    pub(crate) fn commits(&self, reference: &str) -> ReadSignal<Loaded<Vec<Commit>>> {
        if let Some(slot) = self.commits.value().borrow().get(reference) {
            return slot.read_only();
        }
        let loaded = self.owned(|| create_signal(Loaded::Loading));
        self.commits
            .value()
            .borrow_mut()
            .insert(reference.to_owned(), loaded);
        self.tasks.value().commits(reference.to_owned());
        loaded.read_only()
    }

    pub(crate) fn refresh_commits(&self, reference: &str) {
        let loaded = self.commits.value().borrow().get(reference).copied();
        if let Some(loaded) = loaded {
            loaded.set(Loaded::Loading);
            self.tasks.value().commits(reference.to_owned());
        }
    }

    /// Asks again for what could not be had while there was no network.
    pub(crate) fn reconnected(&self) {
        self.builds.reconnected();
        if let Loaded::Failed(_) = self.apps.deployed.get_untracked() {
            self.apps.refresh();
        }
        if let Loaded::Failed(_) = self.listing.get_untracked() {
            self.list();
        }
        if let Some(Loaded::Failed(_)) = self.branches.get_untracked() {
            self.list_branches();
        }
        match self.opened.get_untracked() {
            Some(Opened::PullRequest(opened)) => {
                if let Loaded::Failed(_) = self.timeline(&opened).get_untracked() {
                    self.refresh_timeline(&opened);
                }
            }
            Some(Opened::Commits(reference)) => {
                if let Loaded::Failed(_) = self.commits(&reference).get_untracked() {
                    self.refresh_commits(&reference);
                }
            }
            None => {}
        }
    }

    pub(crate) fn select(&self, number: u64) {
        let Some(pull_request) = self.pull_requests.try_get(&number) else {
            return;
        };
        if self.read.get_untracked() != Some(number) {
            self.read.set(Some(number));
            for (_, picture) in self.images.value().borrow_mut().drain() {
                picture.set(Loaded::Loading);
            }
            self.held.set(0);
            self.tasks.value().forget_images();
        }
        let pull_request = pull_request.get_untracked();
        self.opened.set(Some(Opened::PullRequest(pull_request)));
    }

    pub(crate) fn deselect(&self) {
        self.opened.set(None);
    }

    fn owned<T>(&self, make: impl FnOnce() -> T) -> T {
        match self.owner.value().as_ref() {
            Some(owner) => owner.run(make),
            None => make(),
        }
    }

    pub(crate) fn timeline(&self, pull_request: &PullRequest) -> ReadSignal<Loaded<Vec<Entry>>> {
        if let Some(slot) = self.timelines.value().borrow().get(&pull_request.number) {
            return slot.read_only();
        }
        let loaded = self.owned(|| create_signal(Loaded::Loading));
        self.timelines
            .value()
            .borrow_mut()
            .insert(pull_request.number, loaded);
        self.tasks.value().timeline(pull_request.clone());
        loaded.read_only()
    }

    pub(crate) fn refresh_timeline(&self, pull_request: &PullRequest) {
        let loaded = self
            .timelines
            .value()
            .borrow()
            .get(&pull_request.number)
            .copied();
        if let Some(loaded) = loaded {
            loaded.set(Loaded::Loading);
        }
        self.tasks.value().timeline(pull_request.clone());
    }

    pub(crate) fn view_image(&self, number: u64, url: &str) {
        let images = Some(number)
            .and_then(|number| {
                let timeline = *self.timelines.value().borrow().get(&number)?;
                match timeline.get_untracked() {
                    Loaded::Ready(entries) => Some(timeline_images(&entries)),
                    _ => None,
                }
            })
            .unwrap_or_default();
        let (images, index) = match images.iter().position(|candidate| candidate == url) {
            Some(index) => (images, index),
            None => (vec![url.to_owned()], 0),
        };
        self.viewer.set(Some(Viewer { images, index }));
    }

    pub(crate) fn step_image(&self, step: isize) {
        self.viewer.update(|viewer| {
            if let Some(viewer) = viewer {
                let last = viewer.images.len().saturating_sub(1) as isize;
                viewer.index = (viewer.index as isize + step).clamp(0, last) as usize;
            }
        });
    }

    pub(crate) fn close_image(&self) {
        self.viewer.set(None);
    }

    pub(crate) fn image(&self, url: &str) -> ReadSignal<Loaded<Image>> {
        if let Some(slot) = self.images.value().borrow().get(url) {
            return slot.read_only();
        }
        let asked = githubs(url).is_some() && self.images.value().borrow().len() < MAX_PICTURES;
        let loaded = self.owned(|| {
            create_signal(match asked {
                true => Loaded::Loading,
                false => Loaded::Failed("It is not loaded.".to_owned()),
            })
        });
        self.images
            .value()
            .borrow_mut()
            .insert(url.to_owned(), loaded);
        if asked {
            self.tasks.value().image(url.to_owned());
        }
        loaded.read_only()
    }

    /// Opens an address, which may be one that a comment names, in the browser.
    pub(crate) fn open(&self, url: &str) {
        if is_web(url) {
            self.tasks.value().device().open_url(url);
        }
    }

    fn picture(&self, pixels: Pixels) -> Loaded<Image> {
        let size = u64::from(pixels.width) * u64::from(pixels.height);
        if self.held.get_untracked() + size > HELD_PIXELS {
            return Loaded::Failed("There are too many pictures.".to_owned());
        }
        self.held.update(|held| *held += size);
        Loaded::Ready(Image::from_rgba(pixels.width, pixels.height, pixels.rgba))
    }

    pub(crate) fn receive(&self, event: Event) {
        match event {
            Event::PullRequests(filter, listed) => {
                if filter != self.filter.get_untracked() {
                    return;
                }
                match listed {
                    Ok(listed) => {
                        if let Some(Opened::PullRequest(held)) = self.opened.get_untracked()
                            && let Some(read) =
                                listed.iter().find(|listed| listed.number == held.number)
                        {
                            self.opened.set(Some(Opened::PullRequest(read.clone())));
                        }
                        self.pull_requests.reconcile_owned(
                            listed
                                .into_iter()
                                .map(|pull_request| (pull_request.number, pull_request)),
                        );
                        self.listing.set(Loaded::Ready(()));
                    }
                    Err(error) => self.listing.set(Loaded::Failed(error)),
                }
            }
            Event::Timeline(number, timeline) => {
                let slot = self.timelines.value().borrow().get(&number).copied();
                if let Some(slot) = slot {
                    slot.set(loaded(timeline));
                }
            }
            Event::Image(url, pixels) => {
                let loaded = self.images.value().borrow().get(&url).copied();
                if let Some(loaded) = loaded {
                    loaded.set(match pixels {
                        Ok(pixels) => self.picture(pixels),
                        Err(error) => Loaded::Failed(error),
                    });
                }
            }
            Event::Branches(branches) => self.branches.set(Some(loaded(branches))),
            Event::Commits(reference, commits) => {
                let slot = self.commits.value().borrow().get(&reference).copied();
                if let Some(slot) = slot {
                    slot.set(loaded(commits));
                }
            }
            Event::Apps(event) => self.apps.receive(event),
            Event::Builds(event) => self.builds.receive(event),
        }
    }
}

/// Whether a link to `url` can be opened.
pub(crate) fn is_web(url: &str) -> bool {
    url.starts_with("https://")
}

fn loaded<T>(result: Result<T, String>) -> Loaded<T> {
    match result {
        Ok(value) => Loaded::Ready(value),
        Err(error) => Loaded::Failed(error),
    }
}
