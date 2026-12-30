//! `game-templates OUT MANIFEST TEMPLATE=MODULE...` writes OUT, the Games app's MANIFEST with a
//! template in its `game` editor for each MODULE it is staged with, a game's wasm: named as the game
//! names itself, and made from the file it is staged as (`games/<template>.wasm`).

use std::process::ExitCode;

use serde_json::{Value, json};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("game-templates: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let [out, manifest, games @ ..] = arguments else {
        return Err("usage: game-templates OUT MANIFEST TEMPLATE=MODULE...".into());
    };
    let text = std::fs::read(manifest).map_err(|error| format!("{manifest}: {error}"))?;
    let mut document: Value =
        serde_json::from_slice(&text).map_err(|error| format!("{manifest}: {error}"))?;
    let editor = document["editors"]["game"]
        .as_object_mut()
        .ok_or_else(|| format!("{manifest}: it has no game editor"))?;
    let templates = editor.entry("templates").or_insert_with(|| json!({}));
    for game in games {
        let (template, module) = game
            .split_once('=')
            .ok_or_else(|| format!("{game} is not TEMPLATE=MODULE"))?;
        let bytes = std::fs::read(module).map_err(|error| format!("{module}: {error}"))?;
        let game =
            tabletop_host::Game::load(&bytes).map_err(|error| format!("{module}: {error}"))?;
        templates[template] = json!({"name": game.name(), "category": "game"});
    }
    let document = serde_json::to_string_pretty(&document).map_err(|error| error.to_string())?;
    std::fs::write(out, document).map_err(|error| format!("{out}: {error}"))
}
