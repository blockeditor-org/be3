use be_sdk_app_host::calls::EditorAnswer;
use be_sdk_beui::be_block_content::BlockContent as _;
use be_sdk_beui::{Artifacts, Exporter, ExporterOf, Made, OpenArtifact};
use be_type_text::TextContent;

use super::*;

struct SlowRoot;

#[component]
impl BeuiRoot for SlowRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let _ = editor;
        view! {
            <Root>
                <Text>"Notes"</Text>
            </Root>
        }
    }

    /// Makes nothing while its settings ask for an image, which never arrives.
    fn exporters() -> Vec<Exporter> {
        let make = |with_image: &bool| match with_image {
            true => Err(Pending::Loading),
            false => Ok(Made::named(TextContent::default(), "Notes")),
        };
        vec![ExporterOf::<TextContent, bool>::new("notes", move |_| make).into()]
    }
}

/// An artifact made with settings that wait on something that never loads hears newer ones, is
/// made with those, and answers for those alone.
#[test]
fn an_artifact_waiting_on_its_source_is_made_with_newer_settings() {
    let artifact = OpenArtifact {
        block_id: Uuid::from_u128(1),
        block_type: TextContent::CONTENT_TYPE,
        source: Uuid::from_u128(2),
        exporter: "notes".to_owned(),
    };
    let with_image = |with: bool| be_wasm_schema::encode(&with).expect("a bool encodes");
    let mut keeping = BeuiTest::<SlowRoot>::keeping(
        Artifacts::new(EditorHost::default(), artifact),
        with_image(true),
    );
    keeping.regenerate(with_image(true));
    assert_eq!(keeping.take_answers(), []);
    keeping.regenerate(with_image(false));
    assert_eq!(keeping.take_answers(), [EditorAnswer::Regenerated(Ok(()))]);
}

test_editor!(SlowRoot);
