use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};
use crate::reactive::*;
use beui::input::{BackEdge, BackGesture};

const FILES: u64 = 1;
const ROUNDS: usize = 200;

struct Random(u64);

impl Random {
    fn below(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

fn back(gesture: BackGesture) -> Vec<Input> {
    vec![Input::Back(gesture)]
}

/// The pages laid out, each with how far right it is.
fn pages(harness: &Harness, opened: u64) -> Vec<(u64, f32)> {
    (FILES..=opened)
        .filter_map(|id| {
            let document = harness.document();
            let node = document.find_test_id(&format!("page.{id}"))?;
            Some((id, document.node_rect(node)?.left()))
        })
        .collect()
}

/// Back gestures called off and let go, begun before the last one's page is at rest, with fingers
/// that come down meanwhile, on the page beneath too, and stay or are taken back: the pages gone
/// back from are closed, those called off stay, and the one shown is whole. Backs in quick
/// succession, some in one frame, each go back a page.
#[test]
fn a_page_gone_back_from_closes_whatever_is_pressed_as_it_slides_away() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(Vec::<u64>::new());
    let opened = create_signal(FILES);
    let page = move |id: u64| {
        view! {
            <unstyled::Button
                @test_id={format!("page.{id}")}
                on_click={move || {
                    let next = opened.get_untracked() + 1;
                    opened.set(next);
                    open.update(|open| open.push(next));
                }}
            >|_: ButtonHandle|
                <Frame width={VIEWPORT.x} height={VIEWPORT.y} />
            </unstyled::Button>
        }
    };
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">{page(FILES)}</DockTab>
                        <ForEach value={open}>|id: u64|
                            <DockTab
                                id
                                title={format!("Text {id}")}
                                on_close={move || open.update(|open| open.retain(|other| *other != id))}
                            >
                                {page(id)}
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut pressed_leaving = 0;
    for round in 0..ROUNDS {
        while open.with_untracked(Vec::len) < 2 {
            let shown = harness.find(&format!(
                "page.{}",
                pages(&harness, opened.get_untracked())[0].0
            ));
            let at = harness.center(shown);
            harness.click(at);
            harness.settle();
        }
        let before = pages(&harness, opened.get_untracked());
        let were = open.with_untracked(Vec::len);
        let mut done = Vec::new();
        let mut left = Vec::new();
        let mut taps = false;
        let mut backs = 0;
        for _ in 0..=random.below(3) {
            // A back button's, which is no gesture, once or twice in the same frame.
            if random.below(4) == 0 {
                let pressed = 1 + random.below(2) as usize;
                harness.frame(vec![Input::Back(BackGesture::Invoked); pressed]);
                for _ in 0..random.below(6) {
                    harness.frame(Vec::new());
                }
                backs += pressed;
                done.push(format!("back {pressed}"));
            }
            let started = BackGesture::Started {
                edge: BackEdge::Left,
            };
            harness.frame(back(started));
            for _ in 0..random.below(4) {
                let progress = random.below(101) as f32 / 100.0;
                harness.frame(back(BackGesture::Progressed(progress)));
                done.push(format!("{progress}"));
            }
            let goes = random.below(2) == 0;
            if goes {
                backs += 1;
                let shown = pages(&harness, opened.get_untracked());
                let top = shown.iter().max_by(|a, b| a.1.total_cmp(&b.1));
                left.extend(top.map(|top| top.0).filter(|top| *top != FILES));
            }
            harness.frame(back(match goes {
                true => BackGesture::Invoked,
                false => BackGesture::Cancelled,
            }));
            done.push(match goes {
                true => "go".into(),
                false => "cancel".into(),
            });
            for _ in 0..random.below(12) {
                harness.frame(Vec::new());
            }
            if random.below(3) > 0 {
                let sliding = pages(&harness, opened.get_untracked()).len() > 1;
                let at = pos2(1.0 + random.below(120) as f32, VIEWPORT.y / 2.0);
                let stays = random.below(2) == 0;
                harness.touch(TouchPhase::Start, at);
                harness.touch(
                    match stays {
                        true => TouchPhase::End,
                        false => TouchPhase::Cancel,
                    },
                    at,
                );
                taps |= stays;
                pressed_leaving += usize::from(goes && sliding);
                done.push(format!("finger {} stays {stays} sliding {sliding}", at.x));
            }
        }
        harness.settle();
        let shown = pages(&harness, opened.get_untracked());
        let done = done.join(", ");
        assert_eq!(shown.len(), 1, "one page shows in round {round}: {done}");
        assert_eq!(shown[0].1, 0.0, "it is whole in round {round}: {done}");
        let kept = open.get_untracked();
        for left in &left {
            assert!(
                !kept.contains(left),
                "page {left} was gone back from in round {round}: {done}"
            );
        }
        if backs == 0 && !taps {
            assert_eq!(shown, before, "nothing moved in round {round}: {done}");
        }
        if !taps {
            assert_eq!(
                kept.len(),
                were.saturating_sub(backs),
                "{backs} backs each went back a page in round {round}: {done}"
            );
        }
    }
    assert!(
        pressed_leaving > 5,
        "pages are pressed as others slide away"
    );
}
