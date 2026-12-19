use be_sdk_beui::beui::styled::Root;
use std::time::Duration;

use be_sdk_beui::Loaded;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{NodeId, Vec2};
use be_sdk_beui::{ContentFileCreation, Creation, Editor, FileFilter, StoredFile};
use be_type_audio::{AudioContent, AudioFile, BlobFile};

mod ui;

use ui::AudioView;

const INTRINSIC_SIZE: Vec2 = Vec2::new(320.0, 180.0);

pub struct AudioRoot;

#[component]
impl be_sdk_beui::BeuiRoot for AudioRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Loaded>
                    <AudioView editor={editor} />
                </Loaded>
            </Root>
        }
    }

    #[component]
    fn Creation(creation: Creation) -> NodeId {
        view! {
            <ContentFileCreation
                creation
                title="New Audio"
                id_prefix="audio"
                filter={filter()}
                import={decode}
            />
        }
    }

    fn intrinsic_size() -> Option<Vec2> {
        Some(INTRINSIC_SIZE)
    }
}

pub(crate) fn format_micros(micros: u64) -> String {
    format_duration(Duration::from_micros(micros))
}

fn format_duration(duration: Duration) -> String {
    let total_seconds = duration.as_secs();
    format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
}

pub(crate) fn filter() -> FileFilter {
    FileFilter::new("Audio", AudioFile::FILE_EXTENSIONS, AudioFile::MIME_TYPES)
}

/// Audio of the file picked, its bytes left where the host stored them.
pub(crate) fn decode(file: StoredFile) -> Result<AudioContent, String> {
    if file.size == 0 {
        return Err(format!("Could not import {}: it is empty", file.name));
    }
    Ok(AudioFile::from_stored(file.name, file.stored))
}
