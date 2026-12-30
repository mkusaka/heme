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

#[derive(Debug)]
pub(crate) struct PaletteRow {
pub(crate) colors: [u64; 25],
pub(crate) ansi_only: bool,
}

// Packed `ThemeColor` table, one `0xRRGGBB_AA_FF` word per slot (`r`, `g`, `b`, `ansi256`,
// `flags`: 01 bold, 02 italic, 04 underline, 08 ansi-only, matching `COLOR_*` in `types.blood`).
// Slots 0..20 are `tokens` (order above); 21 gutter, 22 header_label, 23 highlight_bg, 24 git_mod.
pub(crate) const PALETTES: [PaletteRow; 12] = [PaletteRow { colors: [0xF8F8F2_FF_00, 0x75715E_F2_02, 0xF92672_C5_00, 0xF92672_C5_01, 0x66D9EF_51_02, 0xA6E22E_94_00, 0xE6DB74_BA_00, 0xAE81FF_8D_00, 0xAE81FF_8D_00, 0xAE81FF_8D_00, 0xF92672_C5_00, 0xF8F8F2_FF_00, 0xA6E22E_94_00, 0xF92672_C5_00, 0x66D9EF_51_00, 0xFD971F_D0_02, 0xA6E22E_94_00, 0xF92672_C5_00, 0x75715E_F2_00, 0xA6E22E_94_01, 0x66D9EF_51_04, 0x949494_F6_00, 0x949494_F6_01, 0x303030_EC_00, 0xE6DB74_BA_00], ansi_only: false }, PaletteRow { colors: [0xDCDFE4_FD_00, 0x5C6370_F1_02, 0xC678DD_AA_00, 0xC678DD_AA_01, 0xE5C07B_B4_00, 0x61AFEF_4B_00, 0x98C379_72_00, 0x56B6C2_50_00, 0xD19A66_AD_00, 0xD19A66_AD_00, 0x56B6C2_50_00, 0xABB2BF_91_00, 0xD19A66_AD_00, 0xE06C75_A8_00, 0xE06C75_A8_00, 0xE06C75_A8_02, 0x98C379_72_00, 0xE06C75_A8_00, 0x5C6370_F1_00, 0xE5C07B_B4_01, 0x61AFEF_4B_04, 0x5C6370_F1_00, 0x5C6370_F1_01, 0x2C313C_EC_00, 0xE5C07B_B4_00], ansi_only: false }, PaletteRow { colors: [0x383A42_EE_00, 0xA0A1A7_F7_02, 0xA626A4_7F_00, 0xA626A4_7F_01, 0xC18401_88_00, 0x4078F2_45_00, 0x50A14F_47_00, 0x0184BC_1F_00, 0x986801_5E_00, 0x986801_5E_00, 0x0184BC_1F_00, 0x383A42_EE_00, 0x986801_5E_00, 0xE45649_A7_00, 0xE45649_A7_00, 0xE45649_A7_02, 0x50A14F_47_00, 0xE45649_A7_00, 0xA0A1A7_F7_00, 0xC18401_88_01, 0x4078F2_45_04, 0xA0A1A7_F7_00, 0xA0A1A7_F7_01, 0xE5E5E6_FE_00, 0xC18401_88_00], ansi_only: false }, PaletteRow { colors: [0x24292E_EE_00, 0x6A737D_F4_02, 0xD73A49_A7_00, 0xD73A49_A7_01, 0x6F42C1_61_00, 0x6F42C1_61_00, 0x032F62_18_00, 0x005CC5_1A_00, 0x005CC5_1A_00, 0x005CC5_1A_00, 0xD73A49_A7_00, 0x24292E_EE_00, 0x6F42C1_61_00, 0x22863A_23_00, 0x005CC5_1A_00, 0xE36209_A6_02, 0x22863A_23_00, 0xB31D28_7C_00, 0x6A737D_F4_00, 0x005CC5_1A_01, 0x0366D6_20_04, 0x6A737D_F4_00, 0x6A737D_F4_01, 0xFFFBCC_E6_00, 0xE36209_A6_00], ansi_only: false }, PaletteRow { colors: [0xD8DEE9_FD_00, 0x616E88_F2_02, 0x81A1C1_6E_00, 0x81A1C1_6E_01, 0x8FBCBB_6D_00, 0x88C0D0_74_00, 0xA3BE8C_90_00, 0xEBCB8B_BA_00, 0xB48EAD_8B_00, 0xB48EAD_8B_00, 0x81A1C1_6E_00, 0xECEFF4_FF_00, 0x8FBCBB_6D_00, 0x81A1C1_6E_00, 0x88C0D0_74_00, 0xD8DEE9_FD_02, 0xA3BE8C_90_00, 0xBF616A_A7_00, 0x616E88_F2_00, 0x88C0D0_74_01, 0x88C0D0_74_04, 0x4C566A_F0_00, 0x616E88_F2_01, 0x3B4252_ED_00, 0xEBCB8B_DE_00], ansi_only: false }, PaletteRow { colors: [0xF8F8F2_FF_00, 0x6272A4_3D_02, 0xFF79C6_D4_00, 0xFF79C6_D4_01, 0x8BE9FD_75_02, 0x50FA7B_54_00, 0xF1FA8C_E4_00, 0xFF79C6_D4_00, 0xBD93F9_8D_00, 0xBD93F9_8D_00, 0xFF79C6_D4_00, 0xF8F8F2_FF_00, 0x50FA7B_54_00, 0xFF79C6_D4_00, 0x8BE9FD_75_00, 0xFFB86C_D7_02, 0x50FA7B_54_00, 0xFF5555_CB_00, 0x6272A4_3D_00, 0xBD93F9_8D_01, 0x8BE9FD_75_04, 0x6272A4_3D_00, 0x6272A4_3D_01, 0x44475A_EE_00, 0xF1FA8C_E4_00], ansi_only: false }, PaletteRow { colors: [0x839496_F6_00, 0x586E75_F0_02, 0x859900_64_00, 0x859900_64_01, 0xB58900_88_00, 0x268BD2_20_00, 0x2AA198_25_00, 0xCB4B16_A6_00, 0xD33682_A9_00, 0xCB4B16_A6_00, 0x859900_64_00, 0x93A1A1_F7_00, 0xB58900_88_00, 0x268BD2_20_00, 0x268BD2_20_00, 0xB58900_88_02, 0x859900_64_00, 0xDC322F_A0_00, 0x586E75_F0_00, 0x268BD2_20_01, 0x2AA198_25_04, 0x586E75_F0_00, 0x586E75_F0_01, 0x073642_EC_00, 0xB58900_88_00], ansi_only: false }, PaletteRow { colors: [0x657B83_F3_00, 0x93A1A1_F7_02, 0x859900_64_00, 0x859900_64_01, 0xB58900_88_00, 0x268BD2_20_00, 0x2AA198_25_00, 0xCB4B16_A6_00, 0xD33682_A9_00, 0xCB4B16_A6_00, 0x859900_64_00, 0x586E75_F0_00, 0xB58900_88_00, 0x268BD2_20_00, 0x268BD2_20_00, 0xB58900_88_02, 0x859900_64_00, 0xDC322F_A0_00, 0x93A1A1_F7_00, 0x268BD2_20_01, 0x2AA198_25_04, 0x93A1A1_F7_00, 0x93A1A1_F7_01, 0xEEE8D5_FE_00, 0xB58900_88_00], ansi_only: false }, PaletteRow { colors: [0xEBDBB2_DF_00, 0x928374_F5_02, 0xFB4934_CB_00, 0xFB4934_CB_01, 0xFABD2F_D6_00, 0xB8BB26_8E_00, 0xB8BB26_8E_00, 0xFE8019_D0_00, 0xD3869B_AF_00, 0xD3869B_AF_00, 0xFE8019_D0_00, 0xEBDBB2_DF_00, 0xFABD2F_D6_00, 0x8EC07C_6C_00, 0x83A598_6D_00, 0x83A598_6D_02, 0xB8BB26_8E_00, 0xFB4934_CB_00, 0x928374_F5_00, 0xFABD2F_D6_01, 0x83A598_6D_04, 0x928374_F5_00, 0x928374_F5_01, 0x3C3836_ED_00, 0xFABD2F_D6_00], ansi_only: false }, PaletteRow { colors: [0xA9B1D6_92_00, 0x565F89_3C_02, 0xBB9AF7_8D_00, 0xBB9AF7_8D_01, 0x2AC3DE_2C_00, 0x7AA2F7_6F_00, 0x9ECE6A_95_00, 0x89DDFF_75_00, 0xFF9E64_D7_00, 0xFF9E64_D7_00, 0x89DDFF_75_00, 0xA9B1D6_92_00, 0xBB9AF7_8D_00, 0xF7768E_CC_00, 0x7AA2F7_6F_00, 0xC0CAF5_BD_02, 0x9ECE6A_95_00, 0xF7768E_CC_00, 0x565F89_3C_00, 0x7AA2F7_6F_01, 0x73DACA_4F_04, 0x565F89_3C_00, 0x565F89_3C_01, 0x292E42_ED_00, 0xFF9E64_D7_00], ansi_only: false }, PaletteRow { ansi_only: true, colors: [0x000000_25_08, 0x000000_5A_0A, 0x000000_5E_08, 0x000000_5E_09, 0x000000_60_08, 0x000000_5C_08, 0x000000_21_08, 0x000000_5F_08, 0x000000_5F_08, 0x000000_5F_08, 0x000000_25_08, 0x000000_25_08, 0x000000_60_08, 0x000000_5E_08, 0x000000_60_08, 0x000000_5D_0A, 0x000000_20_08, 0x000000_1F_08, 0x000000_5A_08, 0x000000_61_09, 0x000000_60_0C, 0x000000_5A_08, 0x000000_5A_09, 0x000000_00_04, 0x000000_21_08] }, PaletteRow { colors: [0x00FF00_2E_00, 0x00CC00_28_02, 0x00FF00_2E_01, 0x00FF00_2E_01, 0x00FFCC_33_00, 0x00FF99_30_00, 0x00FF00_2E_00, 0x00FFCC_33_00, 0x00FFCC_33_00, 0x00FF99_30_00, 0x00FF00_2E_00, 0x00FF00_2E_00, 0x00FF99_30_00, 0x00FF00_2E_01, 0x00FFCC_33_00, 0x00FF00_2E_00, 0x00FF00_2E_00, 0xFF0000_C4_00, 0x00CC00_28_00, 0x00FF00_2E_01, 0x00FFCC_33_04, 0x00CC00_28_00, 0x00CC00_28_01, 0x003300_16_00, 0x00FFCC_33_00], ansi_only: false }];

#[inline]
pub(crate) fn decode_color(packed: u64) -> ThemeColor {
ThemeColor { r: ((packed >> 32) & 0xFF) as u8, g: ((packed >> 24) & 0xFF) as u8, b: ((packed >> 16) & 0xFF) as u8, ansi256: ((packed >> 8) & 0xFF) as u8, flags: (packed & 0xFF) as u8 }
}

pub(crate) fn decode_palette(row: &PaletteRow) -> ThemePalette {
let mut tokens: [ThemeColor; 21] = [decode_color(0); 21];
for i in 0..tokens.len() as u64 {
tokens[i as usize] = decode_color(row.colors[i as usize]);
}
let gutter = decode_color(row.colors[21]);
ThemePalette { tokens, gutter, line_number: gutter, header_label: decode_color(row.colors[22]), header_value: tokens[0], highlight_bg: decode_color(row.colors[23]), git_add: tokens[16], git_mod: decode_color(row.colors[24]), git_del: tokens[17], ansi_only: row.ansi_only }
}

/// The palette for `theme`, the one dispatch point: [[THEMES]] names and aliases a theme, this
/// match paints it. Exhaustive, so a new theme cannot silently fall back to another palette.
pub fn theme_palette(theme: Theme) -> ThemePalette {
let idx: u64 = match theme {
Theme::MonokaiExtended => 0,
Theme::OneHalfDark => 1,
Theme::OneHalfLight => 2,
Theme::GitHub => 3,
Theme::Nord => 4,
Theme::Dracula => 5,
Theme::SolarizedDark => 6,
Theme::SolarizedLight => 7,
Theme::GruvboxDark => 8,
Theme::TokyoNight => 9,
Theme::Ansi => 10,
Theme::Leet => 11,
};
decode_palette(&PALETTES[idx as usize])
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
if matches!(depth, ColorDepth::Mono) {
return;
}
if (c.flags & COLOR_ANSI_ONLY) != 0 || matches!(depth, ColorDepth::C16) {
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
match depth {
ColorDepth::Truecolor => {
rt::push_bytes(out, b"2;");
rt::bytes::bytes_::push_u64(out, c.r as u64);
rt::push_byte(out, b';');
rt::bytes::bytes_::push_u64(out, c.g as u64);
rt::push_byte(out, b';');
rt::bytes::bytes_::push_u64(out, c.b as u64);
},
ColorDepth::C256 => {
rt::push_bytes(out, b"5;");
rt::bytes::bytes_::push_u64(out, c.ansi256 as u64);
},
ColorDepth::Mono | ColorDepth::C16 => {},
}
}

/// One escape that selects foreground color `c`, with its bold/italic/underline bits.
/// Emits nothing for `std.sys.ColorDepth.Mono`.
pub fn push_sgr_color(out: &mut Bytes, c: ThemeColor, depth: ColorDepth) {
if matches!(depth, ColorDepth::Mono) {
return;
}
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
if matches!(depth, ColorDepth::Mono) {
return;
}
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
if matches!(depth, ColorDepth::Mono) {
return;
}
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
if matches!(depth, ColorDepth::Mono) {
return;
}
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
