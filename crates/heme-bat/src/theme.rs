//! `apps/bbat/theme.blood`.
use crate::*;

// Built-in color themes, and the SGR escapes that paint them.
//
// Every palette is indexed by `token_kind_idx` (`types.blood`), so the twenty-one `tokens`
// entries below always read in this order:
//
//   0  Plain          5  Function      10 Operator      15 Variable      20 Link
//   1  Comment        6  StringLit     11 Punctuation   16 DiffAdd
//   2  Keyword        7  Escape        12 Attribute     17 DiffDel
//   3  Control        8  Number        13 Tag           18 DiffHunk
//   4  TypeName       9  Constant      14 Property      19 Heading
//
// Emission is zero-allocation: an escape is written straight into the caller's `Bytes` with
// `push_bytes`/`push_byte`/`push_u64`, never through a temporary `str`.
/// The twelve built-in themes. `bat`'s default is `MonokaiExtended`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
MonokaiExtended,
OneHalfDark,
OneHalfLight,
GitHub,
Nord,
Dracula,
SolarizedDark,
SolarizedLight,
GruvboxDark,
TokyoNight,
Ansi,
Leet,
}

/// One built-in theme's whole identity: its typed tag, its display name and its `bat`-style
/// aliases. [[THEMES]] is the only theme table, so a name and an alias are each spelled once and
/// `--list-themes` reads the same order the lookup does.
#[derive(Debug)]
pub struct ThemeSpec {
pub theme: Theme,
pub name: &'static str,
pub aliases: &'static str,
}

pub const THEMES: [ThemeSpec; 12] = [ThemeSpec { theme: Theme::MonokaiExtended, name: "Monokai Extended", aliases: "default,dark,monokai,monokai-extended,monokaiextended" }, ThemeSpec { theme: Theme::OneHalfDark, name: "OneHalfDark", aliases: "onehalf-dark,one-half-dark,one half dark" }, ThemeSpec { theme: Theme::OneHalfLight, name: "OneHalfLight", aliases: "onehalf-light,one-half-light,one half light" }, ThemeSpec { theme: Theme::GitHub, name: "GitHub", aliases: "light,github-light,github light" }, ThemeSpec { theme: Theme::Nord, name: "Nord", aliases: "nord-dark" }, ThemeSpec { theme: Theme::Dracula, name: "Dracula", aliases: "dracula-dark" }, ThemeSpec { theme: Theme::SolarizedDark, name: "Solarized (dark)", aliases: "solarized-dark,solarized dark,solarizeddark,solarized" }, ThemeSpec { theme: Theme::SolarizedLight, name: "Solarized (light)", aliases: "solarized-light,solarized light,solarizedlight" }, ThemeSpec { theme: Theme::GruvboxDark, name: "Gruvbox Dark", aliases: "gruvbox-dark,gruvboxdark,gruvbox" }, ThemeSpec { theme: Theme::TokyoNight, name: "TokyoNight", aliases: "tokyo-night,tokyo night" }, ThemeSpec { theme: Theme::Ansi, name: "ansi", aliases: "ansi16,ansi-16" }, ThemeSpec { theme: Theme::Leet, name: "1337", aliases: "leet" }];

/// An RGB color with its nearest ANSI-256 code and its style bitflags.
#[inline]
pub(crate) fn rgb(r: u8, g: u8, b: u8, ansi256: u8, flags: u8) -> ThemeColor {
ThemeColor { r, g, b, ansi256, flags }
}

/// A color that only ever renders as an ANSI-16/ANSI-256 SGR code: `bat`'s `ansi` theme.
#[inline]
pub(crate) fn ansi(code: u8, flags: u8) -> ThemeColor {
ThemeColor { r: 0, g: 0, b: 0, ansi256: code, flags: flags | COLOR_ANSI_ONLY }
}

pub(crate) fn make_palette(tokens: [ThemeColor; 21], gutter: ThemeColor, highlight_bg: ThemeColor, git_mod: ThemeColor, ansi_only: bool) -> ThemePalette {
ThemePalette { tokens, gutter, line_number: gutter, header_label: ThemeColor { r: gutter.r, g: gutter.g, b: gutter.b, ansi256: gutter.ansi256, flags: gutter.flags | COLOR_BOLD }, header_value: tokens[0], highlight_bg, git_add: tokens[16], git_mod, git_del: tokens[17], ansi_only }
}

/// Monokai Extended: `bat`'s default. Vibrant pink keywords, green functions, warm grey comments.
pub(crate) fn monokai_extended_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(248, 248, 242, 255, 0), rgb(117, 113, 94, 242, COLOR_ITALIC), rgb(249, 38, 114, 197, 0), rgb(249, 38, 114, 197, COLOR_BOLD), rgb(102, 217, 239, 81, COLOR_ITALIC), rgb(166, 226, 46, 148, 0), rgb(230, 219, 116, 186, 0), rgb(174, 129, 255, 141, 0), rgb(174, 129, 255, 141, 0), rgb(174, 129, 255, 141, 0), rgb(249, 38, 114, 197, 0), rgb(248, 248, 242, 255, 0), rgb(166, 226, 46, 148, 0), rgb(249, 38, 114, 197, 0), rgb(102, 217, 239, 81, 0), rgb(253, 151, 31, 208, COLOR_ITALIC), rgb(166, 226, 46, 148, 0), rgb(249, 38, 114, 197, 0), rgb(117, 113, 94, 242, 0), rgb(166, 226, 46, 148, COLOR_BOLD), rgb(102, 217, 239, 81, COLOR_UNDERLINE)], rgb(148, 148, 148, 246, 0), rgb(48, 48, 48, 236, 0), rgb(230, 219, 116, 186, 0), false)
}

/// OneHalfDark: Atom One Dark in `bat`'s naming.
pub(crate) fn one_half_dark_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(220, 223, 228, 253, 0), rgb(92, 99, 112, 241, COLOR_ITALIC), rgb(198, 120, 221, 170, 0), rgb(198, 120, 221, 170, COLOR_BOLD), rgb(229, 192, 123, 180, 0), rgb(97, 175, 239, 75, 0), rgb(152, 195, 121, 114, 0), rgb(86, 182, 194, 80, 0), rgb(209, 154, 102, 173, 0), rgb(209, 154, 102, 173, 0), rgb(86, 182, 194, 80, 0), rgb(171, 178, 191, 145, 0), rgb(209, 154, 102, 173, 0), rgb(224, 108, 117, 168, 0), rgb(224, 108, 117, 168, 0), rgb(224, 108, 117, 168, COLOR_ITALIC), rgb(152, 195, 121, 114, 0), rgb(224, 108, 117, 168, 0), rgb(92, 99, 112, 241, 0), rgb(229, 192, 123, 180, COLOR_BOLD), rgb(97, 175, 239, 75, COLOR_UNDERLINE)], rgb(92, 99, 112, 241, 0), rgb(44, 49, 60, 236, 0), rgb(229, 192, 123, 180, 0), false)
}

/// OneHalfLight: Atom One Light, the light sibling of OneHalfDark.
pub(crate) fn one_half_light_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(56, 58, 66, 238, 0), rgb(160, 161, 167, 247, COLOR_ITALIC), rgb(166, 38, 164, 127, 0), rgb(166, 38, 164, 127, COLOR_BOLD), rgb(193, 132, 1, 136, 0), rgb(64, 120, 242, 69, 0), rgb(80, 161, 79, 71, 0), rgb(1, 132, 188, 31, 0), rgb(152, 104, 1, 94, 0), rgb(152, 104, 1, 94, 0), rgb(1, 132, 188, 31, 0), rgb(56, 58, 66, 238, 0), rgb(152, 104, 1, 94, 0), rgb(228, 86, 73, 167, 0), rgb(228, 86, 73, 167, 0), rgb(228, 86, 73, 167, COLOR_ITALIC), rgb(80, 161, 79, 71, 0), rgb(228, 86, 73, 167, 0), rgb(160, 161, 167, 247, 0), rgb(193, 132, 1, 136, COLOR_BOLD), rgb(64, 120, 242, 69, COLOR_UNDERLINE)], rgb(160, 161, 167, 247, 0), rgb(229, 229, 230, 254, 0), rgb(193, 132, 1, 136, 0), false)
}

/// GitHub: the github.com light code palette.
pub(crate) fn github_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(36, 41, 46, 238, 0), rgb(106, 115, 125, 244, COLOR_ITALIC), rgb(215, 58, 73, 167, 0), rgb(215, 58, 73, 167, COLOR_BOLD), rgb(111, 66, 193, 97, 0), rgb(111, 66, 193, 97, 0), rgb(3, 47, 98, 24, 0), rgb(0, 92, 197, 26, 0), rgb(0, 92, 197, 26, 0), rgb(0, 92, 197, 26, 0), rgb(215, 58, 73, 167, 0), rgb(36, 41, 46, 238, 0), rgb(111, 66, 193, 97, 0), rgb(34, 134, 58, 35, 0), rgb(0, 92, 197, 26, 0), rgb(227, 98, 9, 166, COLOR_ITALIC), rgb(34, 134, 58, 35, 0), rgb(179, 29, 40, 124, 0), rgb(106, 115, 125, 244, 0), rgb(0, 92, 197, 26, COLOR_BOLD), rgb(3, 102, 214, 32, COLOR_UNDERLINE)], rgb(106, 115, 125, 244, 0), rgb(255, 251, 204, 230, 0), rgb(227, 98, 9, 166, 0), false)
}

/// Nord: arctic blues and frost on a polar-night background.
pub(crate) fn nord_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
let mut p: ThemePalette = make_palette([rgb(216, 222, 233, 253, 0), rgb(97, 110, 136, 242, COLOR_ITALIC), rgb(129, 161, 193, 110, 0), rgb(129, 161, 193, 110, COLOR_BOLD), rgb(143, 188, 187, 109, 0), rgb(136, 192, 208, 116, 0), rgb(163, 190, 140, 144, 0), rgb(235, 203, 139, 186, 0), rgb(180, 142, 173, 139, 0), rgb(180, 142, 173, 139, 0), rgb(129, 161, 193, 110, 0), rgb(236, 239, 244, 255, 0), rgb(143, 188, 187, 109, 0), rgb(129, 161, 193, 110, 0), rgb(136, 192, 208, 116, 0), rgb(216, 222, 233, 253, COLOR_ITALIC), rgb(163, 190, 140, 144, 0), rgb(191, 97, 106, 167, 0), rgb(97, 110, 136, 242, 0), rgb(136, 192, 208, 116, COLOR_BOLD), rgb(136, 192, 208, 116, COLOR_UNDERLINE)], rgb(76, 86, 106, 240, 0), rgb(59, 66, 82, 237, 0), rgb(235, 203, 139, 222, 0), false);
p.header_label = rgb(97, 110, 136, 242, COLOR_BOLD);
p
}

/// Dracula: the classic night palette, pink keywords and lavender numbers.
pub(crate) fn dracula_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(248, 248, 242, 255, 0), rgb(98, 114, 164, 61, COLOR_ITALIC), rgb(255, 121, 198, 212, 0), rgb(255, 121, 198, 212, COLOR_BOLD), rgb(139, 233, 253, 117, COLOR_ITALIC), rgb(80, 250, 123, 84, 0), rgb(241, 250, 140, 228, 0), rgb(255, 121, 198, 212, 0), rgb(189, 147, 249, 141, 0), rgb(189, 147, 249, 141, 0), rgb(255, 121, 198, 212, 0), rgb(248, 248, 242, 255, 0), rgb(80, 250, 123, 84, 0), rgb(255, 121, 198, 212, 0), rgb(139, 233, 253, 117, 0), rgb(255, 184, 108, 215, COLOR_ITALIC), rgb(80, 250, 123, 84, 0), rgb(255, 85, 85, 203, 0), rgb(98, 114, 164, 61, 0), rgb(189, 147, 249, 141, COLOR_BOLD), rgb(139, 233, 253, 117, COLOR_UNDERLINE)], rgb(98, 114, 164, 61, 0), rgb(68, 71, 90, 238, 0), rgb(241, 250, 140, 228, 0), false)
}

/// Solarized (dark): Ethan Schoonover's dark solarized base.
pub(crate) fn solarized_dark_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(131, 148, 150, 246, 0), rgb(88, 110, 117, 240, COLOR_ITALIC), rgb(133, 153, 0, 100, 0), rgb(133, 153, 0, 100, COLOR_BOLD), rgb(181, 137, 0, 136, 0), rgb(38, 139, 210, 32, 0), rgb(42, 161, 152, 37, 0), rgb(203, 75, 22, 166, 0), rgb(211, 54, 130, 169, 0), rgb(203, 75, 22, 166, 0), rgb(133, 153, 0, 100, 0), rgb(147, 161, 161, 247, 0), rgb(181, 137, 0, 136, 0), rgb(38, 139, 210, 32, 0), rgb(38, 139, 210, 32, 0), rgb(181, 137, 0, 136, COLOR_ITALIC), rgb(133, 153, 0, 100, 0), rgb(220, 50, 47, 160, 0), rgb(88, 110, 117, 240, 0), rgb(38, 139, 210, 32, COLOR_BOLD), rgb(42, 161, 152, 37, COLOR_UNDERLINE)], rgb(88, 110, 117, 240, 0), rgb(7, 54, 66, 236, 0), rgb(181, 137, 0, 136, 0), false)
}

/// Solarized (light): the same accents on the light solarized base.
pub(crate) fn solarized_light_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(101, 123, 131, 243, 0), rgb(147, 161, 161, 247, COLOR_ITALIC), rgb(133, 153, 0, 100, 0), rgb(133, 153, 0, 100, COLOR_BOLD), rgb(181, 137, 0, 136, 0), rgb(38, 139, 210, 32, 0), rgb(42, 161, 152, 37, 0), rgb(203, 75, 22, 166, 0), rgb(211, 54, 130, 169, 0), rgb(203, 75, 22, 166, 0), rgb(133, 153, 0, 100, 0), rgb(88, 110, 117, 240, 0), rgb(181, 137, 0, 136, 0), rgb(38, 139, 210, 32, 0), rgb(38, 139, 210, 32, 0), rgb(181, 137, 0, 136, COLOR_ITALIC), rgb(133, 153, 0, 100, 0), rgb(220, 50, 47, 160, 0), rgb(147, 161, 161, 247, 0), rgb(38, 139, 210, 32, COLOR_BOLD), rgb(42, 161, 152, 37, COLOR_UNDERLINE)], rgb(147, 161, 161, 247, 0), rgb(238, 232, 213, 254, 0), rgb(181, 137, 0, 136, 0), false)
}

/// Gruvbox Dark: retro groove, warm background and saturated accents.
pub(crate) fn gruvbox_dark_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(235, 219, 178, 223, 0), rgb(146, 131, 116, 245, COLOR_ITALIC), rgb(251, 73, 52, 203, 0), rgb(251, 73, 52, 203, COLOR_BOLD), rgb(250, 189, 47, 214, 0), rgb(184, 187, 38, 142, 0), rgb(184, 187, 38, 142, 0), rgb(254, 128, 25, 208, 0), rgb(211, 134, 155, 175, 0), rgb(211, 134, 155, 175, 0), rgb(254, 128, 25, 208, 0), rgb(235, 219, 178, 223, 0), rgb(250, 189, 47, 214, 0), rgb(142, 192, 124, 108, 0), rgb(131, 165, 152, 109, 0), rgb(131, 165, 152, 109, COLOR_ITALIC), rgb(184, 187, 38, 142, 0), rgb(251, 73, 52, 203, 0), rgb(146, 131, 116, 245, 0), rgb(250, 189, 47, 214, COLOR_BOLD), rgb(131, 165, 152, 109, COLOR_UNDERLINE)], rgb(146, 131, 116, 245, 0), rgb(60, 56, 54, 237, 0), rgb(250, 189, 47, 214, 0), false)
}

/// TokyoNight: neon on a deep indigo night.
pub(crate) fn tokyonight_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(169, 177, 214, 146, 0), rgb(86, 95, 137, 60, COLOR_ITALIC), rgb(187, 154, 247, 141, 0), rgb(187, 154, 247, 141, COLOR_BOLD), rgb(42, 195, 222, 44, 0), rgb(122, 162, 247, 111, 0), rgb(158, 206, 106, 149, 0), rgb(137, 221, 255, 117, 0), rgb(255, 158, 100, 215, 0), rgb(255, 158, 100, 215, 0), rgb(137, 221, 255, 117, 0), rgb(169, 177, 214, 146, 0), rgb(187, 154, 247, 141, 0), rgb(247, 118, 142, 204, 0), rgb(122, 162, 247, 111, 0), rgb(192, 202, 245, 189, COLOR_ITALIC), rgb(158, 206, 106, 149, 0), rgb(247, 118, 142, 204, 0), rgb(86, 95, 137, 60, 0), rgb(122, 162, 247, 111, COLOR_BOLD), rgb(115, 218, 202, 79, COLOR_UNDERLINE)], rgb(86, 95, 137, 60, 0), rgb(41, 46, 66, 237, 0), rgb(255, 158, 100, 215, 0), false)
}

/// `ansi`: sixteen-color terminals get pure SGR codes, and `-H` paints with underline instead of a
/// background, exactly like `bat`'s own `ansi` theme.
pub(crate) fn ansi_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([ansi(37, 0), ansi(90, COLOR_ITALIC), ansi(94, 0), ansi(94, COLOR_BOLD), ansi(96, 0), ansi(92, 0), ansi(33, 0), ansi(95, 0), ansi(95, 0), ansi(95, 0), ansi(37, 0), ansi(37, 0), ansi(96, 0), ansi(94, 0), ansi(96, 0), ansi(93, COLOR_ITALIC), ansi(32, 0), ansi(31, 0), ansi(90, 0), ansi(97, COLOR_BOLD), ansi(96, COLOR_UNDERLINE)], ansi(90, 0), ThemeColor { r: 0, g: 0, b: 0, ansi256: 0, flags: COLOR_UNDERLINE }, ansi(33, 0), true)
}

/// `1337`: green-on-black terminal hacker.
pub(crate) fn leet_palette() -> ThemePalette {
// 0  Plain
// 1  Comment
// 2  Keyword
// 3  Control
// 4  TypeName
// 5  Function
// 6  StringLit
// 7  Escape
// 8  Number
// 9  Constant
// 10 Operator
// 11 Punctuation
// 12 Attribute
// 13 Tag
// 14 Property
// 15 Variable
// 16 DiffAdd
// 17 DiffDel
// 18 DiffHunk
// 19 Heading
// 20 Link
make_palette([rgb(0, 255, 0, 46, 0), rgb(0, 204, 0, 40, COLOR_ITALIC), rgb(0, 255, 0, 46, COLOR_BOLD), rgb(0, 255, 0, 46, COLOR_BOLD), rgb(0, 255, 204, 51, 0), rgb(0, 255, 153, 48, 0), rgb(0, 255, 0, 46, 0), rgb(0, 255, 204, 51, 0), rgb(0, 255, 204, 51, 0), rgb(0, 255, 153, 48, 0), rgb(0, 255, 0, 46, 0), rgb(0, 255, 0, 46, 0), rgb(0, 255, 153, 48, 0), rgb(0, 255, 0, 46, COLOR_BOLD), rgb(0, 255, 204, 51, 0), rgb(0, 255, 0, 46, 0), rgb(0, 255, 0, 46, 0), rgb(255, 0, 0, 196, 0), rgb(0, 204, 0, 40, 0), rgb(0, 255, 0, 46, COLOR_BOLD), rgb(0, 255, 204, 51, COLOR_UNDERLINE)], rgb(0, 204, 0, 40, 0), rgb(0, 51, 0, 22, 0), rgb(0, 255, 204, 51, 0), false)
}

/// The palette for `theme`, the one dispatch point: [[THEMES]] names and aliases a theme, this
/// match paints it. Exhaustive, so a new theme cannot silently fall back to another palette.
pub fn theme_palette(theme: Theme) -> ThemePalette {
match theme {
Theme::MonokaiExtended => monokai_extended_palette(),
Theme::OneHalfDark => one_half_dark_palette(),
Theme::OneHalfLight => one_half_light_palette(),
Theme::GitHub => github_palette(),
Theme::Nord => nord_palette(),
Theme::Dracula => dracula_palette(),
Theme::SolarizedDark => solarized_dark_palette(),
Theme::SolarizedLight => solarized_light_palette(),
Theme::GruvboxDark => gruvbox_dark_palette(),
Theme::TokyoNight => tokyonight_palette(),
Theme::Ansi => ansi_palette(),
Theme::Leet => leet_palette(),
}
}

/// The built-in theme `key` names, by display name or `bat`-style alias. `.None` when nothing
/// matches.
pub fn theme_id(key: &str) -> Option<Theme> {
for spec in THEMES.iter() {
if key.eq_ignore_ascii_case(spec.name) || list_has_ci(spec.aliases, key.as_bytes()) {
return Some(spec.theme);
}
}
None
}

/// The palette for `--theme NAME` (`None` for the default), failing on an unknown name.
pub fn resolve_theme(name: &Option<Str>) -> Result<ThemePalette, Fault> {
let Some(raw) = name else {
return Ok(theme_palette(Theme::MonokaiExtended));
};
let key = rt::text::trim_view(raw);
match theme_id(key) {
Some(theme) => Ok(theme_palette(theme)),
None => Err(Fault::UnknownTheme(rt::owned(&raw))),
}
}

/// The twelve built-in theme names, one per line, ready for `--list-themes`.
pub fn format_theme_list() -> Str {
let mut out: Str = Str::new();
let mut first: bool = true;
for spec in THEMES.iter() {
if !first {
rt::text::push_byte(&mut out, b'\n');
}
out.push_str(spec.name);
first = false;
}
out
}

/// `ESC[0m`: reset every attribute and color.
pub fn push_sgr_reset(out: &mut Bytes) {
rt::push_bytes(out, b"\x1b[0m");
}

/// Reference RGB values in terminal index order (normal, then bright).
pub(crate) const ANSI16_RGB: [[u8; 3]; 16] = [[0, 0, 0], [128, 0, 0], [0, 128, 0], [128, 128, 0], [0, 0, 128], [128, 0, 128], [0, 128, 128], [192, 192, 192], [128, 128, 128], [255, 0, 0], [0, 255, 0], [255, 255, 0], [0, 0, 255], [255, 0, 255], [0, 255, 255], [255, 255, 255]];

/// Only the ANSI theme stores SGR codes. An RGB theme's fallback is a palette
/// index, even when it happens to be a valid SGR number.
pub(crate) fn ansi16_fg(c: ThemeColor) -> u64 {
let code = c.ansi256 as u64;
if (c.flags & COLOR_ANSI_ONLY) != 0 && ((code >= 30 && code <= 37) || (code >= 90 && code <= 97)) {
return code;
}
let mut best: u64 = 0;
let mut distance = i32::MAX;
for i in 0..ANSI16_RGB.len() as u64 {
let ref_rgb = ANSI16_RGB[i as usize];
let dr = c.r as i32 - ref_rgb[0] as i32;
let dg = c.g as i32 - ref_rgb[1] as i32;
let db = c.b as i32 - ref_rgb[2] as i32;
let d = dr * dr + dg * dg + db * db;
if d < distance {
best = i;
distance = d;
}
}
if best < 8 {
30 + best
} else {
90 + (best - 8)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SgrPlane {
Foreground,
Background,
}

/// Background SGR codes in both 16-color banks are ten above their foreground.
pub(crate) fn push_color_params(out: &mut Bytes, c: ThemeColor, depth: ColorDepth, plane: SgrPlane) {
if (c.flags & COLOR_ANSI_ONLY) != 0 || matches!(depth, ColorDepth::Ansi16) {
let fg = ansi16_fg(c);
rt::bytes::bytes_::push_u64(out, if plane == SgrPlane::Background {
fg + 10
} else {
fg
});
return;
}
if plane == SgrPlane::Background {
rt::push_bytes(out, b"48;");
} else {
rt::push_bytes(out, b"38;");
}
if matches!(depth, ColorDepth::TrueColor) {
rt::push_bytes(out, b"2;");
rt::bytes::bytes_::push_u64(out, c.r as u64);
rt::push_byte(out, b';');
rt::bytes::bytes_::push_u64(out, c.g as u64);
rt::push_byte(out, b';');
rt::bytes::bytes_::push_u64(out, c.b as u64);
} else {
rt::push_bytes(out, b"5;");
rt::bytes::bytes_::push_u64(out, c.ansi256 as u64);
}
}

/// One escape that selects foreground color `c`, with its bold/italic/underline bits.
pub fn push_sgr_color(out: &mut Bytes, c: ThemeColor, depth: ColorDepth) {
rt::push_bytes(out, b"\x1b[");
let mut sep: bool = false;
if (c.flags & COLOR_BOLD) != 0 {
rt::push_bytes(out, b"1");
sep = true;
}
if (c.flags & COLOR_ITALIC) != 0 {
if sep {
rt::push_byte(out, b';');
}
rt::push_bytes(out, b"3");
sep = true;
}
if (c.flags & COLOR_UNDERLINE) != 0 {
if sep {
rt::push_byte(out, b';');
}
rt::push_bytes(out, b"4");
sep = true;
}
if sep {
rt::push_byte(out, b';');
}
push_color_params(out, c, depth, SgrPlane::Foreground);
rt::push_byte(out, b'm');
}

/// One escape that selects background color `c`: `ESC[4m` when the color is underline-based
/// (the `ansi` theme's highlight), else `48;…`.
pub fn push_sgr_bg(out: &mut Bytes, c: ThemeColor, depth: ColorDepth) {
if (c.flags & COLOR_UNDERLINE) != 0 {
rt::push_bytes(out, b"\x1b[4m");
return;
}
rt::push_bytes(out, b"\x1b[");
push_color_params(out, c, depth, SgrPlane::Background);
rt::push_byte(out, b'm');
}

/// One escape for token color `c` as plain foreground text. It starts at `0` so a bold or italic
/// token never bleeds into the plain token after it.
pub fn push_sgr_token(out: &mut Bytes, c: ThemeColor, depth: ColorDepth) {
rt::push_bytes(out, b"\x1b[0;");
if (c.flags & COLOR_BOLD) != 0 {
rt::push_bytes(out, b"1;");
}
if (c.flags & COLOR_ITALIC) != 0 {
rt::push_bytes(out, b"3;");
}
if (c.flags & COLOR_UNDERLINE) != 0 {
rt::push_bytes(out, b"4;");
}
push_color_params(out, c, depth, SgrPlane::Foreground);
rt::push_byte(out, b'm');
}

/// One escape for token color `c` on a highlighted line: the highlight background and the token
/// foreground in a single sequence, or underline plus foreground for the `ansi` theme.
pub(crate) fn push_sgr_token_hl(out: &mut Bytes, palette: ThemePalette, c: ThemeColor, depth: ColorDepth) {
rt::push_bytes(out, b"\x1b[0;");
if palette.ansi_only || (palette.highlight_bg.flags & COLOR_UNDERLINE) != 0 {
rt::push_bytes(out, b"4");
} else {
push_color_params(out, palette.highlight_bg, depth, SgrPlane::Background);
}
if (c.flags & COLOR_BOLD) != 0 {
rt::push_bytes(out, b";1");
}
if (c.flags & COLOR_ITALIC) != 0 {
rt::push_bytes(out, b";3");
}
if (c.flags & COLOR_UNDERLINE) != 0 {
rt::push_bytes(out, b";4");
}
rt::push_bytes(out, b";");
push_color_params(out, c, depth, SgrPlane::Foreground);
rt::push_byte(out, b'm');
}

/// Bake every SGR escape this palette paints at this depth into one `ThemeSgr`, once per file, so
/// painting a token is one offset read and one `push_bytes` instead of three `push_u64` calls.
/// `color_id` coalesces kinds that share a `ThemeColor` (`Plain` and `Punctuation` in most
/// themes) onto the smallest such kind, so their escapes are interchangeable.
pub fn bake_theme_sgr(palette: ThemePalette, depth: ColorDepth) -> ThemeSgr {
let mut sgr = ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 };
let mut tmp: Bytes = Bytes::with_capacity(64);
let mut hl_pos: u64 = 0;
for i in 0..TOKEN_KIND_COUNT {
let color: ThemeColor = palette.tokens[i as usize];
tmp.clear();
push_sgr_token(&mut tmp, color, depth);
let n: u64 = tmp.len() as u64;
let slot: u64 = i << 5;
if n <= 32 {
sgr.off[i as usize] = slot as u16;
sgr.len[i as usize] = n as u8;
for k in 0..n {
sgr.bytes[(slot + k) as usize] = tmp[k as usize];
}
}
tmp.clear();
push_sgr_token_hl(&mut tmp, palette, color, depth);
let hn = tmp.len() as u64;
if hn <= sgr.hl_bytes.len() as u64 - hl_pos && hn <= u8::MAX as u64 {
sgr.hl_off[i as usize] = hl_pos as u16;
sgr.hl_len[i as usize] = hn as u8;
for k in 0..hn {
sgr.hl_bytes[(hl_pos + k) as usize] = tmp[k as usize];
}
hl_pos += hn;
}
let mut first: u8 = i as u8;
let mut j: u64 = 0;
while j < i {
if palette.tokens[j as usize] == color {
first = j as u8;
break;
}
j += 1;
}
sgr.color_id[i as usize] = first;
let ul: bool = (color.flags & COLOR_UNDERLINE) != 0;
sgr.has_underline[i as usize] = ul;
if ul {
sgr.underline_mask = sgr.underline_mask | (1u32 << i as u32);
}
}
tmp.clear();
push_sgr_color(&mut tmp, palette.line_number, depth);
if tmp.len() <= 32 {
sgr.ln_len = tmp.len() as u64 as u8;
for k in 0..tmp.len() as u64 {
sgr.ln_bytes[k as usize] = tmp[k as usize];
}
}
tmp.clear();
push_sgr_color(&mut tmp, palette.gutter, depth);
if tmp.len() <= 32 {
sgr.gut_len = tmp.len() as u64 as u8;
for k in 0..tmp.len() as u64 {
sgr.gut_bytes[k as usize] = tmp[k as usize];
}
}
sgr
}

/// Write the token's pre-baked foreground escape.
#[inline]
pub fn push_baked_token(out: &mut Bytes, sgr: &ThemeSgr, kind: TokenKind) {
let idx: u64 = token_kind_idx(kind);
let start: u64 = sgr.off[idx as usize] as u64;
let n: u64 = sgr.len[idx as usize] as u64;
rt::push_bytes(out, &sgr.bytes[start as usize..(start + n) as usize]);
}

/// Write token `kind`'s pre-baked highlighted-line escape: highlight background and foreground
/// in the one sequence `push_sgr_token_hl` composes.
#[inline]
pub fn push_baked_token_hl(out: &mut Bytes, sgr: &ThemeSgr, kind: TokenKind) {
let idx: u64 = token_kind_idx(kind);
let start: u64 = sgr.hl_off[idx as usize] as u64;
let n: u64 = sgr.hl_len[idx as usize] as u64;
rt::push_bytes(out, &sgr.hl_bytes[start as usize..(start + n) as usize]);
}
