//! The sound of the apps the root embeds (`be3:root`'s `host.play-audio`): the root relays what
//! an editor tells its shell to play, and the host plays it as it plays its own apps' sound
//! (be-host-runtime's `open_audio`), telling the root how each player plays (`host.audio`).

use std::collections::BTreeMap;

use be_host_runtime::AudioPlayer;
use be_sdk_api::AudioCommand;
use be_wasm_root_api::PlayerStatus;
use be_wasm_root_host::{AudioAsk, Root};

/// The players the root asked for, by the number it gave each.
#[derive(Default)]
pub(super) struct Players {
    players: BTreeMap<u64, Box<dyn AudioPlayer>>,
}

impl Players {
    /// Does what the root asked of its players in its frame, then shows it how each plays.
    pub(super) fn serve(&mut self, root: &mut Root) {
        for ask in root.take_audio() {
            match ask {
                AudioAsk::Play { player, command } => {
                    // A command no player can read is dropped, as be-host drops what an app
                    // tells its shell that it cannot read.
                    let Some(command) = be_sdk_api::ops::decode::<AudioCommand>(&command) else {
                        continue;
                    };
                    // A change of its status, from its own thread, wakes the host for a frame
                    // that shows it the root.
                    let player = self.players.entry(player).or_insert_with(|| {
                        be_host_runtime::open_audio(Box::new(be_host_base::host::wake))
                    });
                    match command {
                        AudioCommand::Load(source) => player.load(source),
                        AudioCommand::Toggle => player.toggle(),
                        AudioCommand::Reset => player.reset(),
                    }
                }
                AudioAsk::Close(player) => {
                    if let Some(mut player) = self.players.remove(&player) {
                        player.reset();
                    }
                }
            }
        }
        root.show_audio(
            self.players
                .iter()
                .map(|(player, playing)| PlayerStatus {
                    player: *player,
                    status: be_sdk_api::ops::encode(&playing.status()),
                })
                .collect(),
        );
    }
}
