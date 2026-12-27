//! What a terminal can do, from the environment first and then from its own replies.
use crate::input::Event;
use crate::text::WidthMethod;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Depth {
    Mono,
    C16,
    C256,
    True,
}

/// Which characters may draw parts of a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyphs {
    Octant,
    Block,
    Ascii,
}

impl Glyphs {
    fn named(s: &str) -> Option<Glyphs> {
        match s.to_ascii_lowercase().as_str() {
            "octant" => Some(Glyphs::Octant),
            "block" => Some(Glyphs::Block),
            "ascii" => Some(Glyphs::Ascii),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Unknown,
    Ghostty,
    Libghostty,
    Kitty,
    WezTerm,
    Foot,
    ITerm2,
    Tmux,
    Screen,
    Zellij,
    Alacritty,
    Vte,
    XTerm,
    XTermJs,
    VSCode,
    WindowsTerminal,
    AppleTerminal,
    Konsole,
    Rxvt,
}

impl Kind {
    /// The terminal that calls itself `name`.
    pub fn named(name: &str) -> Kind {
        match name.to_ascii_lowercase().as_str() {
            "vte" => Kind::Vte,
            "foot" => Kind::Foot,
            "tmux" => Kind::Tmux,
            "rxvt" | "urxvt" => Kind::Rxvt,
            "kitty" => Kind::Kitty,
            "xterm" => Kind::XTerm,
            "iterm2" | "iterm.app" => Kind::ITerm2,
            "screen" => Kind::Screen,
            "zellij" => Kind::Zellij,
            "vscode" => Kind::VSCode,
            "ghostty" => Kind::Ghostty,
            "wezterm" => Kind::WezTerm,
            "konsole" => Kind::Konsole,
            "xterm.js" => Kind::XTermJs,
            "alacritty" => Kind::Alacritty,
            "libghostty" => Kind::Libghostty,
            "apple_terminal" => Kind::AppleTerminal,
            "windows_terminal" | "windows terminal" => Kind::WindowsTerminal,
            _ => Kind::Unknown,
        }
    }

    /// Terminals known to draw octants and to repeat a character on request.
    pub(crate) fn is_modern(self) -> bool {
        matches!(
            self,
            Kind::Ghostty | Kind::Libghostty | Kind::Kitty | Kind::WezTerm
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mux {
    None,
    Tmux,
    Screen,
    Zellij,
}

/// Major, minor and patch numbers at the start of `s`.
pub(crate) fn version(s: &str) -> (u16, u16, u16) {
    let mut rest = s.strip_prefix("next-").unwrap_or(s);
    let mut parts = [0; 3];
    for (i, part) in parts.iter_mut().enumerate() {
        if i > 0 {
            let Some(tail) = rest.strip_prefix('.') else {
                break;
            };
            rest = tail;
        }
        let end = rest.find(|c: char| !c.is_ascii_digit());
        let (digits, tail) = rest.split_at(end.unwrap_or(rest.len()));
        rest = tail;
        match digits {
            "" if i == 0 => break,
            "" => {}
            _ => *part = digits.parse().unwrap_or(u16::MAX),
        }
    }
    parts.into()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Caps {
    pub depth: Depth,
    pub glyphs: Glyphs,
    glyphs_fixed: bool,
    /// Understands `REP`, which repeats the last character.
    pub rep: bool,
    /// Erases with the background colour.
    pub bce: bool,
    pub kitty_keyboard: bool,
    /// Loses track of the cursor after characters outside ASCII.
    pub explicit_pos: bool,
    pub width_method: WidthMethod,
    pub(crate) mux: Mux,
    pub kind: Kind,
    pub(crate) version: (u16, u16),
    /// The terminal named itself, so the environment no longer counts.
    named_itself: bool,
    remote: bool,
    pub(crate) in_screen: bool,
    tmux_inside: bool,
    wcwidth_hint: bool,
    grapheme_hint: bool,
    /// Reply to the question about mode 2027, grapheme clustering.
    pub(crate) mode_2027: Option<u8>,
    force_width: Option<WidthMethod>,
    force_truecolor: bool,
}

impl Caps {
    /// Reads the variables that `var` returns.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Caps {
        let set = |k: &str| var(k).is_some();
        let any = |keys: &[&str]| keys.iter().any(|k| set(k));
        let full = |k: &str| var(k).is_some_and(|v| !v.is_empty());
        let yes = |k: &str| var(k).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let term = var("TERM").unwrap_or_default();
        let color = var("COLORTERM").unwrap_or_default().to_ascii_lowercase();
        let remote = any(&["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY", "MOSH_CONNECTION"]);
        let force_truecolor = yes("OPENTUI_FORCE_TRUECOLOR") || yes("BLOOD_TERM_TRUECOLOR");
        let force_width = if any(&["BLOOD_TERM_NOZWJ", "OPENTUI_FORCE_NOZWJ"]) {
            Some(WidthMethod::NoZwj)
        } else if any(&["BLOOD_TERM_UNICODE", "OPENTUI_FORCE_UNICODE"]) {
            Some(WidthMethod::Unicode)
        } else if any(&["BLOOD_TERM_WCWIDTH", "OPENTUI_FORCE_WCWIDTH"]) {
            Some(WidthMethod::Wcwidth)
        } else {
            None
        };
        let has_tmux = full("TMUX");
        let has_zellij = any(&["ZELLIJ", "ZELLIJ_SESSION_NAME", "ZELLIJ_PANE_ID"]);
        let has_alacritty = any(&["ALACRITTY_SOCKET", "ALACRITTY_LOG"]);
        let dumb = term == "dumb";
        let in_screen = set("STY") || !has_tmux && !has_zellij && term.starts_with("screen");
        let depth = if full("NO_COLOR") || dumb {
            Depth::Mono
        } else if force_truecolor {
            Depth::True
        } else if in_screen {
            Depth::C256
        } else if color == "truecolor"
            || color == "24bit"
            || term.ends_with("-direct")
            || !remote && set("WT_SESSION")
        {
            Depth::True
        } else if term.contains("256color") {
            Depth::C256
        } else {
            Depth::C16
        };

        // Over a remote connection these variables describe another machine's terminal.
        let program = var("TERM_PROGRAM").filter(|_| !remote);
        let has_program = program.is_some();
        let mut kind = program.map_or(Kind::Unknown, |p| Kind::named(&p));
        let mut ver = match var("TERM_PROGRAM_VERSION") {
            Some(v) if !remote && kind != Kind::Unknown => version(&v),
            _ => (0, 0, 0),
        };
        let mut mux = Mux::None;
        let mut explicit_pos = false;
        if !remote && has_tmux {
            (mux, explicit_pos) = (Mux::Tmux, true);
            if kind == Kind::Unknown {
                kind = Kind::Tmux;
            }
        } else if !remote && has_zellij {
            mux = Mux::Zellij;
            if kind != Kind::Zellij {
                ver = (0, 0, 0);
            }
            kind = Kind::Zellij;
        } else if in_screen {
            (mux, explicit_pos) = (Mux::Screen, true);
            if kind == Kind::Unknown {
                kind = Kind::Screen;
            }
        } else if !remote && term.starts_with("tmux") {
            (mux, explicit_pos) = (Mux::Tmux, true);
        }
        if !remote && (term.contains("alacritty") || has_alacritty || kind == Kind::Alacritty) {
            explicit_pos = true;
        }
        let xterm = term.is_empty() || term.starts_with("xterm");
        let kitty_term = term.starts_with("xterm-kitty") || term.starts_with("kitty");
        let named_by_term = match kind {
            Kind::Ghostty | Kind::Libghostty => term.starts_with("ghostty"),
            Kind::Kitty => kitty_term,
            Kind::WezTerm => term.starts_with("wezterm"),
            Kind::ITerm2 => term.starts_with("iterm"),
            _ => false,
        };
        let outer =
            kind.is_modern() || matches!(kind, Kind::ITerm2 | Kind::VSCode | Kind::AppleTerminal);
        if !xterm && !named_by_term && outer {
            // Another terminal runs inside the one that set the variable.
            (kind, ver) = (Kind::Unknown, (0, 0, 0));
        }
        let old_hint = !has_program
            && !set("KONSOLE_VERSION")
            && (any(&["VTE_VERSION", "XTERM_VERSION"]) || has_alacritty);
        let wcwidth_hint = !remote
            && (any(&["TERMUX_VERSION", "VHS_RECORD"])
                || term.starts_with("alacritty")
                || term.starts_with("rxvt")
                || xterm && (matches!(kind, Kind::VSCode | Kind::AppleTerminal) || old_hint));
        let modern = !dumb && !remote && kind.is_modern();
        let chosen = var("BLOOD_TERM_GLYPHS").and_then(|s| Glyphs::named(&s));
        let mut caps = Caps {
            depth,
            glyphs: chosen.unwrap_or(match (dumb, modern) {
                (true, _) => Glyphs::Ascii,
                (_, true) => Glyphs::Octant,
                _ => Glyphs::Block,
            }),
            glyphs_fixed: chosen.is_some() || dumb,
            rep: modern,
            bce: !in_screen,
            kitty_keyboard: kind != Kind::VSCode,
            explicit_pos,
            width_method: WidthMethod::Unicode,
            mux,
            kind,
            version: (ver.0, ver.1),
            named_itself: false,
            remote,
            in_screen,
            tmux_inside: set("STY") || has_zellij,
            wcwidth_hint,
            grapheme_hint: !remote && (kitty_term || matches!(kind, Kind::Kitty | Kind::ITerm2)),
            mode_2027: None,
            force_width,
            force_truecolor,
        };
        caps.width_method = caps.choose_width();
        caps
    }

    /// Ghostty draws clusters of several visible characters in two columns since 1.3.
    fn is_wide_ghostty(&self) -> bool {
        self.kind == Kind::Libghostty || self.kind == Kind::Ghostty && self.version >= (1, 3)
    }

    fn choose_width(&self) -> WidthMethod {
        if let Some(m) = self.force_width {
            return m;
        }
        let unasked = self.mode_2027.is_none();
        match self.mux {
            Mux::None => {}
            Mux::Tmux if self.named_itself || unasked => {
                let clusters = self.kind == Kind::Tmux && self.version >= (3, 6);
                return if clusters && (self.named_itself || !self.tmux_inside) {
                    WidthMethod::Unicode
                } else {
                    WidthMethod::Wcwidth
                };
            }
            Mux::Tmux => {}
            Mux::Screen | Mux::Zellij => return WidthMethod::Wcwidth,
        }
        let (wide, joined, summed) = if self.named_itself {
            (
                self.is_wide_ghostty(),
                matches!(self.kind, Kind::Kitty | Kind::ITerm2),
                matches!(
                    self.kind,
                    Kind::XTerm | Kind::Vte | Kind::XTermJs | Kind::Alacritty | Kind::Rxvt
                ),
            )
        } else {
            (
                self.is_wide_ghostty() && !self.remote,
                self.grapheme_hint,
                self.wcwidth_hint || matches!(self.kind, Kind::VSCode | Kind::AppleTerminal),
            )
        };
        let refused = matches!(self.mode_2027, Some(0 | 4));
        if wide && !refused {
            WidthMethod::UnicodeWide
        } else if !wide && joined {
            WidthMethod::Unicode
        } else if refused || !wide && unasked && summed {
            WidthMethod::Wcwidth
        } else {
            WidthMethod::Unicode
        }
    }

    /// Learns from a reply. Returns whether anything that affects drawing changed.
    pub fn hear(&mut self, event: Event) -> bool {
        let before = (
            self.depth,
            self.glyphs,
            self.rep,
            self.bce,
            self.explicit_pos,
            self.width_method,
        );
        match event {
            Event::Version { kind, version } => {
                self.kind = kind;
                self.version = (version.0, version.1);
                self.named_itself = true;
                match kind {
                    Kind::Tmux => {
                        (self.mux, self.in_screen, self.explicit_pos) = (Mux::Tmux, false, true);
                    }
                    Kind::Zellij => (self.mux, self.in_screen) = (Mux::Zellij, false),
                    Kind::Screen => {
                        (self.mux, self.in_screen, self.explicit_pos) = (Mux::Screen, true, true);
                        self.bce = false;
                        if !self.force_truecolor && self.depth == Depth::True {
                            self.depth = Depth::C256;
                        }
                    }
                    Kind::Alacritty => self.explicit_pos = true,
                    Kind::VSCode => self.kitty_keyboard = false,
                    _ => {}
                }
                if kind != Kind::Unknown {
                    self.rep = kind.is_modern();
                    if !self.glyphs_fixed {
                        self.glyphs = if kind.is_modern() {
                            Glyphs::Octant
                        } else {
                            Glyphs::Block
                        };
                    }
                }
                self.width_method = self.choose_width();
            }
            Event::Mode {
                mode: 2027,
                value: value @ 0..=4,
            } => {
                self.mode_2027 = Some(value);
                self.width_method = self.choose_width();
            }
            Event::TrueColor
                if (!self.in_screen || self.force_truecolor) && self.depth != Depth::Mono =>
            {
                self.depth = Depth::True;
            }
            _ => {}
        }
        before
            != (
                self.depth,
                self.glyphs,
                self.rep,
                self.bce,
                self.explicit_pos,
                self.width_method,
            )
    }
}

/// OKLab coordinates, in which distance follows how different two colours look.
#[derive(Clone, Copy)]
struct Lab([f64; 3]);

impl Lab {
    fn new(rgb: u32) -> Lab {
        let linear = |shift: u32| {
            let x = (rgb >> shift & 255) as f64 / 255.0;
            x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878)
        };
        let (r, g, b) = (linear(16), linear(8), linear(0));
        let l = heme_math::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
        let m = heme_math::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
        let s = heme_math::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
        Lab([
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        ])
    }

    fn distance(self, other: Lab) -> f64 {
        (0..3).map(|i| self.0[i] - other.0[i]).map(|d| d * d).sum()
    }
}

pub(crate) fn palette_rgb(index: u32) -> u32 {
    const ANSI: [u32; 16] = [
        0, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xC0C0C0, 0x808080,
        0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF,
    ];
    let cube = |i: u32| if i == 0 { 0 } else { 55 + 40 * i };
    match index {
        0..16 => ANSI[index as usize],
        16..232 => {
            let n = index - 16;
            cube(n / 36) << 16 | cube(n / 6 % 6) << 8 | cube(n % 6)
        }
        _ => (8 + 10 * (index - 232)) * 0x010101,
    }
}

/// Finds the palette entry closest to a colour, remembering recent answers.
pub(crate) struct Palette {
    labs: Vec<Lab>,
    cache: Vec<u64>,
}

impl Palette {
    pub fn new() -> Palette {
        Palette {
            labs: vec![],
            cache: vec![],
        }
    }

    /// The closest of the first 16 colours, or of the other 240.
    pub fn nearest(&mut self, rgb: u32, ansi: bool) -> u8 {
        if self.labs.is_empty() {
            self.labs = (0..256).map(|i| Lab::new(palette_rgb(i))).collect();
            self.cache = vec![0; 512];
        }
        let tag = (rgb as u64 & 0xFF_FFFF) << 1 | ansi as u64;
        let slot = (tag.wrapping_mul(2654435761) >> 23) as usize & 511;
        if self.cache[slot] >> 8 == tag + 1 {
            return self.cache[slot] as u8;
        }
        let want = Lab::new(rgb);
        let range = if ansi { 0..16 } else { 16..256 };
        let mut best = (10.0, range.start);
        for i in range {
            let d = want.distance(self.labs[i]);
            if d < best.0 {
                best = (d, i);
            }
        }
        self.cache[slot] = (tag + 1) << 8 | best.1 as u64;
        best.1 as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(vars: &[(&str, &str)]) -> Caps {
        Caps::from_env(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.into()))
    }

    #[test]
    fn colour_depth_follows_the_environment() {
        let depth = |vars: &[(&str, &str)]| caps(vars).depth;
        assert_eq!(depth(&[("TERM", "xterm-256color")]), Depth::C256);
        assert_eq!(depth(&[("TERM", "xterm")]), Depth::C16);
        assert_eq!(depth(&[("TERM", "dumb")]), Depth::Mono);
        let true_color = ("COLORTERM", "TrueColor");
        assert_eq!(depth(&[("TERM", "xterm"), true_color]), Depth::True);
        assert_eq!(depth(&[("TERM", "screen"), true_color]), Depth::C256);
        assert_eq!(depth(&[true_color, ("NO_COLOR", "1")]), Depth::Mono);
        assert_eq!(depth(&[true_color, ("NO_COLOR", "")]), Depth::True);
    }

    #[test]
    fn a_program_variable_from_outside_does_not_name_an_inner_terminal() {
        let ghostty = ("TERM_PROGRAM", "ghostty");
        let c = caps(&[("TERM", "xterm-ghostty"), ghostty]);
        assert!(c.rep && c.glyphs == Glyphs::Octant);
        assert!(!caps(&[("TERM", "foot"), ghostty]).rep);
        assert!(!caps(&[("TERM", "xterm"), ghostty, ("SSH_TTY", "/dev/x")]).rep);
    }

    #[test]
    fn replies_refine_the_first_guess() {
        let mut c = caps(&[("TERM", "xterm-256color")]);
        assert!(c.hear(Event::TrueColor));
        assert_eq!(c.depth, Depth::True);
        assert!(!c.hear(Event::TrueColor));
        let mut mono = caps(&[("TERM", "dumb")]);
        assert!(!mono.hear(Event::TrueColor));
        let refused = Event::Mode {
            mode: 2027,
            value: 0,
        };
        assert!(c.hear(refused));
        assert_eq!(c.width_method, WidthMethod::Wcwidth);
        assert!(c.hear(Event::Version {
            kind: Kind::Screen,
            version: (4, 9, 0),
        }));
        assert_eq!((c.depth, c.bce), (Depth::C256, false));
    }

    #[test]
    fn versions_parse_leniently() {
        assert_eq!(version("next-3.6"), (3, 6, 0));
        assert_eq!(version("1.99999.2-beta"), (1, u16::MAX, 2));
        assert_eq!(version("abc"), (0, 0, 0));
    }

    #[test]
    fn colours_fall_back_to_the_closest_entry() {
        let mut p = Palette::new();
        assert_eq!(p.nearest(0xFF0000, false), 196);
        assert_eq!(p.nearest(0x111111, true), 0);
        assert_eq!(p.nearest(0xFF0000, false), 196);
    }
}
