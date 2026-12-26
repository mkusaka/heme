//! Built-in color themes, and the SGR escapes that paint them.
//!
//! Every escape a file needs is built once (`bake_theme_sgr`), so painting a token copies one
//! ready-made slice. Token colors are indexed by `TokenKind as usize`.
use crate::lut::list_has_ci;
use crate::types::*;

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
/// The color is an SGR code of the terminal's own 16-color palette, not an RGB value.
pub const ANSI_ONLY: u8 = 8;

/// RGB with its nearest ANSI-256 code and style flags.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ThemeColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub ansi256: u8,
    pub flags: u8,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub aliases: &'static str,
    pub tokens: [ThemeColor; TOKEN_KIND_COUNT],
    pub gutter: ThemeColor,
    pub highlight_bg: ThemeColor,
    pub git_mod: ThemeColor,
    /// `None` is the gutter color in bold.
    pub header_label: Option<ThemeColor>,
    pub ansi_only: bool,
}

impl Theme {
    pub fn header_label(&self) -> ThemeColor {
        self.header_label.unwrap_or(self.gutter.bold())
    }
    pub fn header_value(&self) -> ThemeColor {
        self.tokens[0]
    }
    pub fn git_add(&self) -> ThemeColor {
        self.tokens[TokenKind::DiffAdd as usize]
    }
    pub fn git_del(&self) -> ThemeColor {
        self.tokens[TokenKind::DiffDel as usize]
    }
}

impl ThemeColor {
    pub fn bold(self) -> Self {
        ThemeColor {
            flags: self.flags | BOLD,
            ..self
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8, ansi256: u8, flags: u8) -> ThemeColor {
    ThemeColor {
        r,
        g,
        b,
        ansi256,
        flags,
    }
}

const fn ansi(code: u8, flags: u8) -> ThemeColor {
    rgb(0, 0, 0, code, flags | ANSI_ONLY)
}

/// Declaration order is the `--list-themes` order; the first theme is the default.
pub static THEMES: [Theme; 12] = [
    Theme {
        name: "Monokai Extended",
        aliases: "default,dark,monokai,monokai-extended,monokaiextended",
        tokens: [
            rgb(248, 248, 242, 255, 0),        // Plain
            rgb(117, 113, 94, 242, ITALIC),    // Comment
            rgb(249, 38, 114, 197, 0),         // Keyword
            rgb(249, 38, 114, 197, BOLD),      // Control
            rgb(102, 217, 239, 81, ITALIC),    // TypeName
            rgb(166, 226, 46, 148, 0),         // Function
            rgb(230, 219, 116, 186, 0),        // StringLit
            rgb(174, 129, 255, 141, 0),        // Escape
            rgb(174, 129, 255, 141, 0),        // Number
            rgb(174, 129, 255, 141, 0),        // Constant
            rgb(249, 38, 114, 197, 0),         // Operator
            rgb(248, 248, 242, 255, 0),        // Punctuation
            rgb(166, 226, 46, 148, 0),         // Attribute
            rgb(249, 38, 114, 197, 0),         // Tag
            rgb(102, 217, 239, 81, 0),         // Property
            rgb(253, 151, 31, 208, ITALIC),    // Variable
            rgb(166, 226, 46, 148, 0),         // DiffAdd
            rgb(249, 38, 114, 197, 0),         // DiffDel
            rgb(117, 113, 94, 242, 0),         // DiffHunk
            rgb(166, 226, 46, 148, BOLD),      // Heading
            rgb(102, 217, 239, 81, UNDERLINE), // Link
        ],
        gutter: rgb(148, 148, 148, 246, 0),
        highlight_bg: rgb(48, 48, 48, 236, 0),
        git_mod: rgb(230, 219, 116, 186, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "OneHalfDark",
        aliases: "onehalf-dark,one-half-dark,one half dark",
        tokens: [
            rgb(220, 223, 228, 253, 0),       // Plain
            rgb(92, 99, 112, 241, ITALIC),    // Comment
            rgb(198, 120, 221, 170, 0),       // Keyword
            rgb(198, 120, 221, 170, BOLD),    // Control
            rgb(229, 192, 123, 180, 0),       // TypeName
            rgb(97, 175, 239, 75, 0),         // Function
            rgb(152, 195, 121, 114, 0),       // StringLit
            rgb(86, 182, 194, 80, 0),         // Escape
            rgb(209, 154, 102, 173, 0),       // Number
            rgb(209, 154, 102, 173, 0),       // Constant
            rgb(86, 182, 194, 80, 0),         // Operator
            rgb(171, 178, 191, 145, 0),       // Punctuation
            rgb(209, 154, 102, 173, 0),       // Attribute
            rgb(224, 108, 117, 168, 0),       // Tag
            rgb(224, 108, 117, 168, 0),       // Property
            rgb(224, 108, 117, 168, ITALIC),  // Variable
            rgb(152, 195, 121, 114, 0),       // DiffAdd
            rgb(224, 108, 117, 168, 0),       // DiffDel
            rgb(92, 99, 112, 241, 0),         // DiffHunk
            rgb(229, 192, 123, 180, BOLD),    // Heading
            rgb(97, 175, 239, 75, UNDERLINE), // Link
        ],
        gutter: rgb(92, 99, 112, 241, 0),
        highlight_bg: rgb(44, 49, 60, 236, 0),
        git_mod: rgb(229, 192, 123, 180, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "OneHalfLight",
        aliases: "onehalf-light,one-half-light,one half light",
        tokens: [
            rgb(56, 58, 66, 238, 0),          // Plain
            rgb(160, 161, 167, 247, ITALIC),  // Comment
            rgb(166, 38, 164, 127, 0),        // Keyword
            rgb(166, 38, 164, 127, BOLD),     // Control
            rgb(193, 132, 1, 136, 0),         // TypeName
            rgb(64, 120, 242, 69, 0),         // Function
            rgb(80, 161, 79, 71, 0),          // StringLit
            rgb(1, 132, 188, 31, 0),          // Escape
            rgb(152, 104, 1, 94, 0),          // Number
            rgb(152, 104, 1, 94, 0),          // Constant
            rgb(1, 132, 188, 31, 0),          // Operator
            rgb(56, 58, 66, 238, 0),          // Punctuation
            rgb(152, 104, 1, 94, 0),          // Attribute
            rgb(228, 86, 73, 167, 0),         // Tag
            rgb(228, 86, 73, 167, 0),         // Property
            rgb(228, 86, 73, 167, ITALIC),    // Variable
            rgb(80, 161, 79, 71, 0),          // DiffAdd
            rgb(228, 86, 73, 167, 0),         // DiffDel
            rgb(160, 161, 167, 247, 0),       // DiffHunk
            rgb(193, 132, 1, 136, BOLD),      // Heading
            rgb(64, 120, 242, 69, UNDERLINE), // Link
        ],
        gutter: rgb(160, 161, 167, 247, 0),
        highlight_bg: rgb(229, 229, 230, 254, 0),
        git_mod: rgb(193, 132, 1, 136, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "GitHub",
        aliases: "light,github-light,github light",
        tokens: [
            rgb(36, 41, 46, 238, 0),         // Plain
            rgb(106, 115, 125, 244, ITALIC), // Comment
            rgb(215, 58, 73, 167, 0),        // Keyword
            rgb(215, 58, 73, 167, BOLD),     // Control
            rgb(111, 66, 193, 97, 0),        // TypeName
            rgb(111, 66, 193, 97, 0),        // Function
            rgb(3, 47, 98, 24, 0),           // StringLit
            rgb(0, 92, 197, 26, 0),          // Escape
            rgb(0, 92, 197, 26, 0),          // Number
            rgb(0, 92, 197, 26, 0),          // Constant
            rgb(215, 58, 73, 167, 0),        // Operator
            rgb(36, 41, 46, 238, 0),         // Punctuation
            rgb(111, 66, 193, 97, 0),        // Attribute
            rgb(34, 134, 58, 35, 0),         // Tag
            rgb(0, 92, 197, 26, 0),          // Property
            rgb(227, 98, 9, 166, ITALIC),    // Variable
            rgb(34, 134, 58, 35, 0),         // DiffAdd
            rgb(179, 29, 40, 124, 0),        // DiffDel
            rgb(106, 115, 125, 244, 0),      // DiffHunk
            rgb(0, 92, 197, 26, BOLD),       // Heading
            rgb(3, 102, 214, 32, UNDERLINE), // Link
        ],
        gutter: rgb(106, 115, 125, 244, 0),
        highlight_bg: rgb(255, 251, 204, 230, 0),
        git_mod: rgb(227, 98, 9, 166, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "Nord",
        aliases: "nord-dark",
        tokens: [
            rgb(216, 222, 233, 253, 0),         // Plain
            rgb(97, 110, 136, 242, ITALIC),     // Comment
            rgb(129, 161, 193, 110, 0),         // Keyword
            rgb(129, 161, 193, 110, BOLD),      // Control
            rgb(143, 188, 187, 109, 0),         // TypeName
            rgb(136, 192, 208, 116, 0),         // Function
            rgb(163, 190, 140, 144, 0),         // StringLit
            rgb(235, 203, 139, 186, 0),         // Escape
            rgb(180, 142, 173, 139, 0),         // Number
            rgb(180, 142, 173, 139, 0),         // Constant
            rgb(129, 161, 193, 110, 0),         // Operator
            rgb(236, 239, 244, 255, 0),         // Punctuation
            rgb(143, 188, 187, 109, 0),         // Attribute
            rgb(129, 161, 193, 110, 0),         // Tag
            rgb(136, 192, 208, 116, 0),         // Property
            rgb(216, 222, 233, 253, ITALIC),    // Variable
            rgb(163, 190, 140, 144, 0),         // DiffAdd
            rgb(191, 97, 106, 167, 0),          // DiffDel
            rgb(97, 110, 136, 242, 0),          // DiffHunk
            rgb(136, 192, 208, 116, BOLD),      // Heading
            rgb(136, 192, 208, 116, UNDERLINE), // Link
        ],
        gutter: rgb(76, 86, 106, 240, 0),
        highlight_bg: rgb(59, 66, 82, 237, 0),
        git_mod: rgb(235, 203, 139, 222, 0),
        header_label: Some(rgb(97, 110, 136, 242, BOLD)),
        ansi_only: false,
    },
    Theme {
        name: "Dracula",
        aliases: "dracula-dark",
        tokens: [
            rgb(248, 248, 242, 255, 0),         // Plain
            rgb(98, 114, 164, 61, ITALIC),      // Comment
            rgb(255, 121, 198, 212, 0),         // Keyword
            rgb(255, 121, 198, 212, BOLD),      // Control
            rgb(139, 233, 253, 117, ITALIC),    // TypeName
            rgb(80, 250, 123, 84, 0),           // Function
            rgb(241, 250, 140, 228, 0),         // StringLit
            rgb(255, 121, 198, 212, 0),         // Escape
            rgb(189, 147, 249, 141, 0),         // Number
            rgb(189, 147, 249, 141, 0),         // Constant
            rgb(255, 121, 198, 212, 0),         // Operator
            rgb(248, 248, 242, 255, 0),         // Punctuation
            rgb(80, 250, 123, 84, 0),           // Attribute
            rgb(255, 121, 198, 212, 0),         // Tag
            rgb(139, 233, 253, 117, 0),         // Property
            rgb(255, 184, 108, 215, ITALIC),    // Variable
            rgb(80, 250, 123, 84, 0),           // DiffAdd
            rgb(255, 85, 85, 203, 0),           // DiffDel
            rgb(98, 114, 164, 61, 0),           // DiffHunk
            rgb(189, 147, 249, 141, BOLD),      // Heading
            rgb(139, 233, 253, 117, UNDERLINE), // Link
        ],
        gutter: rgb(98, 114, 164, 61, 0),
        highlight_bg: rgb(68, 71, 90, 238, 0),
        git_mod: rgb(241, 250, 140, 228, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "Solarized (dark)",
        aliases: "solarized-dark,solarized dark,solarizeddark,solarized",
        tokens: [
            rgb(131, 148, 150, 246, 0),       // Plain
            rgb(88, 110, 117, 240, ITALIC),   // Comment
            rgb(133, 153, 0, 100, 0),         // Keyword
            rgb(133, 153, 0, 100, BOLD),      // Control
            rgb(181, 137, 0, 136, 0),         // TypeName
            rgb(38, 139, 210, 32, 0),         // Function
            rgb(42, 161, 152, 37, 0),         // StringLit
            rgb(203, 75, 22, 166, 0),         // Escape
            rgb(211, 54, 130, 169, 0),        // Number
            rgb(203, 75, 22, 166, 0),         // Constant
            rgb(133, 153, 0, 100, 0),         // Operator
            rgb(147, 161, 161, 247, 0),       // Punctuation
            rgb(181, 137, 0, 136, 0),         // Attribute
            rgb(38, 139, 210, 32, 0),         // Tag
            rgb(38, 139, 210, 32, 0),         // Property
            rgb(181, 137, 0, 136, ITALIC),    // Variable
            rgb(133, 153, 0, 100, 0),         // DiffAdd
            rgb(220, 50, 47, 160, 0),         // DiffDel
            rgb(88, 110, 117, 240, 0),        // DiffHunk
            rgb(38, 139, 210, 32, BOLD),      // Heading
            rgb(42, 161, 152, 37, UNDERLINE), // Link
        ],
        gutter: rgb(88, 110, 117, 240, 0),
        highlight_bg: rgb(7, 54, 66, 236, 0),
        git_mod: rgb(181, 137, 0, 136, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "Solarized (light)",
        aliases: "solarized-light,solarized light,solarizedlight",
        tokens: [
            rgb(101, 123, 131, 243, 0),       // Plain
            rgb(147, 161, 161, 247, ITALIC),  // Comment
            rgb(133, 153, 0, 100, 0),         // Keyword
            rgb(133, 153, 0, 100, BOLD),      // Control
            rgb(181, 137, 0, 136, 0),         // TypeName
            rgb(38, 139, 210, 32, 0),         // Function
            rgb(42, 161, 152, 37, 0),         // StringLit
            rgb(203, 75, 22, 166, 0),         // Escape
            rgb(211, 54, 130, 169, 0),        // Number
            rgb(203, 75, 22, 166, 0),         // Constant
            rgb(133, 153, 0, 100, 0),         // Operator
            rgb(88, 110, 117, 240, 0),        // Punctuation
            rgb(181, 137, 0, 136, 0),         // Attribute
            rgb(38, 139, 210, 32, 0),         // Tag
            rgb(38, 139, 210, 32, 0),         // Property
            rgb(181, 137, 0, 136, ITALIC),    // Variable
            rgb(133, 153, 0, 100, 0),         // DiffAdd
            rgb(220, 50, 47, 160, 0),         // DiffDel
            rgb(147, 161, 161, 247, 0),       // DiffHunk
            rgb(38, 139, 210, 32, BOLD),      // Heading
            rgb(42, 161, 152, 37, UNDERLINE), // Link
        ],
        gutter: rgb(147, 161, 161, 247, 0),
        highlight_bg: rgb(238, 232, 213, 254, 0),
        git_mod: rgb(181, 137, 0, 136, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "Gruvbox Dark",
        aliases: "gruvbox-dark,gruvboxdark,gruvbox",
        tokens: [
            rgb(235, 219, 178, 223, 0),         // Plain
            rgb(146, 131, 116, 245, ITALIC),    // Comment
            rgb(251, 73, 52, 203, 0),           // Keyword
            rgb(251, 73, 52, 203, BOLD),        // Control
            rgb(250, 189, 47, 214, 0),          // TypeName
            rgb(184, 187, 38, 142, 0),          // Function
            rgb(184, 187, 38, 142, 0),          // StringLit
            rgb(254, 128, 25, 208, 0),          // Escape
            rgb(211, 134, 155, 175, 0),         // Number
            rgb(211, 134, 155, 175, 0),         // Constant
            rgb(254, 128, 25, 208, 0),          // Operator
            rgb(235, 219, 178, 223, 0),         // Punctuation
            rgb(250, 189, 47, 214, 0),          // Attribute
            rgb(142, 192, 124, 108, 0),         // Tag
            rgb(131, 165, 152, 109, 0),         // Property
            rgb(131, 165, 152, 109, ITALIC),    // Variable
            rgb(184, 187, 38, 142, 0),          // DiffAdd
            rgb(251, 73, 52, 203, 0),           // DiffDel
            rgb(146, 131, 116, 245, 0),         // DiffHunk
            rgb(250, 189, 47, 214, BOLD),       // Heading
            rgb(131, 165, 152, 109, UNDERLINE), // Link
        ],
        gutter: rgb(146, 131, 116, 245, 0),
        highlight_bg: rgb(60, 56, 54, 237, 0),
        git_mod: rgb(250, 189, 47, 214, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "TokyoNight",
        aliases: "tokyo-night,tokyo night",
        tokens: [
            rgb(169, 177, 214, 146, 0),        // Plain
            rgb(86, 95, 137, 60, ITALIC),      // Comment
            rgb(187, 154, 247, 141, 0),        // Keyword
            rgb(187, 154, 247, 141, BOLD),     // Control
            rgb(42, 195, 222, 44, 0),          // TypeName
            rgb(122, 162, 247, 111, 0),        // Function
            rgb(158, 206, 106, 149, 0),        // StringLit
            rgb(137, 221, 255, 117, 0),        // Escape
            rgb(255, 158, 100, 215, 0),        // Number
            rgb(255, 158, 100, 215, 0),        // Constant
            rgb(137, 221, 255, 117, 0),        // Operator
            rgb(169, 177, 214, 146, 0),        // Punctuation
            rgb(187, 154, 247, 141, 0),        // Attribute
            rgb(247, 118, 142, 204, 0),        // Tag
            rgb(122, 162, 247, 111, 0),        // Property
            rgb(192, 202, 245, 189, ITALIC),   // Variable
            rgb(158, 206, 106, 149, 0),        // DiffAdd
            rgb(247, 118, 142, 204, 0),        // DiffDel
            rgb(86, 95, 137, 60, 0),           // DiffHunk
            rgb(122, 162, 247, 111, BOLD),     // Heading
            rgb(115, 218, 202, 79, UNDERLINE), // Link
        ],
        gutter: rgb(86, 95, 137, 60, 0),
        highlight_bg: rgb(41, 46, 66, 237, 0),
        git_mod: rgb(255, 158, 100, 215, 0),
        header_label: None,
        ansi_only: false,
    },
    Theme {
        name: "ansi",
        aliases: "ansi16,ansi-16",
        tokens: [
            ansi(37, 0),         // Plain
            ansi(90, ITALIC),    // Comment
            ansi(94, 0),         // Keyword
            ansi(94, BOLD),      // Control
            ansi(96, 0),         // TypeName
            ansi(92, 0),         // Function
            ansi(33, 0),         // StringLit
            ansi(95, 0),         // Escape
            ansi(95, 0),         // Number
            ansi(95, 0),         // Constant
            ansi(37, 0),         // Operator
            ansi(37, 0),         // Punctuation
            ansi(96, 0),         // Attribute
            ansi(94, 0),         // Tag
            ansi(96, 0),         // Property
            ansi(93, ITALIC),    // Variable
            ansi(32, 0),         // DiffAdd
            ansi(31, 0),         // DiffDel
            ansi(90, 0),         // DiffHunk
            ansi(97, BOLD),      // Heading
            ansi(96, UNDERLINE), // Link
        ],
        gutter: ansi(90, 0),
        highlight_bg: rgb(0, 0, 0, 0, UNDERLINE),
        git_mod: ansi(33, 0),
        header_label: None,
        ansi_only: true,
    },
    Theme {
        name: "1337",
        aliases: "leet",
        tokens: [
            rgb(0, 255, 0, 46, 0),           // Plain
            rgb(0, 204, 0, 40, ITALIC),      // Comment
            rgb(0, 255, 0, 46, BOLD),        // Keyword
            rgb(0, 255, 0, 46, BOLD),        // Control
            rgb(0, 255, 204, 51, 0),         // TypeName
            rgb(0, 255, 153, 48, 0),         // Function
            rgb(0, 255, 0, 46, 0),           // StringLit
            rgb(0, 255, 204, 51, 0),         // Escape
            rgb(0, 255, 204, 51, 0),         // Number
            rgb(0, 255, 153, 48, 0),         // Constant
            rgb(0, 255, 0, 46, 0),           // Operator
            rgb(0, 255, 0, 46, 0),           // Punctuation
            rgb(0, 255, 153, 48, 0),         // Attribute
            rgb(0, 255, 0, 46, BOLD),        // Tag
            rgb(0, 255, 204, 51, 0),         // Property
            rgb(0, 255, 0, 46, 0),           // Variable
            rgb(0, 255, 0, 46, 0),           // DiffAdd
            rgb(255, 0, 0, 196, 0),          // DiffDel
            rgb(0, 204, 0, 40, 0),           // DiffHunk
            rgb(0, 255, 0, 46, BOLD),        // Heading
            rgb(0, 255, 204, 51, UNDERLINE), // Link
        ],
        gutter: rgb(0, 204, 0, 40, 0),
        highlight_bg: rgb(0, 51, 0, 22, 0),
        git_mod: rgb(0, 255, 204, 51, 0),
        header_label: None,
        ansi_only: false,
    },
];

/// The theme `raw` names, by display name or alias.
pub fn resolve_theme(raw: Option<&str>) -> Option<&'static Theme> {
    let Some(raw) = raw else {
        return Some(&THEMES[0]);
    };
    theme_id(raw.trim_matches(is_ascii_space)).map(|i| &THEMES[i])
}

/// The index of the theme that `key` names exactly.
pub fn theme_id(key: &str) -> Option<usize> {
    THEMES
        .iter()
        .position(|t| key.eq_ignore_ascii_case(t.name) || list_has_ci(t.aliases, key.as_bytes()))
}

/// The theme names, one per line.
pub fn format_theme_list() -> String {
    THEMES.each_ref().map(|t| t.name).join("\n")
}

/// Reference RGB values in terminal index order (normal, then bright).
const ANSI16_RGB: [[u8; 3]; 16] = [
    [0, 0, 0],
    [128, 0, 0],
    [0, 128, 0],
    [128, 128, 0],
    [0, 0, 128],
    [128, 0, 128],
    [0, 128, 128],
    [192, 192, 192],
    [128, 128, 128],
    [255, 0, 0],
    [0, 255, 0],
    [255, 255, 0],
    [0, 0, 255],
    [255, 0, 255],
    [0, 255, 255],
    [255, 255, 255],
];

/// Only the ANSI theme stores SGR codes. An RGB theme's fallback is a palette index, even when
/// it happens to be a valid SGR number.
fn ansi16_fg(c: ThemeColor) -> usize {
    if c.flags & ANSI_ONLY != 0 && matches!(c.ansi256, 30..=37 | 90..=97) {
        return c.ansi256.into();
    }
    let sq = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
    let (best, _) = ANSI16_RGB
        .iter()
        .enumerate()
        .min_by_key(|(_, p)| sq(c.r, p[0]) + sq(c.g, p[1]) + sq(c.b, p[2]))
        .unwrap();
    if best < 8 { 30 + best } else { 90 + best - 8 }
}

fn push_color_params(out: &mut Vec<u8>, c: ThemeColor, depth: ColorDepth, background: bool) {
    if c.flags & ANSI_ONLY != 0 || depth == ColorDepth::Ansi16 {
        // Background SGR codes in both 16-color banks are ten above their foreground.
        push_num(out, ansi16_fg(c) + if background { 10 } else { 0 });
        return;
    }
    out.extend_from_slice(if background { b"48;" } else { b"38;" });
    if depth == ColorDepth::TrueColor {
        out.extend_from_slice(b"2;");
        push_num(out, c.r.into());
        out.push(b';');
        push_num(out, c.g.into());
        out.push(b';');
        push_num(out, c.b.into());
    } else {
        out.extend_from_slice(b"5;");
        push_num(out, c.ansi256.into());
    }
}

/// `ESC[0m`: reset every attribute and color.
pub fn push_sgr_reset(out: &mut Vec<u8>) {
    out.extend_from_slice(b"\x1b[0m");
}

/// Select foreground color `c` with its style bits, keeping other attributes.
pub fn push_sgr_color(out: &mut Vec<u8>, c: ThemeColor, depth: ColorDepth) {
    out.extend_from_slice(b"\x1b[");
    push_flags(out, c.flags);
    push_color_params(out, c, depth, false);
    out.push(b'm');
}

fn push_flags(out: &mut Vec<u8>, flags: u8) {
    for (bit, code) in [(BOLD, b"1;"), (ITALIC, b"3;"), (UNDERLINE, b"4;")] {
        if flags & bit != 0 {
            out.extend_from_slice(code);
        }
    }
}

/// Select background color `c`; an underline color (the `ansi` theme's highlight) underlines.
pub fn push_sgr_bg(out: &mut Vec<u8>, c: ThemeColor, depth: ColorDepth) {
    if c.flags & UNDERLINE != 0 {
        out.extend_from_slice(b"\x1b[4m");
        return;
    }
    out.extend_from_slice(b"\x1b[");
    push_color_params(out, c, depth, true);
    out.push(b'm');
}

/// A token escape starts at `0`, so bold or italic never bleeds into the next token.
pub fn push_sgr_token(out: &mut Vec<u8>, c: ThemeColor, depth: ColorDepth) {
    out.extend_from_slice(b"\x1b[0;");
    push_flags(out, c.flags);
    push_color_params(out, c, depth, false);
    out.push(b'm');
}

/// The highlight background (or underline) and the token foreground in one sequence.
fn push_sgr_token_hl(out: &mut Vec<u8>, theme: &Theme, c: ThemeColor, depth: ColorDepth) {
    out.extend_from_slice(b"\x1b[0;");
    if theme.ansi_only || theme.highlight_bg.flags & UNDERLINE != 0 {
        out.push(b'4');
    } else {
        push_color_params(out, theme.highlight_bg, depth, true);
    }
    out.push(b';');
    push_flags(out, c.flags);
    push_color_params(out, c, depth, false);
    out.push(b'm');
}

/// Tables by token kind are padded to a power of two, so masking an index replaces its check.
pub const KIND_SLOTS: usize = 32;

/// Every escape one (theme, depth) pair paints. A plain token escape is at most 28 bytes and
/// sits in a 32-byte slot at `kind << 5`, so the emitters can copy a whole slot.
pub struct ThemeSgr {
    pub bytes: [u8; KIND_SLOTS * 32],
    pub len: [u8; KIND_SLOTS],
    hl: Vec<Vec<u8>>,
    /// The smallest kind with an identical color: such escapes are interchangeable.
    pub color_id: [u8; KIND_SLOTS],
    pub underline_mask: u32,
    pub line_number: Vec<u8>,
    pub gutter: Vec<u8>,
}

impl ThemeSgr {
    /// The escapes of an uncolored run, which never reads them.
    pub fn none() -> Self {
        ThemeSgr {
            bytes: [0; KIND_SLOTS * 32],
            len: [0; KIND_SLOTS],
            hl: Vec::new(),
            color_id: [0; KIND_SLOTS],
            underline_mask: 0,
            line_number: Vec::new(),
            gutter: Vec::new(),
        }
    }

    /// The escape of a token on a highlighted line.
    pub fn hl(&self, idx: usize) -> &[u8] {
        &self.hl[idx]
    }

    pub fn has_underline(&self, idx: usize) -> bool {
        self.underline_mask & (1 << idx) != 0
    }
}

pub fn bake_theme_sgr(theme: &Theme, depth: ColorDepth) -> ThemeSgr {
    let mut sgr = ThemeSgr::none();
    for (i, &color) in theme.tokens.iter().enumerate() {
        let mut tmp = Vec::new();
        push_sgr_token(&mut tmp, color, depth);
        sgr.bytes[i << 5..][..tmp.len()].copy_from_slice(&tmp);
        sgr.len[i] = tmp.len() as u8;
        let mut hl = Vec::new();
        push_sgr_token_hl(&mut hl, theme, color, depth);
        sgr.hl.push(hl);
        sgr.color_id[i] = theme.tokens.iter().position(|c| *c == color).unwrap() as u8;
        if color.flags & UNDERLINE != 0 {
            sgr.underline_mask |= 1 << i;
        }
    }
    push_sgr_color(&mut sgr.line_number, theme.gutter, depth);
    push_sgr_color(&mut sgr.gutter, theme.gutter, depth);
    sgr
}
