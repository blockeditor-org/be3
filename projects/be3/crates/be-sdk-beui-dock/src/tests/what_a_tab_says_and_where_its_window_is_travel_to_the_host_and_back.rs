use super::*;
use beui::dock::{
    DockAlign, DockBarPlacement, DockEdge, DockHostedArea, DockMode, DockPathPlace, DockSnap,
    DockWindowPlace,
};

fn pictured(title: &str, picture: &Image) -> DockDeclaration {
    let main = DockSpecNode::Pane(pane("main", vec![tab(5)]));
    let tab = DockDeclaredTab {
        key: "five".to_owned(),
        picture: Some(picture.clone()),
        group: Some("terminal".to_owned()),
        notice: Some("Press Escape".to_owned()),
        path: vec![above()],
        may_fullscreen: true,
        may_hide: true,
        adds: true,
        may_rename: true,
        ..declared(5, title)
    };
    declaration(main, vec![tab])
}

fn above() -> DockPathPlace {
    DockPathPlace {
        title: "Four".to_owned(),
        icon: Some(beui::icons::ICON_FOLDER),
    }
}

#[test]
fn what_a_tab_says_and_where_its_window_is_travel_to_the_host_and_back() {
    let picture = Image::from_rgba(1, 2, vec![7; 8]);
    let mut paths = Paths::default();
    let mut cross = |title: &str| {
        let declaration = pictured(title, &picture);
        let looks = looks(&declaration);
        assert_eq!(looks.validate(), Ok(()));
        let trees = [child_tree(1, &[], 0, &declaration)];
        let mut names = Names::default();
        let spec = Trees::new(&trees, &looks, &mut paths, &mut names).spec(None);
        let back = declaration_from_api(&looks, spec, Vec::new(), &mut paths);
        back.tabs[0].clone()
    };
    let first = cross("Five");
    assert_eq!(first.group.as_deref(), Some("terminal"));
    assert_eq!(first.notice.as_deref(), Some("Press Escape"));
    assert_eq!(first.path, [above()]);
    assert!(first.may_fullscreen);
    let image = first.picture.expect("the picture crosses");
    assert_eq!(image.pixels(), picture.pixels());
    assert_eq!(
        cross("Renamed").picture,
        Some(image),
        "a declaration sent again shows the same image, not one to upload anew"
    );

    let tab = paths.tab(&DockTabPath::own(2));
    let rect = Rect::from_min_size(pos2(4.0, 8.0), vec2(300.0, 200.0));
    let over = DockBarPlacement::Over(DockEdge::Left, DockAlign::End);
    for place in [
        DockWindowPlace::Hidden,
        DockWindowPlace::Snapped {
            snap: DockSnap::Right,
            display: 1,
        },
        DockWindowPlace::At { rect, display: 2 },
    ] {
        let request = DockRequest::PlaceWindow(tab, place);
        let asked = request_to_api(&request).expect("it crosses");
        assert_eq!(request_from_api(&asked, &mut paths), Some(request));
        let hosted = DockHosted {
            state: DockState::new([tab]),
            tabs: vec![tab],
            focused: None,
            shown: None,
            visible: Vec::new(),
            fullscreen: None,
            mode: DockMode::Tiled,
            covers: Vec::new(),
            areas: vec![DockHostedArea {
                display: 1,
                name: "right".to_owned(),
                rect,
            }],
            windows: vec![(tab, place)],
            pointed: None,
            called: Some((tab, 3)),
            carried: Some((tab, over)),
            unturned: Vec::new(),
        };
        let own = |tab: TabId| Some(DockTabPath::own(tab.value()));
        let back = hosted_from_api(&hosted_to_api(&hosted, &own), &hosted.state);
        assert_eq!(back.windows, hosted.windows);
        assert_eq!(back.areas, hosted.areas);
        assert_eq!(back.called, hosted.called);
        assert_eq!(back.bar_placement(tab), Some(over));
    }
}
