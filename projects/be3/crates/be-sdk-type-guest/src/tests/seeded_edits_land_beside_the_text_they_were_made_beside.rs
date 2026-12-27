use super::*;

/// Two devices type and erase, one of them now and again stopped, opened before its join is
/// answered or opened again, or given what was kept only then, with its editors shown what changed late, while the session restarts,
/// heads come from elsewhere and submissions late. Whatever positions each edit was made on, what
/// it typed stands beside the word it was typed beside, unless its editor is told it was not sent.
#[test]
fn seeded_edits_land_beside_the_text_they_were_made_beside() {
    crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
    for seed in 1..=40 {
        Edits::new(seed).run();
    }
}

const WORDS: [&str; 6] = [
    "the first of the words an edit is made beside\n",
    "a second one, as long as that\n",
    "third comes another, for some more text\n",
    "here is number four, which others may stand behind\n",
    "then the fifth, neither the first nor the last\n",
    "and with number six it ends, like every other line\n",
];

struct Edits {
    seed: u64,
    state: u64,
    sim: Sim<ProseContent>,
    /// Of each mark typed: the word it was typed beside, the device whose edit it was, if any,
    /// and whether it was erased since.
    marks: Vec<(usize, Option<usize>, bool)>,
    /// For how many steps more the second device's editor is shown nothing.
    deaf: usize,
}

impl Edits {
    fn new(seed: u64) -> Self {
        let mut sim = Sim::<ProseContent>::new(3, prose_with_undo_module);
        sim.keeps_edits = true;
        sim.publish_elsewhere(&prose_of(&WORDS.concat()));
        for device in 0..2 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.stalled_from = Some(1);
        Self {
            seed,
            state: seed,
            sim,
            marks: Vec::new(),
            deaf: 0,
        }
    }

    fn below(&mut self, bound: usize) -> usize {
        // xorshift64
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state % bound as u64) as usize
    }

    fn run(mut self) {
        for _ in 0..50 {
            match self.below(16) {
                0..=3 => self.types(1),
                4 | 5 => self.types(0),
                6 => self.erases(),
                7 => self.deliver(),
                8 => {
                    self.sim.deafen(1, 1);
                    self.deaf = 3;
                }
                9..=11 => self.sim.advance(crate::QUIET_INTERVAL),
                12 => self.sim.reopen(1),
                13 => self.stops(),
                14 => self.opens_before_its_join(),
                _ => self.changes_elsewhere(),
            }
            self.sim.settle();
            // Not for more reloads than a replica keeps what its editors showed before.
            self.deaf = self.deaf.saturating_sub(1);
            if self.deaf == 0 {
                self.sim.hear(1, 1);
            }
        }
        self.sim.stalled_from = None;
        self.sim.hear(1, 1);
        while !self.sim.held.is_empty() {
            self.deliver();
        }
        for _ in 0..3 {
            self.sim.advance(crate::QUIET_INTERVAL);
        }
        self.sim.open(2);
        let head = prose(&self.sim.head_content());
        for device in 0..3 {
            let content = prose(&self.sim.content(device));
            assert_eq!(content, head, "seed {}: device {device}", self.seed);
        }
        self.check(&head);
    }

    fn check(&self, text: &str) {
        let told = |device: Option<usize>| {
            let told = |(on, error): &&(usize, String)| {
                Some(*on) == device && error == crate::replica::STALE_EDIT
            };
            self.sim.errors.iter().filter(told).count()
        };
        let mut missing = [0; 2];
        for (mark, (beside, device, erased)) in self.marks.iter().enumerate() {
            let seed = self.seed;
            match text.matches(&written(mark)).count() {
                0 if *erased => {}
                0 => match device {
                    Some(device) => missing[*device] += 1,
                    None => panic!("seed {seed}: mark {mark} is gone: {text}"),
                },
                1 => {
                    let found = word_before(text, text.find(&written(mark)).unwrap());
                    assert_eq!(found, *beside, "seed {seed}: mark {mark} in {text}");
                }
                count => panic!("seed {seed}: mark {mark} landed {count} times: {text}"),
            }
        }
        for (device, missing) in missing.into_iter().enumerate() {
            let told = told(Some(device));
            assert!(
                missing == 0 || told > 0,
                "seed {}: device {device} lost {missing}, told of {told}: {text}",
                self.seed
            );
        }
    }

    /// A mark at the start or the end of what stands behind some word.
    fn types(&mut self, device: usize) {
        let text = self.sim.typed(device, 1);
        if !WORDS.iter().all(|word| text.contains(word)) {
            return;
        }
        let beside = self.below(WORDS.len());
        let at = match self.below(2) {
            0 => text.find(WORDS[beside]).unwrap() + WORDS[beside].len(),
            _ => WORDS
                .get(beside + 1)
                .map_or(text.len(), |next| text.find(next).unwrap()),
        };
        let mark = written(self.marks.len());
        self.marks.push((beside, Some(device), false));
        self.sim.type_at(device, 1, at, &mark);
    }

    fn erases(&mut self) {
        let device = self.below(2);
        let text = self.sim.typed(device, 1);
        let shown: Vec<usize> = (0..self.marks.len())
            .filter(|mark| text.contains(&written(*mark)))
            .collect();
        if shown.is_empty() {
            return;
        }
        let mark = shown[self.below(shown.len())];
        let at = text.find(&written(mark)).unwrap();
        self.marks[mark].2 = true;
        self.sim.erase(device, 1, at..at + written(mark).len());
    }

    fn deliver(&mut self) {
        if let Some((
            _,
            Call::Submit {
                submission, reply, ..
            },
        )) = (!self.sim.held.is_empty()).then(|| self.sim.held.remove(0))
        {
            self.sim.number(1, submission);
            self.sim.to(1, |host| {
                reply.send(host, &be_sdk_type_api::host::Submitted::Held)
            });
            self.sim.settle();
        }
    }

    /// The second device stops with what it submitted on its way for good, and the first goes on
    /// alone, perhaps with no editor.
    fn stops(&mut self) {
        self.crash();
        let detached = self.below(2) == 0;
        if detached {
            self.sim.detach(0, 1);
            self.sim.settle();
            self.changes_elsewhere();
            self.sim.attach(0, 1, true);
        }
        for _ in 0..self.below(4) {
            self.types(0);
            self.sim.advance(crate::QUIET_INTERVAL);
        }
        match self.below(2) {
            0 => {
                self.sim.open(1);
                self.sim.attach(1, 1, true);
            }
            _ => self.sim.open_until_it_joins(1, 1),
        }
    }

    fn crash(&mut self) {
        self.sim.crash(1);
        self.sim.held.clear();
        self.sim.unheard.clear();
    }

    /// It is opened on the head, and types, before the journal is had, as a device is that never
    /// had the block open: it has no edit kept from before.
    fn opens_before_its_join(&mut self) {
        let held = self.sim.devices[1].status.journaled_taken as usize;
        if self.sim.devices[1].kept.len() > held {
            return;
        }
        self.crash();
        let journal = self.sim.journal.take();
        self.sim.open(1);
        self.sim.attach(1, 1, true);
        for _ in 0..self.below(3) {
            self.types(1);
        }
        self.sim.settle();
        self.sim.held.clear();
        self.sim.journal = journal;
        self.sim.reopen(1);
    }

    /// A line of its own: what is changed within one both here and there is no longer the same
    /// text, nor are lines both add at one place merged.
    fn changes_elsewhere(&mut self) {
        self.sim.advance(crate::QUIET_INTERVAL);
        let mut text = prose(&self.sim.head_content());
        let beside = self.below(WORDS.len());
        let at = text.find(WORDS[beside]).unwrap() + WORDS[beside].len();
        text.insert_str(at, &written(self.marks.len()));
        self.marks.push((beside, None, false));
        self.sim.publish_elsewhere(&prose_of(&text));
    }
}

/// A line of a letter no word and no other mark has.
fn written(mark: usize) -> String {
    let letter = ('!'..='`').filter(|letter| *letter != ',').nth(mark);
    format!("{}\n", letter.expect("a letter").to_string().repeat(10))
}

fn word_before(text: &str, at: usize) -> usize {
    WORDS
        .iter()
        .rposition(|word| text[..at].contains(word))
        .expect("behind some word")
}
