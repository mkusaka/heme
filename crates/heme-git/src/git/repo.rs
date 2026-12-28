//! `pkg/git/repo.blood`.
use super::*;

/// Upper bound on a `.git` or `commondir` pointer file (64 KiB).
pub(crate) const MAX_POINTER_BYTES: u64 = 65_536;

/// Upper bound on `<common_dir>/config` when reading repository settings (1 MiB).
pub(crate) const MAX_CONFIG_BYTES: u64 = 1_048_576;

/// How working-tree comparisons handle the regular-file executable bit (`0o100755` vs
/// `0o100644`). Package-internal across `git`, `git.diff`, and `git.status`; not public API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMode {
    Track,
    Ignore,
}
rt::shown_piece!(FileMode);
impl std::fmt::Display for FileMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileMode::Track => f.write_str("FileMode.Track"),
            FileMode::Ignore => f.write_str("FileMode.Ignore"),
        }
    }
}

/// Default `core.filemode` policy when absent from config (`Ignore` on Windows, `Track` on
/// POSIX and other targets). Unlike upstream Git (which sets `trust_executable_bit = 1` and writes
/// `core.filemode = false` during `git init`/`clone` on Windows), `pkg/git` defaults to `Ignore`
/// on Windows when unset because `Fs.lstat` exposes no POSIX executable bit there and callers may
/// open repositories without a config file. Package-internal; not public API.
pub fn default_file_mode() -> FileMode {
    match target_os() {
        _ => FileMode::Track,
    }
}

/// One resolved Git repository location.
#[derive(Clone, Debug)]
pub struct Repo {
    /// The worktree root directory (empty string `""` for a bare repository).
    pub root: Str,
    /// The per-worktree git directory holding `HEAD` and `index`: `.git`, `.git/worktrees/<name>`,
    /// or the bare repository root itself.
    pub git_dir: Str,
    /// The shared git directory holding `objects/`, `refs/`, `packed-refs`, and `config`; equal to
    /// `git_dir` outside a linked worktree.
    pub common_dir: Str,
    /// Caller's start directory relative to `root`, ending in `/`; `""` at the root or for a bare repo.
    pub prefix: Str,
    /// `true` when opened as a bare repository with no working tree.
    pub bare: bool,
}

impl Repo {
    /// Path to `<common_dir>/objects`.
    pub fn objects_dir(&self) -> Str {
        rt::path::join_in(rt::path::host_flavor(), &self.common_dir, "objects")
    }
}

impl Repo {
    /// Path to `<common_dir>/objects/pack`.
    pub fn packs_dir(&self) -> Str {
        rt::path::join_in(rt::path::host_flavor(), &self.objects_dir(), "pack")
    }
}

/// Resolves an object-store path through symlinks, preserving the original path if resolution
/// fails so the filesystem still interprets components such as a symlink followed by `..`.
pub fn resolve_object_path(path: &str) -> Str {
    match rt::sys::fs::resolve(path) {
        Ok(v) => v,
        Err(IoError { .. }) => rt::owned(&path),
    }
}

impl Repo {
    /// Path to `<git_dir>/index`.
    pub fn index_path(&self) -> Str {
        rt::path::join_in(rt::path::host_flavor(), &self.git_dir, "index")
    }
}

/// Reads `<common_dir>/config` (bounded to `MAX_CONFIG_BYTES`), returning `.None` when absent
/// and failing `Error.BadGitFile` when oversized or a non-directory non-regular entry
/// (`IoKind.Invalid`); `IoKind.IsDir` and other failures propagate as `std.sys.IoError`.
pub(crate) fn read_repo_config(repo: &Repo) -> Result<Option<Bytes>, rt::OneOf2<Error, IoError>> {
    let cfg_path = rt::path::join_in(rt::path::host_flavor(), &repo.common_dir, "config");
    Ok(
        match 'try_1: {
            Ok(Some(
                match rt::sys::fs::read_regular_bounded(&cfg_path, MAX_CONFIG_BYTES) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::NotFound,
                ..
            }) => None,
            Err(IoError {
                kind: IoKind::Invalid,
                ..
            }) => return Err(rt::OneOf2::A(Error::BadGitFile)),
            Err(e) => return Err(rt::OneOf2::B(e)),
        },
    )
}

impl Repo {
    /// Reads `<common_dir>/config` (bounded to 1 MiB) and returns the repository object format.
    /// A missing `config` file returns `Sha1`. Parsing skips a single leading UTF-8 BOM and
    /// supports inline assignments after `[section]` headers, backslash line continuations (`\` +
    /// LF or CRLF), quoted segments and escapes (`\\`, `\"`, `\n`, `\t`, `\b`), inline
    /// `#`/`;` comments outside quotes on assigned values and standalone comment lines, and
    /// bare keys (implicit `true`, with no trailing inline comment). Lexing follows Git's config
    /// syntax except for fail-closed policies: NUL bytes are rejected anywhere instead of truncating,
    /// empty section base names before quoted subsections (such as `[ "x"]`) are rejected,
    /// `repositoryformatversion` accepts only ASCII digits, and `[include]` / `[includeIf]` are not
    /// followed. Malformed syntax (unclosed `[` or `"`, invalid escapes, NUL bytes, trailing
    /// comments on bare keys, or invalid
    /// section/key names) and empty, valueless, or non-ASCII-digit `core.repositoryformatversion`
    /// values fail `Error.BadGitFile`; decimal overflow past `std.u64.MAX` fails
    /// `Error.UnsupportedFormat` immediately. Absent or `0` ignores `[extensions]` and returns `Sha1` (in-range
    /// `u64` versions are last-wins). Version `1` accepts `extensions.objectformat` (`sha1` or
    /// `sha256`, ASCII case-insensitive, last-wins), `extensions.noop`, and
    /// `extensions.relativeworktrees` (bare implicit `true`, or ASCII case-insensitive
    /// `true`/`yes`/`on`, `""`/`false`/`no`/`off`, or signed 32-bit integer with optional `k`/`m`/`g`
    /// suffix, matching `core.filemode`; any invalid assigned value fails `Error.BadGitFile`, even if
    /// overridden later); any other `extensions.*` key (including inside `[extensions "sub"]` or
    /// `[extensions.sub]`) or unsupported format value fails `Error.UnsupportedFormat`. Final version
    /// `>= 2` fails `Error.UnsupportedFormat`, and `Error.UnsupportedFormat` takes precedence over
    /// `Error.BadGitFile` when paired with an invalid `extensions.relativeworktrees` value.
    pub fn object_format(&self) -> Result<ObjectFormat, rt::OneOf2<Error, IoError>> {
        let Some(raw) = read_repo_config(self)? else {
            return Ok(ObjectFormat::Sha1);
        };
        Ok(parse_config_object_format(&raw).map_err(rt::OneOf2::A)?)
    }
}

/// Reads `core.filemode` from `<common_dir>/config` (bounded to 1 MiB), falling back to
/// [[git.internal.default_file_mode]] when the file or key is absent. Does not read
/// `extensions.worktreeConfig`, `[include]` / `[includeIf]`, or global/system configs (matching
/// [[Repo.object_format]]). Malformed syntax or invalid `core.filemode` values fail
/// `Error.BadGitFile`. Package-internal; not public API.
pub fn repo_file_mode(repo: &Repo) -> Result<FileMode, rt::OneOf2<Error, IoError>> {
    let Some(raw) = read_repo_config(repo)? else {
        return Ok(default_file_mode());
    };
    Ok(parse_config_file_mode(&raw)
        .map_err(rt::OneOf2::A)?
        .unwrap_or_else(|| default_file_mode()))
}

/// Which config section the lexer is in: `[core]` (without subsection), top-level `[extensions]`,
/// any `[extensions "sub"]` / `[extensions.sub]` subsection, or every other section.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ConfigSection {
    Other,
    Core,
    Extensions,
    ExtensionsSub,
}

/// Declared `extensions.objectformat` value: known formats and any refused token.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ObjFmtSpec {
    Sha1,
    Sha256,
    Unsupported,
}

/// Which setting `parse_repo_config` validates while lexing `<common_dir>/config`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ConfigQuery {
    ObjectFormat,
    FileMode,
}

/// Result of a single `parse_repo_config` scan.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ParsedConfig {
    ObjectFormat(ObjectFormat),
    FileMode(Option<FileMode>),
}

/// Parses one assigned Git boolean config value, matching Git's `git_parse_maybe_bool`:
/// empty string, `false`, `no`, and `off` (ASCII case-insensitive) return `false`; `true`,
/// `yes`, and `on` return `true`; any other token falls back to `parse_config_bool_int`.
/// Unquoted `' '`, `'\t'`, and bare `'\r'` are already trimmed by `scan_config_value`; remaining
/// whitespace is rejected around keyword literals and after integer tokens.
pub(crate) fn parse_config_bool(val: &[u8]) -> Result<bool, Error> {
    let n = val.len() as u64;
    if n == 0
        || rt::bytes::eq_ignore_ascii_case(val, 0, n, "false")
        || rt::bytes::eq_ignore_ascii_case(val, 0, n, "no")
        || rt::bytes::eq_ignore_ascii_case(val, 0, n, "off")
    {
        return Ok(false);
    }
    if rt::bytes::eq_ignore_ascii_case(val, 0, n, "true")
        || rt::bytes::eq_ignore_ascii_case(val, 0, n, "yes")
        || rt::bytes::eq_ignore_ascii_case(val, 0, n, "on")
    {
        return Ok(true);
    }
    parse_config_bool_int(val)
}

/// Parses Git's signed 32-bit integer fallback (`git_parse_int`) as a boolean (zero -> `false`,
/// non-zero -> `true`). Skips leading C-locale ASCII whitespace (matching `strtoimax`
/// for quoted values such as `" 2"`), accepts an optional `+`/`-`, decimal, octal (`0`), or hex
/// (`0x`/`0X`) digits (rejecting `0b`/`0B`, a C23/glibc extension), and an optional ASCII
/// case-insensitive `k`/`m`/`g` suffix (`1024`, `1024^2`, `1024^3`). Accumulates in `u64` against
/// `[-2_147_483_648, 2_147_483_647]` (Git 2.50+) without overflowing; malformed or out-of-range
/// values fail `Error.BadGitFile`.
pub(crate) fn parse_config_bool_int(val: &[u8]) -> Result<bool, Error> {
    let s = rt::bytes::trim_ascii_start(val);
    let n = s.len() as u64;
    if n == 0 {
        return Err(Error::BadGitFile);
    }
    let mut i: u64 = 0;
    let negative = s[0] == b'-';
    if negative || s[0] == b'+' {
        i += 1;
    }
    if i >= n {
        return Err(Error::BadGitFile);
    }
    let base: u64 = if s[i as usize] == b'0' {
        if i + 1 < n && (s[(i + 1) as usize] == b'x' || s[(i + 1) as usize] == b'X') {
            i += 2;
            16
        } else {
            8
        }
    } else {
        10
    };
    let max_mag = i32::MAX as u64 + (if negative { 1 } else { 0 });
    let digits_start = i;
    let mut mag: u64 = 0;
    while i < n {
        let d = rt::num::digit_value(s[i as usize]) as u64;
        if d >= base {
            break;
        }
        if mag > (max_mag - d) / base {
            return Err(Error::BadGitFile);
        }
        mag = mag * base + d;
        i += 1;
    }
    if i == digits_start {
        return Err(Error::BadGitFile);
    }
    let factor: u64 = match n - i {
        0 => 1,
        1 => match s[i as usize] {
            b'k' | b'K' => 1_024,
            b'm' | b'M' => 1_048_576,
            b'g' | b'G' => 1_073_741_824,
            _ => return Err(Error::BadGitFile),
        },
        _ => return Err(Error::BadGitFile),
    };
    if mag > max_mag / factor {
        return Err(Error::BadGitFile);
    }
    Ok(mag != 0)
}

/// Parses a decimal `core.repositoryformatversion` value, failing `Error.BadGitFile` when empty
/// or non-numeric and `Error.UnsupportedFormat` when it exceeds `std.u64.MAX`.
pub(crate) fn parse_format_version(val: &[u8]) -> Result<u64, Error> {
    if val.is_empty() {
        return Err(Error::BadGitFile);
    }
    for k in 0u64..val.len() as u64 {
        let c: u8 = val[k as usize];
        if c < b'0' || c > b'9' {
            return Err(Error::BadGitFile);
        }
    }
    let mut v: u64 = 0;
    for k in 0u64..val.len() as u64 {
        let d: u64 = (val[k as usize] - b'0') as u64;
        if v > (u64::MAX - d) / 10 {
            return Err(Error::UnsupportedFormat);
        }
        v = v * 10 + d;
    }
    Ok(v)
}

/// Whether `c` is an ASCII letter (`a-z`, `A-Z`).
pub(crate) fn is_ascii_alpha(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z')
}

/// Whether `c` can continue a config variable name: ASCII letter, digit, or `-`.
pub(crate) fn is_key_char(c: u8) -> bool {
    is_ascii_alpha(c) || (c >= b'0' && c <= b'9') || c == b'-'
}

/// Whether `c` can continue a section name: ASCII letter, digit, `-`, or `.`.
pub(crate) fn is_section_char(c: u8) -> bool {
    is_ascii_alpha(c) || (c >= b'0' && c <= b'9') || c == b'-' || c == b'.'
}

/// Horizontal whitespace inside a config line: space or tab.
pub(crate) fn is_hws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// Decodes a Git config value starting at `i`, advancing `i` past its terminating line break.
/// Runs on every `key = value` in every section so quotes, escapes, continuations, and
/// NUL bytes are validated consistently; only appends decoded bytes to `out` when `collect`.
pub(crate) fn scan_config_value(
    data: &[u8],
    i: &mut u64,
    collect: bool,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    out.clear();
    let n: u64 = data.len() as u64;
    let mut in_quote: bool = false;
    let mut trim_len: u64 = 0;
    while *i < n {
        let c: u8 = data[*i as usize];
        if c == 0 {
            return Err(Error::BadGitFile);
        }
        if c == b'\n' {
            *i += 1;
            if in_quote {
                return Err(Error::BadGitFile);
            }
            break;
        }
        if c == b'\r' {
            if *i + 1 < n && data[(*i + 1) as usize] == b'\n' {
                *i += 2;
                if in_quote {
                    return Err(Error::BadGitFile);
                }
                break;
            }
            if in_quote {
                *i += 1;
                if collect {
                    out.push(c);
                    trim_len = out.len() as u64;
                }
            } else {
                *i += 1;
                if collect && !out.is_empty() {
                    out.push(c);
                }
            }
            continue;
        }
        if !in_quote && (c == b'#' || c == b';') {
            *i += 1;
            while *i < n && data[*i as usize] != b'\n' {
                if data[*i as usize] == 0 {
                    return Err(Error::BadGitFile);
                }
                *i += 1;
            }
            if *i < n {
                *i += 1;
            }
            break;
        }
        if c == b'"' {
            *i += 1;
            in_quote = !in_quote;
            if collect {
                trim_len = out.len() as u64;
            }
            continue;
        }
        if c == b'\\' {
            if collect {
                trim_len = out.len() as u64;
            }
            *i += 1;
            if *i >= n {
                break;
            }
            let e: u8 = data[*i as usize];
            *i += 1;
            if e == b'\n' {
                continue;
            }
            if e == b'\r' {
                if *i < n && data[*i as usize] == b'\n' {
                    *i += 1;
                    continue;
                }
                return Err(Error::BadGitFile);
            }
            let decoded: u8 = if e == b'\\' {
                b'\\'
            } else if e == b'"' {
                b'"'
            } else if e == b'n' {
                b'\n'
            } else if e == b't' {
                b'\t'
            } else if e == b'b' {
                0x08
            } else {
                return Err(Error::BadGitFile);
            };
            if collect {
                out.push(decoded);
                trim_len = out.len() as u64;
            }
            continue;
        }
        if in_quote {
            *i += 1;
            if collect {
                out.push(c);
                trim_len = out.len() as u64;
            }
            continue;
        }
        if c == b' ' || c == b'\t' {
            *i += 1;
            if collect && !out.is_empty() {
                out.push(c);
            }
            continue;
        }
        *i += 1;
        if collect {
            out.push(c);
            trim_len = out.len() as u64;
        }
    }
    if in_quote {
        return Err(Error::BadGitFile);
    }
    if collect {
        out.truncate(trim_len as usize);
    };
    Ok(())
}

/// Parses a `[section]` header at `i` (pointing at `[`), advancing past the closing `]` and
/// classifying the section. Space, tab, or bare CR may separate the section name from a quoted
/// subsection. Subsection quotes support `\"` and `\\` and pass through other escaped
/// non-newline, non-NUL bytes (matching Git), while rejecting newlines, NUL, and empty section
/// base names (such as `[ "x"]`).
pub(crate) fn parse_config_section(data: &[u8], i: &mut u64) -> Result<ConfigSection, Error> {
    let n: u64 = data.len() as u64;
    if *i >= n || data[*i as usize] != b'[' {
        return Err(Error::BadGitFile);
    }
    *i += 1;
    let name_start: u64 = *i;
    while *i < n && is_section_char(data[*i as usize]) {
        *i += 1;
    }
    if *i == name_start || *i >= n {
        return Err(Error::BadGitFile);
    }
    let base_raw = &data[name_start as usize..*i as usize];
    let dot: u64 = rt::bytes::find_byte(base_raw, 0, base_raw.len() as u64, b'.');
    let mut has_sub: bool = dot < base_raw.len() as u64;
    let sec_name = if has_sub {
        &base_raw[..dot as usize]
    } else {
        base_raw
    };
    if data[*i as usize] == b']' {
        *i += 1;
    } else if is_hws(data[*i as usize]) || data[*i as usize] == b'\r' {
        while *i < n && (is_hws(data[*i as usize]) || data[*i as usize] == b'\r') {
            *i += 1;
        }
        if *i >= n || data[*i as usize] != b'"' {
            return Err(Error::BadGitFile);
        }
        has_sub = true;
        *i += 1;
        while *i < n {
            if data[*i as usize] == b'\n' || data[*i as usize] == 0 {
                return Err(Error::BadGitFile);
            }
            if data[*i as usize] == b'\\' {
                *i += 1;
                if *i >= n || data[*i as usize] == b'\n' || data[*i as usize] == 0 {
                    return Err(Error::BadGitFile);
                }
                *i += 1;
            } else if data[*i as usize] == b'"' {
                *i += 1;
                break;
            } else {
                *i += 1;
            }
        }
        if *i >= n || data[*i as usize] != b']' {
            return Err(Error::BadGitFile);
        }
        *i += 1;
    } else {
        return Err(Error::BadGitFile);
    }
    if !has_sub && rt::bytes::eq_ignore_ascii_case(sec_name, 0, sec_name.len() as u64, "core") {
        return Ok(ConfigSection::Core);
    }
    if rt::bytes::eq_ignore_ascii_case(sec_name, 0, sec_name.len() as u64, "extensions") {
        if has_sub {
            return Ok(ConfigSection::ExtensionsSub);
        }
        return Ok(ConfigSection::Extensions);
    }
    Ok(ConfigSection::Other)
}

/// Lexes Git config bytes in one pass (optional leading UTF-8 BOM, inline assignments after
/// `[section]` headers, backslash line continuations, quoted segments and escapes, inline `#`/`;`
/// comments on values, standalone comments, and bare keys without trailing comments; NUL bytes and
/// empty section base names fail `Error.BadGitFile`; `[include]` / `[includeIf]` are not followed).
/// Every assignment value is lexed even in ignored sections; only the setting named by `query` is
/// semantically validated and returned.
pub(crate) fn parse_repo_config(data: &[u8], query: ConfigQuery) -> Result<ParsedConfig, Error> {
    let n = data.len() as u64;
    let mut i: u64 = if n >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
        3
    } else {
        0
    };
    let mut section = ConfigSection::Other;
    let mut fmt_ver: u64 = 0;
    let mut obj_fmt = ObjFmtSpec::Sha1;
    let mut has_unknown_ext = false;
    let mut has_bad_rel_wt = false;
    let mut file_mode: Option<FileMode> = None;
    let mut val_buf: Vec<u8> = Vec::new();
    while i < n {
        let b = data[i as usize];
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            i += 1;
            continue;
        }
        if b == 0 {
            return Err(Error::BadGitFile);
        }
        if b == b'#' || b == b';' {
            i += 1;
            while i < n && data[i as usize] != b'\n' {
                if data[i as usize] == 0 {
                    return Err(Error::BadGitFile);
                }
                i += 1;
            }
            if i < n {
                i += 1;
            }
            continue;
        }
        if b == b'[' {
            section = parse_config_section(data, &mut i)?;
            continue;
        }
        if !is_ascii_alpha(b) {
            return Err(Error::BadGitFile);
        }
        let k_start = i;
        i += 1;
        while i < n && is_key_char(data[i as usize]) {
            i += 1;
        }
        let key = &data[k_start as usize..i as usize];
        let klen = key.len() as u64;
        while i < n && is_hws(data[i as usize]) {
            i += 1;
        }
        let is_bare = i >= n
            || data[i as usize] == b'\n'
            || (data[i as usize] == b'\r' && i + 1 < n && data[(i + 1) as usize] == b'\n');
        if is_bare {
            if i < n && data[i as usize] == b'\r' {
                i += 1;
            }
            if i < n && data[i as usize] == b'\n' {
                i += 1;
            }
            match query {
                ConfigQuery::ObjectFormat => match section {
                    ConfigSection::Core => {
                        if rt::bytes::eq_ignore_ascii_case(key, 0, klen, "repositoryformatversion")
                        {
                            return Err(Error::BadGitFile);
                        }
                    }
                    ConfigSection::Extensions => {
                        if rt::bytes::eq_ignore_ascii_case(key, 0, klen, "objectformat") {
                            obj_fmt = ObjFmtSpec::Unsupported;
                        } else if !rt::bytes::eq_ignore_ascii_case(key, 0, klen, "noop")
                            && !rt::bytes::eq_ignore_ascii_case(key, 0, klen, "relativeworktrees")
                        {
                            has_unknown_ext = true;
                        }
                    }
                    ConfigSection::ExtensionsSub => {
                        has_unknown_ext = true;
                    }
                    ConfigSection::Other => {}
                },
                ConfigQuery::FileMode => {
                    if matches!(section, ConfigSection::Core)
                        && rt::bytes::eq_ignore_ascii_case(key, 0, klen, "filemode")
                    {
                        file_mode = Some(FileMode::Track);
                    }
                }
            }
            continue;
        }
        if data[i as usize] != b'=' {
            return Err(Error::BadGitFile);
        }
        i += 1;
        match query {
            ConfigQuery::ObjectFormat => {
                let is_rfv = matches!(section, ConfigSection::Core)
                    && rt::bytes::eq_ignore_ascii_case(key, 0, klen, "repositoryformatversion");
                let is_objfmt = matches!(section, ConfigSection::Extensions)
                    && rt::bytes::eq_ignore_ascii_case(key, 0, klen, "objectformat");
                let is_rel_wt = matches!(section, ConfigSection::Extensions)
                    && rt::bytes::eq_ignore_ascii_case(key, 0, klen, "relativeworktrees");
                scan_config_value(data, &mut i, is_rfv || is_objfmt || is_rel_wt, &mut val_buf)?;
                if is_rfv {
                    fmt_ver = parse_format_version(&val_buf)?;
                } else if is_objfmt {
                    let val = &val_buf[..];
                    let vlen = val.len() as u64;
                    if rt::bytes::eq_ignore_ascii_case(val, 0, vlen, "sha1") {
                        obj_fmt = ObjFmtSpec::Sha1;
                    } else if rt::bytes::eq_ignore_ascii_case(val, 0, vlen, "sha256") {
                        obj_fmt = ObjFmtSpec::Sha256;
                    } else {
                        obj_fmt = ObjFmtSpec::Unsupported;
                    }
                } else if is_rel_wt {
                    match 'try_14: {
                        let _ = match parse_config_bool(&val_buf) {
                            Ok(v) => v,
                            Err(e) => break 'try_14 Err(e),
                        };
                        Ok(())
                    } {
                        Ok(()) => {}
                        Err(Error::BadGitFile) => {
                            has_bad_rel_wt = true;
                        }
                        Err(e) => return Err(e),
                    };
                } else if matches!(section, ConfigSection::Extensions) {
                    if !rt::bytes::eq_ignore_ascii_case(key, 0, klen, "noop") {
                        has_unknown_ext = true;
                    }
                } else if matches!(section, ConfigSection::ExtensionsSub) {
                    has_unknown_ext = true;
                }
            }
            ConfigQuery::FileMode => {
                let is_fm = matches!(section, ConfigSection::Core)
                    && rt::bytes::eq_ignore_ascii_case(key, 0, klen, "filemode");
                scan_config_value(data, &mut i, is_fm, &mut val_buf)?;
                if is_fm {
                    let track = parse_config_bool(&val_buf)?;
                    file_mode = Some(if track {
                        FileMode::Track
                    } else {
                        FileMode::Ignore
                    });
                }
            }
        }
    }
    match query {
        ConfigQuery::FileMode => Ok(ParsedConfig::FileMode(file_mode)),
        ConfigQuery::ObjectFormat => {
            if fmt_ver == 0 {
                return Ok(ParsedConfig::ObjectFormat(ObjectFormat::Sha1));
            }
            if fmt_ver >= 2 || has_unknown_ext || matches!(obj_fmt, ObjFmtSpec::Unsupported) {
                return Err(Error::UnsupportedFormat);
            }
            if has_bad_rel_wt {
                return Err(Error::BadGitFile);
            }
            if matches!(obj_fmt, ObjFmtSpec::Sha256) {
                Ok(ParsedConfig::ObjectFormat(ObjectFormat::Sha256))
            } else {
                Ok(ParsedConfig::ObjectFormat(ObjectFormat::Sha1))
            }
        }
    }
}

/// Parses `core.repositoryformatversion` and `[extensions]` via `parse_repo_config`. Empty,
/// valueless, or non-ASCII-digit versions fail `Error.BadGitFile`, and overflow past
/// `std.u64.MAX` fails `Error.UnsupportedFormat` immediately. In-range `u64` versions are
/// last-wins; absent or `0` ignores `[extensions]` and returns `Sha1`. Version `1` accepts
/// `extensions.objectformat` (`sha1`/`sha256`, ASCII case-insensitive, last-wins),
/// `extensions.noop`, and `extensions.relativeworktrees` (bare implicit `true` or Git boolean via
/// `parse_config_bool`, failing `Error.BadGitFile` if any assigned value is invalid, even if
/// overridden later); unknown extension keys (including inside subsections) and unsupported format
/// values fail `Error.UnsupportedFormat`. Version `>= 2` fails `Error.UnsupportedFormat`, taking
/// precedence over `Error.BadGitFile` alongside unknown extensions and unsupported formats.
pub(crate) fn parse_config_object_format(data: &[u8]) -> Result<ObjectFormat, Error> {
    match parse_repo_config(data, ConfigQuery::ObjectFormat)? {
        ParsedConfig::ObjectFormat(fmt) => Ok(fmt),
        ParsedConfig::FileMode(_) => Err(Error::BadGitFile),
    }
}

/// Parses `core.filemode` from git config bytes (`.None` when absent) via `parse_repo_config`.
/// Bare `filemode` yields `.Some(.Track)`; assigned values accept ASCII case-insensitive
/// `true`/`yes`/`on` vs `""`/`false`/`no`/`off` and Git's signed 32-bit integer fallback (zero ->
/// `.Ignore`, non-zero -> `.Track`; see `parse_config_bool`). Malformed syntax or any
/// other value fails `Error.BadGitFile` immediately (even if overridden later); last valid entry
/// wins and `[core]` subsections are ignored.
pub(crate) fn parse_config_file_mode(data: &[u8]) -> Result<Option<FileMode>, Error> {
    match parse_repo_config(data, ConfigQuery::FileMode)? {
        ParsedConfig::FileMode(fm) => Ok(fm),
        ParsedConfig::ObjectFormat(_) => Err(Error::BadGitFile),
    }
}

/// Discovers the working-tree Git repository containing `start` (a directory), walking up until an
/// ancestor holds a `.git` directory, file, or symlink.
pub fn discover(start: &str) -> Result<Repo, rt::OneOf2<Error, IoError>> {
    Ok(match crate::gitindex::resolve(start) {
        Ok(v) => v,
        Err(rt::OneOf2::A(crate::gitindex::Error::NotARepo)) => {
            return Err(rt::OneOf2::A(Error::NotARepo));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadGitFile)) => {
            return Err(rt::OneOf2::A(Error::BadGitFile));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::TooShort(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::TooShort(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadMagic)) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::BadMagic,
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::UnsupportedVersion(version))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::UnsupportedVersion(version),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::Truncated(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::Truncated(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadEntry(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::BadEntry(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadPath(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::BadPath(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadExtension(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::BadExtension(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::BadChecksum(at))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::BadChecksum(at),
            )));
        }
        Err(rt::OneOf2::A(crate::gitindex::Error::UnsupportedExtension(code))) => {
            return Err(rt::OneOf2::A(Error::Index(
                crate::gitindex::Error::UnsupportedExtension(code),
            )));
        }
        Err(e) => {
            return Err(match e {
                rt::OneOf2::A(_) => unreachable!(),
                rt::OneOf2::B(e) => rt::OneOf2::B(e),
            });
        }
    })
}

/// Opens a bare repository rooted directly at `path` (requiring a `HEAD` file and an `objects`
/// directory).
pub fn open_bare(path: &str) -> Result<Repo, rt::OneOf2<Error, IoError>> {
    let abs: Str = rt::path::resolve(path).map_err(rt::OneOf2::B)?;
    let st: Stat = match rt::sys::fs::stat(&abs) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(IoError {
            kind: IoKind::NotDir,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(e) => return Err(rt::OneOf2::B(e)),
    };
    if !matches!(st.kind, FileKind::Dir) {
        return Err(rt::OneOf2::A(Error::NotARepo));
    }
    let flavor: PathFlavor = rt::path::host_flavor();
    let head_path: Str = rt::path::join_in(flavor, &abs, "HEAD");
    let obj_path: Str = rt::path::join_in(flavor, &abs, "objects");
    let head_st: Stat = match rt::sys::fs::stat(&head_path) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(IoError {
            kind: IoKind::NotDir,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(e) => return Err(rt::OneOf2::B(e)),
    };
    let obj_st: Stat = match rt::sys::fs::stat(&obj_path) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(IoError {
            kind: IoKind::NotDir,
            ..
        }) => return Err(rt::OneOf2::A(Error::NotARepo)),
        Err(e) => return Err(rt::OneOf2::B(e)),
    };
    if !matches!(head_st.kind, FileKind::File) || !matches!(obj_st.kind, FileKind::Dir) {
        return Err(rt::OneOf2::A(Error::NotARepo));
    }
    let common_dir: Str = match 'try_15: {
        let cd_path: Str = rt::path::join_in(flavor, &abs, "commondir");
        let cd_bytes: Bytes = match rt::sys::fs::read_regular_bounded(&cd_path, MAX_POINTER_BYTES) {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Invalid,
                ..
            }) => break 'try_15 Err(rt::OneOf2::A(Error::BadGitFile)),
            Err(e) => break 'try_15 Err(rt::OneOf2::B(e)),
        };
        let raw = &cd_bytes[..];
        if rt::bytes::find_byte(raw, 0, raw.len() as u64, 0) < raw.len() as u64 {
            break 'try_15 Err(rt::OneOf2::A(Error::BadGitFile));
        }
        let mut end: u64 = raw.len() as u64;
        while end > 0 && (raw[(end - 1) as usize] == b'\n' || raw[(end - 1) as usize] == b'\r') {
            end -= 1;
        }
        if end == 0 {
            break 'try_15 Err(rt::OneOf2::A(Error::BadGitFile));
        }
        if rt::bytes::find_byte2(raw, 0, end, b'\n', b'\r') < end {
            break 'try_15 Err(rt::OneOf2::A(Error::BadGitFile));
        }
        let line: Str = match bytes_to_str(&raw[..end as usize]) {
            Ok(v) => v,
            Err(Malformed { .. }) => break 'try_15 Err(rt::OneOf2::A(Error::BadGitFile)),
        };
        Ok(
            match rt::path::resolve(&rt::path::join_in(flavor, &abs, &line)) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(rt::OneOf2::B(e)),
            },
        )
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(IoError {
            kind: IoKind::NotFound,
            ..
        })) => abs.clone(),
        Err(rt::OneOf2::A(Error::BadGitFile)) => return Err(rt::OneOf2::A(Error::BadGitFile)),
        Err(e) => return Err(e),
    };
    Ok(Repo {
        root: Str::new(),
        git_dir: abs.clone(),
        common_dir,
        prefix: Str::new(),
        bare: true,
    })
}

/// Opens a Git repository starting from `start`: discovers a working tree first, falling back to a
/// bare repository at `start`.
pub fn open(start: &str) -> Result<Repo, rt::OneOf2<Error, IoError>> {
    Ok(match discover(start) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Error::NotARepo)) => open_bare(start)?,
        Err(e) => return Err(e),
    })
}
