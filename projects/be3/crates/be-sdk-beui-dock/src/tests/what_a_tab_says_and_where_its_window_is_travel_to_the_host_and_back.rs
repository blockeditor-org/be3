use super::*;
use beui::dock::{
    DockDeclaredTab, DockHostedArea, DockMode, DockSnap, DockSpec, DockSpecEntry, DockSpecNode, DockSpecPane,
    DockWindowPlace,
};
use beui::{Rect, pos2, vec2};

fn declaration(title: &str, picture: &Image) -> DockDeclaration {
    let pane = DockSpecPane {
        key: "main".to_owned(),
        entries: vec![DockSpecEntry::Tab(TabId::new(5))],
        active: 0,
        vertical: false,
        icons_only: false,
        sidebar: 180.0,
        keep: false,
        area: None,
        bare: false,
        hide_empty_bar: false,
    };
    DockDeclaration {
        spec: DockSpec {
            main: Some(DockSpecNode::Pane(pane)),
            ..DockSpec::default()
        },
        tabs: vec![DockDeclaredTab {
            tab: TabId::new(5),
            key: "five".to_owned(),
            title: title.to_owned(),
            icon: None,
            picture: Some(picture.clone()),
            closable: false,
            back_closes: true,
            unread: 0,
            group: Some("terminal".to_owned()),
            notice: Some("Press Escape".to_owned()),
            may_fullscreen: true,
            may_hide: true,
        }],
        dialogs: Vec::new(),
        bars: Vec::new(),
        groups: Vec::new(),
        hosts: Vec::new(),
    }
}

#[test]
fn what_a_tab_says_and_where_its_window_is_travel_to_the_host_and_back() {
    let picture = Image::from_rgba(1, 2, vec![7; 8]);
    let mut paths = Paths::default();
    let mut cross = |title: &str| {
        let declared = declaration_to_api(
            &declaration(title, &picture),
            &Own,
            &|_| None,
            &|_| BarBody::default(),
            &|kind| kind.to_owned(),
        );
        assert_eq!(declared.validate(), Ok(()));
        let back = declaration_from_api(&declared, &mut paths).expect("it reads back");
        back.tabs[0].clone()
    };
    let first = cross("Five");
    assert_eq!(first.group.as_deref(), Some("terminal"));
    assert_eq!(first.notice.as_deref(), Some("Press Escape"));
    assert!(first.may_fullscreen);
    let image = first.picture.expect("the picture crosses");
    assert_eq!(image.pixels(), picture.pixels());
    assert_eq!(
        cross("Renamed").picture,
        Some(image),
        "a declaration sent again shows the same image, not one to upload anew"
    );

    let tab = TabId::new(1);
    let rect = Rect::from_min_size(pos2(4.0, 8.0), vec2(300.0, 200.0));
    for place in [
        DockWindowPlace::Hidden,
        DockWindowPlace::Snapped {
            snap: DockSnap::Right,
            display: 1,
        },
        DockWindowPlace::At { rect, display: 2 },
    ] {
        let request = DockRequest::PlaceWindow(tab, place);
        let asked = request_to_api(&request, &paths).expect("it crosses");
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
        };
        let back = hosted_from_api(&hosted_to_api(&hosted, &Own), &mut |path| {
            Some(TabId::new(path.tab))
        });
        assert_eq!(back.windows, hosted.windows);
        assert_eq!(back.areas, hosted.areas);
        assert_eq!(back.called, hosted.called);
    }
}
