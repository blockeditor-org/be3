use super::*;
use be_sdk_beui::Preferences;
use be_sdk_beui::beui::styled::ThemeKind;

#[test]
fn clicking_a_clip_selects_it_for_the_effects_panel() {
    let (mut fixture, clip) = editor_with_clip();

    assert_eq!(fixture.video().clips().len(), 1);
    assert!(fixture.editor.shown(&format!("video.clip.{clip}")));

    fixture.editor.click(format!("video.clip.{clip}"));

    assert!(
        fixture.editor.shown("video.clip-length"),
        "the effects panel shows the length of the clip that was chosen"
    );
    fixture
        .editor
        .snapshot("clicking_a_clip_selects_it_for_the_effects_panel");

    fixture.editor.set_preferences(Preferences {
        theme: ThemeKind::EPaper,
        ..Preferences::default()
    });
    fixture.settle();
    fixture.editor.snapshot("a_clip_chosen_on_e_paper_is_black");
}
