//! The bundled font faces: Inter with its weights from regular to bold, Hack for
//! monospace, Noto Emoji as the fallback and Lucide for icons. beui-font-skrifa
//! loads their bytes, and the HTML core writes `@font-face` rules from [`FACES`].
//! There are no italic faces, and no bold ones but Inter's: both are synthesised.

pub struct Face {
    pub family: &'static str,
    pub file: &'static str,
    /// The weights it draws text of, the lightest and the heaviest, as CSS numbers them: heavier
    /// text is synthesised.
    pub weights: (u16, u16),
}

pub const INTER: Face = Face {
    family: "Inter",
    file: "Inter-Variable.ttf",
    weights: (400, 700),
};

pub const HACK: Face = Face {
    family: "Hack",
    file: "Hack-Regular.ttf",
    weights: (400, 400),
};

pub const NOTO_EMOJI: Face = Face {
    family: "NotoEmoji",
    file: "NotoEmoji-Regular.ttf",
    weights: (400, 400),
};

pub const LUCIDE: Face = Face {
    family: "lucide",
    file: "lucide.ttf",
    // Icons are as they are beside text of any weight.
    weights: (400, 700),
};

pub const FACES: [Face; 4] = [INTER, HACK, NOTO_EMOJI, LUCIDE];

pub const INTER_VARIABLE: &[u8] = include_bytes!("assets/fonts/Inter-Variable.ttf");
pub const HACK_REGULAR: &[u8] = include_bytes!("assets/fonts/Hack-Regular.ttf");
pub const NOTO_EMOJI_REGULAR: &[u8] = include_bytes!("assets/fonts/NotoEmoji-Regular.ttf");
pub const ICONS: &[u8] = include_bytes!("assets/icons/lucide.ttf");

pub fn bytes(file: &str) -> Option<&'static [u8]> {
    Some(match file {
        "Inter-Variable.ttf" => INTER_VARIABLE,
        "Hack-Regular.ttf" => HACK_REGULAR,
        "NotoEmoji-Regular.ttf" => NOTO_EMOJI_REGULAR,
        "lucide.ttf" => ICONS,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
