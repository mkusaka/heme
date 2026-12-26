//! Typed `@derive(cli.Command)` CLI schema, validation, output defaults, and help text for `bgrep`.
use crate::*;

mod parse;

pub use parse::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Usage { msg: String },
    Help,
    Version,
    TypeList,
}

/// Stdout flushing mode: auto line-buffers interactive terminals (`is_tty(1)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferMode {
    Auto,
    Line,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Lines,
    Files,
    Count,
    CountMatches,
    List,
    FilesWithoutMatch,
}

/// Case-folding policy chosen by `-s`, `-i`, and `-S`; the last flag on the command line wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMode {
    Sensitive,
    Insensitive,
    Smart,
}

/// Regex engine policy chosen by `-P`/`--pcre2`, `--no-pcre2`, `--auto-hybrid-regex`, and `--engine`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegexEngine {
    Default,
    Pcre2,
    Auto,
}

/// File byte encoding mode chosen by `-E`/`--encoding` and `--no-encoding`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Auto,
    None,
    Utf8,
    Utf16,
    Utf16Le,
    Utf16Be,
    Latin1,
    Windows1252,
}

/// Which binary check a named file gets, mirroring ripgrep's memory-map choice: `Always` (its
/// mapped slice, NUL-checked only in the first 64 KiB), `Never` (its 64 KiB read buffer), or
/// `Auto`, which `mmap_for_run` settles once per run into one of the other two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmapMode {
    Auto,
    Always,
    Never,
}

/// Whether printed paths carry an OSC-8 hyperlink (`--hyperlink-format`): `none`, or the default
/// `file://` target that terminals and editors turn into a clickable path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperlinkFormat {
    None,
    Default,
}

/// Output ordering chosen by `--sort`/`--sortr` (`None` by default, matching `rg`): path
/// order, or file metadata ascending (`Modified`/`Accessed`/`Created`) with the `*Rev` twins
/// descending. The `Path` family streams through the walker; the metadata family collects every
/// path first because a file's time is only known after `stat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
    None,
    Path,
    PathRev,
    Modified,
    ModifiedRev,
    Accessed,
    AccessedRev,
    Created,
    CreatedRev,
}

/// The metadata key `--sort` names, independent of direction (see `SortMode.key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    None,
    Path,
    Modified,
    Accessed,
    Created,
}

/// Foreground or background color configured via `--colors`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermColor {
    None,
    Ansi { code: u8 },
    Ansi256 { code: u8 },
    Rgb { r: u8, g: u8, b: u8 },
}

/// Terminal attributes for one `--colors` output role (`path`, `line`, `column`, `match`, `highlight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorSpec {
    pub fg: TermColor,
    pub bg: TermColor,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub intense: bool,
}
impl Default for ColorSpec {
    fn default() -> ColorSpec {
        ColorSpec {
            fg: TermColor::None,
            bg: TermColor::None,
            bold: false,
            italic: false,
            underline: false,
            intense: false,
        }
    }
}

impl ColorSpec {
    #[inline]
    pub fn is_empty(self) -> bool {
        matches!(self.fg, TermColor::None)
            && matches!(self.bg, TermColor::None)
            && !self.bold
            && !self.italic
            && !self.underline
    }
}

impl ColorSpec {
    #[inline]
    pub fn default_path() -> ColorSpec {
        ColorSpec {
            fg: TermColor::Ansi { code: 5 },
            ..ColorSpec::default()
        }
    }
}

impl ColorSpec {
    #[inline]
    pub fn default_line() -> ColorSpec {
        ColorSpec {
            fg: TermColor::Ansi { code: 2 },
            ..ColorSpec::default()
        }
    }
}

impl ColorSpec {
    #[inline]
    pub fn default_match() -> ColorSpec {
        ColorSpec {
            fg: TermColor::Ansi { code: 1 },
            bold: true,
            ..ColorSpec::default()
        }
    }
}

/// All five ripgrep `--colors` role specs (`copy` so `Format` carries them with zero allocation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorSpecs {
    pub path: ColorSpec,
    pub line: ColorSpec,
    pub column: ColorSpec,
    pub matched: ColorSpec,
    pub highlight: ColorSpec,
}

impl Default for ColorSpecs {
    #[inline]
    fn default() -> ColorSpecs {
        ColorSpecs {
            path: ColorSpec::default_path(),
            line: ColorSpec::default_line(),
            column: ColorSpec::default(),
            matched: ColorSpec::default_match(),
            highlight: ColorSpec::default(),
        }
    }
}

pub fn parse_color_u8(text: &str) -> Option<u8> {
    if text.is_empty() {
        return None;
    }
    if text.len() >= 3
        && text.as_bytes()[0] == b'0'
        && (text.as_bytes()[1] == b'x' || text.as_bytes()[1] == b'X')
    {
        let mut n: usize = 0;
        for i in 2..text.len() {
            let c = text.as_bytes()[i];
            let d: usize = if c.is_ascii_digit() {
                (c - b'0') as usize
            } else if (b'a'..=b'f').contains(&c) {
                (c - b'a') as usize + 10
            } else if (b'A'..=b'F').contains(&c) {
                (c - b'A') as usize + 10
            } else {
                return None;
            };
            n = n * 16 + d;
            if n > 255 {
                return None;
            }
        }
        return Some(n as u8);
    }
    let mut n: usize = 0;
    for i in 0..text.len() {
        let c = text.as_bytes()[i];
        if !c.is_ascii_digit() {
            return None;
        }
        n = n * 10 + (c - b'0') as usize;
        if n > 255 {
            return None;
        }
    }
    Some(n as u8)
}

pub fn parse_term_color(arg: &str, raw_spec: &str) -> Result<TermColor, Fault> {
    if arg == "black" {
        return Ok(TermColor::Ansi { code: 0 });
    }
    if arg == "red" {
        return Ok(TermColor::Ansi { code: 1 });
    }
    if arg == "green" {
        return Ok(TermColor::Ansi { code: 2 });
    }
    if arg == "yellow" {
        return Ok(TermColor::Ansi { code: 3 });
    }
    if arg == "blue" {
        return Ok(TermColor::Ansi { code: 4 });
    }
    if arg == "magenta" {
        return Ok(TermColor::Ansi { code: 5 });
    }
    if arg == "cyan" {
        return Ok(TermColor::Ansi { code: 6 });
    }
    if arg == "white" {
        return Ok(TermColor::Ansi { code: 7 });
    }
    let comma1 = find_byte(arg.as_bytes(), 0, arg.len(), 44);
    if comma1 < arg.len() {
        let comma2 = find_byte(arg.as_bytes(), comma1 + 1, arg.len(), 44);
        if comma2 >= arg.len() || find_byte(arg.as_bytes(), comma2 + 1, arg.len(), 44) < arg.len() {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --colors: invalid RGB color in '{raw_spec}'"
            )));
        }
        let Some(r) = parse_color_u8(&arg[..comma1]) else {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --colors: invalid RGB color in '{raw_spec}'"
            )));
        };
        let Some(g) = parse_color_u8(&arg[comma1 + 1..comma2]) else {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --colors: invalid RGB color in '{raw_spec}'"
            )));
        };
        let Some(b) = parse_color_u8(&arg[comma2 + 1..]) else {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --colors: invalid RGB color in '{raw_spec}'"
            )));
        };
        return Ok(TermColor::Rgb { r, g, b });
    }
    if !arg.is_empty() {
        let b0 = arg.as_bytes()[0];
        if b0.is_ascii_digit() {
            if let Some(n) = parse_color_u8(arg) {
                return Ok(TermColor::Ansi256 { code: n });
            }
            return Err(usage_err(format!(
                "hgrep: error parsing flag --colors: unrecognized ansi256 color '{arg}'"
            )));
        }
    }
    Err(usage_err(format!(
        "hgrep: error parsing flag --colors: unrecognized color name '{arg}'"
    )))
}

pub fn apply_role_spec(spec: &mut ColorSpec, rest: &str, raw_spec: &str) -> Result<(), Fault> {
    if rest == "none" {
        *spec = ColorSpec::default();
        return Ok(());
    }
    let c2 = find_byte(rest.as_bytes(), 0, rest.len(), 58);
    if c2 >= rest.len() {
        return Err(usage_err(format!(
            "hgrep: error parsing flag --colors: unrecognized color spec '{raw_spec}'"
        )));
    }
    let attr = &rest[..c2];
    let arg = &rest[c2 + 1..];
    if arg.is_empty() || find_byte(arg.as_bytes(), 0, arg.len(), 58) < arg.len() {
        return Err(usage_err(format!(
            "hgrep: error parsing flag --colors: unrecognized color spec '{raw_spec}'"
        )));
    }
    if attr == "fg" {
        spec.fg = parse_term_color(arg, raw_spec)?;
        Ok(())
    } else if attr == "bg" {
        spec.bg = parse_term_color(arg, raw_spec)?;
        Ok(())
    } else if attr == "style" {
        if arg == "bold" {
            spec.bold = true;
            Ok(())
        } else if arg == "nobold" {
            spec.bold = false;
            Ok(())
        } else if arg == "intense" {
            spec.intense = true;
            Ok(())
        } else if arg == "nointense" {
            spec.intense = false;
            Ok(())
        } else if arg == "underline" {
            spec.underline = true;
            Ok(())
        } else if arg == "nounderline" {
            spec.underline = false;
            Ok(())
        } else if arg == "italic" {
            spec.italic = true;
            Ok(())
        } else if arg == "noitalic" {
            spec.italic = false;
            Ok(())
        } else {
            Err(usage_err(format!(
                "hgrep: error parsing flag --colors: unrecognized style attribute '{arg}'"
            )))
        }
    } else {
        Err(usage_err(format!(
            "hgrep: error parsing flag --colors: unrecognized attribute '{attr}'"
        )))
    }
}

/// Validates and applies one `--colors TYPE:ATTR:VALUE` (or `TYPE:none`) spec into `specs`.
pub fn apply_color_spec(specs: &mut ColorSpecs, val: &str) -> Result<(), Fault> {
    if val.is_empty() {
        return Err(usage_err(
            "hgrep: error parsing flag --colors: invalid empty color spec".to_string(),
        ));
    }
    let c1 = find_byte(val.as_bytes(), 0, val.len(), 58);
    if c1 >= val.len() {
        return Err(usage_err(format!(
            "hgrep: error parsing flag --colors: unrecognized color spec '{val}'"
        )));
    }
    let role = &val[..c1];
    let rest = &val[c1 + 1..];
    if role == "path" {
        apply_role_spec(&mut specs.path, rest, val)?;
        Ok(())
    } else if role == "line" {
        apply_role_spec(&mut specs.line, rest, val)?;
        Ok(())
    } else if role == "column" {
        apply_role_spec(&mut specs.column, rest, val)?;
        Ok(())
    } else if role == "match" {
        apply_role_spec(&mut specs.matched, rest, val)?;
        Ok(())
    } else if role == "highlight" {
        apply_role_spec(&mut specs.highlight, rest, val)?;
        Ok(())
    } else {
        Err(usage_err(format!(
            "hgrep: error parsing flag --colors: unrecognized output type '{role}'"
        )))
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub mode: Mode,
    pub json: bool,
    pub hidden: bool,
    pub no_ignore: bool,
    pub no_ignore_vcs: bool,
    pub no_ignore_parent: bool,
    pub no_require_git: bool,
    pub follow: bool,
    pub vimgrep: bool,
    pub stats: bool,
    pub passthru: bool,
    pub crlf: bool,
    pub ignore_case: bool,
    pub fixed: bool,
    pub no_messages: bool,
    pub quiet: bool,
    pub invert: bool,
    pub word: bool,
    pub line_regexp: bool,
    pub only_matching: bool,
    pub text: bool,
    pub binary: bool,
    pub search_zip: bool,
    pub encoding: Encoding,
    pub cache: Option<bool>,
    pub fragments: Option<FragmentCache>,
    pub mmap: MmapMode,
    /// Whether serial walked regular files in `HUGE..=WALK_MMAP_MAX` may use read-only `mmap` on Linux (disabled by `--no-mmap`).
    pub walk_mmap: bool,
    pub multiline: bool,
    /// Preserve `-U` when `--null-data` selects the record scanner.
    pub multiline_requested: bool,
    pub multiline_dotall: bool,
    pub engine: RegexEngine,
    pub include_zero: bool,
    pub max_columns_preview: bool,
    pub trim: bool,
    pub with_filename: bool,
    pub line_number: bool,
    pub heading: bool,
    pub null_sep: bool,
    pub null_data: bool,
    pub path_separator: Option<u8>,
    pub hyperlink: HyperlinkFormat,
    pub column: bool,
    pub byte_offset: bool,
    pub explicit_filename: bool,
    pub explicit_line_number: bool,
    pub explicit_heading: bool,
    pub explicit_column: bool,
    pub implicit_root: bool,
    /// Whether the pattern came from the first positional operand (rather than `-e`/`-f`).
    pub pattern_from_positional: bool,
    pub sort_mode: SortMode,
    pub buffer: BufferMode,
    pub color: sys::ColorMode,
    pub colors: ColorSpecs,
    pub before: usize,
    pub after: usize,
    pub threads: usize,
    pub limit: Option<usize>,
    pub max_depth: Option<usize>,
    pub max_filesize: Option<usize>,
    pub max_columns: Option<usize>,
    pub replace: Option<String>,
    pub case_mode: CaseMode,
    pub field_sep: FieldSep,
    pub field_context_sep: FieldSep,
    pub context_separator: Option<String>,
    pub glob_case_insensitive: bool,
    pub no_glob_case_insensitive: bool,
    pub no_unicode: bool,
    // Ignore-rule hooks parsed now, wired into `pkg/walk` by the walk lane: each is one line of
    // `walk.Options` plumbing, never a second code path.
    pub no_ignore_dot: bool,
    pub no_ignore_global: bool,
    pub no_ignore_exclude: bool,
    pub no_ignore_files: bool,
    pub ignore_file_case_insensitive: bool,
    pub one_file_system: bool,
    pub query: String,
    pub patterns: Vec<String>,
    pub pattern_files: Vec<String>,
    pub raw_pattern_files: Vec<path::OsPath>,
    pub ignore_files: Vec<String>,
    pub raw_ignore_files: Vec<path::OsPath>,
    pub roots: Vec<Vec<u8>>,
    pub globs: Vec<walker::Glob>,
    pub types: TypeFilter,
}

impl Options {
    pub fn new() -> Options {
        Options {
            types: TypeFilter::empty(),
            context_separator: Some("--".to_string()),
            mode: Mode::Lines,
            json: false,
            hidden: false,
            no_ignore: false,
            no_ignore_vcs: false,
            no_ignore_parent: false,
            no_require_git: false,
            follow: false,
            vimgrep: false,
            stats: false,
            passthru: false,
            crlf: false,
            ignore_case: false,
            fixed: false,
            no_messages: false,
            quiet: false,
            invert: false,
            word: false,
            line_regexp: false,
            only_matching: false,
            text: false,
            binary: false,
            search_zip: false,
            encoding: Encoding::Auto,
            cache: None,
            fragments: None,
            mmap: MmapMode::Auto,
            walk_mmap: false,
            multiline: false,
            multiline_requested: false,
            multiline_dotall: false,
            engine: RegexEngine::Default,
            include_zero: false,
            max_columns_preview: false,
            trim: false,
            with_filename: true,
            line_number: true,
            heading: false,
            null_sep: false,
            null_data: false,
            path_separator: None,
            hyperlink: HyperlinkFormat::None,
            column: false,
            byte_offset: false,
            explicit_filename: false,
            explicit_line_number: false,
            explicit_heading: false,
            explicit_column: false,
            implicit_root: false,
            pattern_from_positional: false,
            sort_mode: SortMode::None,
            buffer: BufferMode::Auto,
            color: sys::ColorMode::Auto,
            colors: ColorSpecs::default(),
            before: 0,
            after: 0,
            threads: 0,
            limit: None,
            max_depth: None,
            max_filesize: None,
            max_columns: None,
            replace: None,
            case_mode: CaseMode::Sensitive,
            field_sep: FieldSep::default(),
            field_context_sep: FieldSep::default(),
            glob_case_insensitive: false,
            no_glob_case_insensitive: false,
            no_unicode: false,
            no_ignore_dot: false,
            no_ignore_global: false,
            no_ignore_exclude: false,
            no_ignore_files: false,
            ignore_file_case_insensitive: false,
            one_file_system: false,
            query: String::new(),
            patterns: Vec::new(),
            pattern_files: Vec::new(),
            raw_pattern_files: Vec::new(),
            ignore_files: Vec::new(),
            raw_ignore_files: Vec::new(),
            roots: Vec::new(),
            globs: Vec::new(),
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

impl Options {
    #[inline]
    pub fn is_sorted(&self) -> bool {
        !matches!(self.sort_mode, SortMode::None)
    }
}

impl SortMode {
    /// The metadata key `o.sort_mode` orders by (`SortKey.None` means `--sort none`).
    pub fn key(self) -> SortKey {
        match self {
            SortMode::None => SortKey::None,
            SortMode::Path | SortMode::PathRev => SortKey::Path,
            SortMode::Modified | SortMode::ModifiedRev => SortKey::Modified,
            SortMode::Accessed | SortMode::AccessedRev => SortKey::Accessed,
            SortMode::Created | SortMode::CreatedRev => SortKey::Created,
        }
    }
}

impl SortMode {
    /// Whether `m` orders descending (`--sortr`).
    #[inline]
    pub fn reverse(self) -> bool {
        matches!(self, SortMode::PathRev)
            || matches!(self, SortMode::ModifiedRev)
            || matches!(self, SortMode::AccessedRev)
            || matches!(self, SortMode::CreatedRev)
    }
}

impl Options {
    /// Whether `o` asks for a metadata order, which needs every path collected before searching.
    #[inline]
    pub fn sorts_by_time(&self) -> bool {
        matches!(self.sort_mode.key(), SortKey::Modified)
            || matches!(self.sort_mode.key(), SortKey::Accessed)
            || matches!(self.sort_mode.key(), SortKey::Created)
    }
}

impl Options {
    /// Whether `-q` can short-circuit after the first match (`false` under `--stats` or `--json`).
    #[inline]
    pub fn stop_on_match(&self) -> bool {
        self.quiet && !self.stats && !self.json
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgrepCli {
    pub type_list: bool,
    pub no_encoding: bool,
    pub json: bool,
    pub files: bool,
    pub count: bool,
    pub count_matches: bool,
    pub include_zero: bool,
    pub no_include_zero: bool,
    pub files_with_matches: bool,
    pub files_without_match: bool,
    pub hidden: bool,
    pub no_hidden: bool,
    pub no_ignore: bool,
    pub no_ignore_vcs: bool,
    pub no_ignore_parent: bool,
    pub no_require_git: bool,
    pub follow: bool,
    pub no_follow: bool,
    // ripgrep's memory-map switch, which decides how far a named file is checked for NUL (`MmapMode`).
    pub mmap: bool,
    pub no_mmap: bool,
    pub cache: bool,
    pub no_cache: bool,
    pub vimgrep: bool,
    pub stats: bool,
    pub passthru: bool,
    pub trim: bool,
    pub crlf: bool,
    pub no_crlf: bool,
    pub unrestricted: bool,
    pub ignore_case: bool,
    pub case_sensitive: bool,
    pub smart_case: bool,
    pub fixed_strings: bool,
    pub multiline: bool,
    pub no_multiline: bool,
    pub multiline_dotall: bool,
    pub no_multiline_dotall: bool,
    pub pcre2: bool,
    pub no_pcre2: bool,
    pub auto_hybrid_regex: bool,
    pub text: bool,
    pub binary: bool,
    pub search_zip: bool,
    pub no_search_zip: bool,
    pub no_messages: bool,
    pub invert_match: bool,
    pub word_regexp: bool,
    pub line_regexp: bool,
    pub only_matching: bool,
    pub quiet: bool,
    pub pretty: bool,
    pub null_sep: bool,
    pub null_data: bool,
    pub path_separator: Option<String>,
    pub hyperlink_format: Option<String>,
    pub no_unicode: bool,
    pub no_pcre2_unicode: bool,
    // rg's positive twins share one global Unicode switch across engines: the four flags' last
    // appearance wins, so `--no-unicode --unicode` folds Unicode and the reverse stays ASCII.
    pub unicode: bool,
    pub pcre2_unicode: bool,
    pub no_glob_case_insensitive: bool,
    pub no_ignore_dot: bool,
    pub no_ignore_global: bool,
    pub no_ignore_exclude: bool,
    pub no_ignore_files: bool,
    pub ignore_file_case_insensitive: bool,
    pub one_file_system: bool,
    pub require_git: bool,
    pub column: bool,
    pub no_column: bool,
    pub byte_offset: bool,
    pub no_byte_offset: bool,
    pub no_config: bool,
    pub heading: bool,
    pub no_heading: bool,
    pub with_filename: bool,
    pub no_filename: bool,
    pub line_number: bool,
    pub no_line_number: bool,
    pub max_columns_preview: bool,
    pub no_max_columns_preview: bool,
    pub line_buffered: bool,
    pub block_buffered: bool,
    pub threads: Option<String>,
    pub sort: Vec<String>,
    pub sortr: Vec<String>,
    pub sort_files: bool,
    pub no_sort_files: bool,
    pub after_context: Option<String>,
    pub before_context: Option<String>,
    pub context: Option<String>,
    pub max_count: Option<String>,
    pub max_depth: Option<String>,
    pub maxdepth: Option<String>,
    pub max_filesize: Option<String>,
    pub max_columns: Option<String>,
    pub replace: Option<String>,
    pub color: Option<String>,
    pub colors: Vec<String>,
    pub field_match_separator: Option<String>,
    pub field_context_separator: Option<String>,
    pub context_separator: Option<String>,
    pub no_context_separator: bool,
    pub glob: Vec<String>,
    pub glob_not: Vec<String>,
    pub iglob: Vec<String>,
    pub glob_case_insensitive: bool,
    pub ignore_file: Vec<path::OsPath>,
    pub type_add: Vec<String>,
    pub type_clear: Vec<String>,
    pub want_type: Vec<String>,
    pub type_not: Vec<String>,
    pub encoding: Option<String>,
    pub engine: Option<String>,
    pub regexp: Vec<String>,
    pub file: Vec<path::OsPath>,
    pub positionals: Vec<path::OsPath>,
}

pub fn usage_err(msg: String) -> Fault {
    Fault::Usage { msg }
}

/// `--path-separator`'s value with its C escapes unescaped via `unescape_field_sep` (matching
/// `rg`'s `bstr::unescape_bytes` rules, including malformed `\x` consuming failed nibble byte(s)
/// before resuming). Returns the last unescaped byte (or `0` when empty) and the byte count,
/// which is the length `rg` measures; bytes are raw, so `\x80` is one byte.
pub fn unescape_sep(raw: &str) -> (u8, usize) {
    let out = unescape_field_sep(raw);
    let n = out.len();
    if n == 0 { (0, 0) } else { (out[n - 1], n) }
}

/// Unescapes `--field-match-separator` and `--field-context-separator` values using ripgrep's
/// (`bstr::unescape_bytes`) rules: `\0`, `\\`, `\r`, `\n`, `\t`, and `\xHH` (two ASCII hex digits,
/// producing any raw byte `0x00..=0xff`, including non-UTF-8). Any other escape stays literal; a
/// malformed `\x` consumes the failed first byte (and, when the first byte is a hex digit, the
/// failed second byte) before resuming scanning.
pub fn unescape_field_sep(raw: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i: usize = 0;
    while i < raw.len() {
        let c = raw.as_bytes()[i];
        i += 1;
        if c != b'\\' || i >= raw.len() {
            out.push(c);
            continue;
        }
        let e = raw.as_bytes()[i];
        i += 1;
        if e == b'0' {
            out.push(0);
        } else if e == b'\\' {
            out.push(b'\\');
        } else if e == b'r' {
            out.push(13);
        } else if e == b'n' {
            out.push(10);
        } else if e == b't' {
            out.push(9);
        } else if e == b'x' {
            if i >= raw.len() {
                out.extend_from_slice(b"\\x");
            } else {
                let b1 = raw.as_bytes()[i];
                i += 1;
                match hex_nibble(b1) {
                    None => {
                        out.extend_from_slice(b"\\x");
                        out.push(b1);
                    }
                    Some(hi) => {
                        if i >= raw.len() {
                            out.extend_from_slice(b"\\x");
                            out.push(b1);
                        } else {
                            let b2 = raw.as_bytes()[i];
                            i += 1;
                            match hex_nibble(b2) {
                                None => {
                                    out.extend_from_slice(b"\\x");
                                    out.push(b1);
                                    out.push(b2);
                                }
                                Some(lo) => {
                                    out.push(hi * 16 + lo);
                                }
                            }
                        }
                    }
                }
            }
        } else {
            out.push(b'\\');
            out.push(e);
        }
    }
    out
}

/// Raw byte separator for `--field-match-separator` and `--field-context-separator`.
/// Leaves `bytes` unallocated until explicitly set so default `:` / `-` options allocate nothing.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FieldSep {
    pub custom: bool,
    pub bytes: Vec<u8>,
}

impl FieldSep {
    #[inline]
    pub fn or_default<'a>(&'a self, fallback: &'a [u8]) -> &'a [u8] {
        if self.custom {
            &self.bytes[..]
        } else {
            fallback
        }
    }
}

#[inline]
pub fn clone_field_sep(s: &FieldSep) -> FieldSep {
    if s.custom {
        FieldSep {
            custom: true,
            bytes: s.bytes.clone(),
        }
    } else {
        FieldSep::default()
    }
}

#[inline]
pub fn field_sep_bytes(opts: &Options) -> &[u8] {
    opts.field_sep.or_default(b":")
}

#[inline]
pub fn field_context_sep_bytes(opts: &Options) -> &[u8] {
    opts.field_context_sep.or_default(b"-")
}

/// Parses `-E`/`--encoding` value (case-insensitive) matching ripgrep's encoding aliases.
pub fn parse_encoding_mode(val: &str) -> Result<Encoding, Fault> {
    let low = text::ascii_lower_str(val);
    if low == "auto" {
        Ok(Encoding::Auto)
    } else if low == "none" {
        Ok(Encoding::None)
    } else if low == "utf-8" || low == "utf8" {
        Ok(Encoding::Utf8)
    } else if low == "utf-16" || low == "utf16" {
        Ok(Encoding::Utf16)
    } else if low == "utf-16le" || low == "utf16le" {
        Ok(Encoding::Utf16Le)
    } else if low == "utf-16be" || low == "utf16be" {
        Ok(Encoding::Utf16Be)
    } else if low == "latin1"
        || low == "latin-1"
        || low == "iso-8859-1"
        || low == "iso_8859_1"
        || low == "l1"
        || low == "iso-ir-100"
        || low == "cp819"
        || low == "ibm819"
    {
        Ok(Encoding::Latin1)
    } else if low == "windows-1252"
        || low == "cp1252"
        || low == "win1252"
        || low == "x-cp1252"
        || low == "ascii"
        || low == "us-ascii"
        || low == "ansi_x3.4-1968"
    {
        Ok(Encoding::Windows1252)
    } else {
        Err(usage_err(format!(
            "hgrep: error parsing flag -E: unknown encoding '{val}'"
        )))
    }
}

/// Parses `--engine` value (`default`, `pcre2`, or `auto`).
pub fn parse_engine_mode(val: &str) -> Result<RegexEngine, Fault> {
    if val == "default" {
        Ok(RegexEngine::Default)
    } else if val == "pcre2" {
        Ok(RegexEngine::Pcre2)
    } else if val == "auto" {
        Ok(RegexEngine::Auto)
    } else {
        Err(usage_err(format!(
            "hgrep: error parsing flag --engine: unrecognized regex engine '{val}'"
        )))
    }
}

/// A count argument: optional leading `+` followed by decimal digits; rejects overflow past `u64.MAX`.
pub fn count_value(text: &str, flag: &str) -> Result<usize, Fault> {
    let start: usize = if !text.is_empty() && text.as_bytes()[0] == b'+' {
        1
    } else {
        0
    };
    if start >= text.len() {
        return Err(usage_err(format!(
            "hgrep: invalid number '{text}' for '{flag}'"
        )));
    }
    let mut n: usize = 0;
    for i in start..text.len() {
        let c = text.as_bytes()[i];
        if !c.is_ascii_digit() {
            return Err(usage_err(format!(
                "hgrep: invalid number '{text}' for '{flag}'"
            )));
        }
        let d = (c - b'0') as usize;
        if n > (usize::MAX - d) / 10 {
            return Err(usage_err(format!(
                "hgrep: invalid number '{text}' for '{flag}': number too large"
            )));
        }
        n = n * 10 + d;
    }
    Ok(n)
}

/// Validates a `--glob` / `-g` pattern for syntax errors that ripgrep rejects with exit code 2.
pub fn validate_glob(raw: &str) -> Result<(), Fault> {
    let mut i: usize = if !raw.is_empty() && raw.as_bytes()[0] == b'!' {
        1
    } else {
        0
    };
    let mut brace_depth: usize = 0;
    while i < raw.len() {
        let c = raw.as_bytes()[i];
        if c == b'\\' {
            if i + 1 >= raw.len() {
                return Err(usage_err(format!(
                    "hgrep: error parsing glob '{raw}': dangling '\\'"
                )));
            }
            i += 2;
            continue;
        }
        if c == b'[' {
            i += 1;
            if i < raw.len() && (raw.as_bytes()[i] == b'!' || raw.as_bytes()[i] == b'^') {
                i += 1;
            }
            let body_start = i;
            let mut closed = false;
            let mut has_prev = false;
            let mut prev_cp: u32 = 0;
            while i < raw.len() {
                let b = raw.as_bytes()[i];
                // A POSIX class (`[[:alpha:]]`) owns its inner `[:name:]`, so its `]` never closes
                // the outer class — the same skip `pkg/walk`'s glob parser makes.
                if b == b'['
                    && i + 1 < raw.len()
                    && (raw.as_bytes()[i + 1] == b':'
                        || raw.as_bytes()[i + 1] == b'.'
                        || raw.as_bytes()[i + 1] == b'=')
                {
                    let kind = raw.as_bytes()[i + 1];
                    let mut j = i + 2;
                    while j + 1 < raw.len()
                        && !(raw.as_bytes()[j] == kind && raw.as_bytes()[j + 1] == b']')
                    {
                        j += 1;
                    }
                    if j + 1 < raw.len() {
                        i = j + 2;
                        has_prev = false;
                        continue;
                    }
                }
                if b == b']' && i > body_start {
                    closed = true;
                    i += 1;
                    break;
                }
                if b == b'-' && has_prev && i + 1 < raw.len() && raw.as_bytes()[i + 1] != b']' {
                    let mut hi = i + 1;
                    if raw.as_bytes()[hi] == b'\\' {
                        if hi + 1 >= raw.len() {
                            break;
                        }
                        hi += 1;
                    }
                    let hb = raw.as_bytes()[hi];
                    let hi_cp: u32 = if hb >= 128 {
                        scalar_at(raw, hi)
                    } else {
                        hb as u32
                    };
                    if prev_cp > hi_cp {
                        return Err(usage_err(format!(
                            "hgrep: error parsing glob '{raw}': invalid character range"
                        )));
                    }
                    has_prev = false;
                    i = hi + (if hb >= 128 { scalar_len(hb) } else { 1 });
                    continue;
                }
                let at: usize = if b == b'\\' {
                    if i + 1 >= raw.len() {
                        break;
                    }
                    i + 1
                } else {
                    i
                };
                let nb = raw.as_bytes()[at];
                prev_cp = if nb >= 128 {
                    scalar_at(raw, at)
                } else {
                    nb as u32
                };
                has_prev = true;
                i = at + (if nb >= 128 { scalar_len(nb) } else { 1 });
            }
            if !closed {
                return Err(usage_err(format!(
                    "hgrep: error parsing glob '{raw}': unclosed character class"
                )));
            }
            continue;
        }
        if c == b'{' {
            brace_depth += 1;
        } else if c == b'}' {
            if brace_depth == 0 {
                return Err(usage_err(format!(
                    "hgrep: error parsing glob '{raw}': unopened alternate group"
                )));
            }
            brace_depth -= 1;
        }
        i += 1;
    }
    if brace_depth > 0 {
        return Err(usage_err(format!(
            "hgrep: error parsing glob '{raw}': unclosed alternate group"
        )));
    }
    Ok(())
}

/// `--color`'s value: `never`/`no`, `always`/`yes`/`ansi`, or `auto`.
pub fn color_value(text: &str) -> Result<sys::ColorMode, Fault> {
    if text == "no" {
        Ok(sys::ColorMode::Never)
    } else if text == "yes" || text == "ansi" {
        Ok(sys::ColorMode::Always)
    } else {
        Ok(match sys::ColorMode::parse(text) {
            Ok(v) => v,
            Err(Malformed { .. }) => {
                return Err(usage_err(format!(
                    "hgrep: invalid color '{text}' (expected never, always, auto, or ansi)"
                )));
            }
        })
    }
}

/// `--sort` / `--sortr`'s value: `none` (default, streaming), `path` (deterministic walk
/// order), or a file timestamp (`modified`, `accessed`, `created`).
pub fn sort_value(text: &str, reverse: bool) -> Result<SortMode, Fault> {
    if text == "path" {
        if reverse {
            Ok(SortMode::PathRev)
        } else {
            Ok(SortMode::Path)
        }
    } else if text == "modified" {
        if reverse {
            Ok(SortMode::ModifiedRev)
        } else {
            Ok(SortMode::Modified)
        }
    } else if text == "accessed" {
        if reverse {
            Ok(SortMode::AccessedRev)
        } else {
            Ok(SortMode::Accessed)
        }
    } else if text == "created" {
        if reverse {
            Ok(SortMode::CreatedRev)
        } else {
            Ok(SortMode::Created)
        }
    } else if text == "none" {
        Ok(SortMode::None)
    } else {
        Err(usage_err(format!(
            "hgrep: invalid sort '{text}' (expected none, path, modified, accessed, or created)"
        )))
    }
}

/// `--hyperlink-format`'s value: ripgrep's `none`, or any target format (`default`, `file`,
/// `grep+`, `kitty`, `vscode`, `vscode-insiders`, `file://<host>`) which all mean one `file://`
/// OSC-8 hyperlink here.
pub fn hyperlink_value(text: &str) -> Result<HyperlinkFormat, Fault> {
    if text == "none" {
        Ok(HyperlinkFormat::None)
    } else if text == "default"
        || text == "file"
        || text == "grep+"
        || text == "kitty"
        || text == "vscode"
        || text == "vscode-insiders"
        || text.starts_with("file://")
    {
        Ok(HyperlinkFormat::Default)
    } else {
        Err(usage_err(format!(
            "hgrep: invalid hyperlink format '{text}' (expected none or default)"
        )))
    }
}

pub fn opt_max_cols(n: usize) -> Option<usize> {
    if n == 0 { None } else { Some(n) }
}

/// Parses a `--max-filesize` value: non-empty decimal digits with an optional case-insensitive
/// `K`/`M`/`G` suffix (1024-based, matching `rg`).
pub fn parse_filesize(text: &str) -> Result<usize, Fault> {
    if text.is_empty() {
        return Err(usage_err(
            "hgrep: error parsing flag --max-filesize: invalid empty size".to_string(),
        ));
    }
    let last = text.as_bytes()[text.len() - 1];
    let (digits_end, mult) = if last == b'K' || last == b'k' {
        (text.len() - 1, 1024)
    } else if last == b'M' || last == b'm' {
        (text.len() - 1, 1_048_576)
    } else if last == b'G' || last == b'g' {
        (text.len() - 1, 1_073_741_824)
    } else {
        (text.len(), 1)
    };
    if digits_end == 0 {
        return Err(usage_err(format!(
            "hgrep: error parsing flag --max-filesize: invalid size '{text}'"
        )));
    }
    let mut n: usize = 0;
    for i in 0..digits_end {
        let c = text.as_bytes()[i];
        if !c.is_ascii_digit() {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --max-filesize: invalid size '{text}'"
            )));
        }
        let d = (c - b'0') as usize;
        if n > (usize::MAX - d) / 10 {
            return Err(usage_err(format!(
                "hgrep: error parsing flag --max-filesize: size '{text}' too large"
            )));
        }
        n = n * 10 + d;
    }
    if mult > 1 && n > usize::MAX / mult {
        return Err(usage_err(format!(
            "hgrep: error parsing flag --max-filesize: size '{text}' too large"
        )));
    }
    Ok(n * mult)
}

/// Synthetic internal error code signalling `regex.MatchLimitExceeded` in `PcreMatcher`.
pub const ERR_PCRE_MATCH_LIMIT: i32 = -7001;

/// Formats an OS or PCRE2 match-limit error (`bgrep: <path>: <message>`); the path is raw bytes
/// and only this diagnostic decodes it, so output and file names stay lossless.
pub fn fmt_errno_msg(path: &[u8], code: i32) -> String {
    let p = path_lossy(path);
    if code == ERR_PCRE_MATCH_LIMIT {
        format!("hgrep: {p}: PCRE2: error matching: match limit exceeded")
    } else if is_zip_err(code) {
        format!("hgrep: {p}: {}", zip_err_message(code))
    } else {
        format!("hgrep: {p}: {}", os::Errno { code }.message())
    }
}

/// Terminal and root-arity environment used to resolve ripgrep's default output flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputEnv {
    pub stdout_tty: bool,
    pub single_file: bool,
    pub sole_stdin: bool,
}

/// Resolves ripgrep's TTY / pipe / single-file defaults without overriding explicit CLI flags.
pub fn apply_output_defaults(opts: &mut Options, env: OutputEnv) {
    if !opts.explicit_filename {
        opts.with_filename = opts.vimgrep || !env.single_file;
    }
    if !opts.explicit_column && opts.vimgrep {
        opts.column = true;
    }
    if !opts.explicit_line_number {
        opts.line_number =
            opts.vimgrep || (env.stdout_tty && !env.sole_stdin) || opts.column || opts.json;
    }
    if !opts.explicit_heading {
        opts.heading = !opts.vimgrep && env.stdout_tty && opts.with_filename;
    }
}
