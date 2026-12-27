//! Raw-argv scanning, UTF-8 validation, config expansion, `parse_argv_bytes`, and help text for `bgrep`.
use crate::*;

/// The sentence a rendered error opens with: `error: ` dropped and the block cut at its blank
/// line, which is the wording this prefix map reads (the usage line and `--help` hint follow it).
pub fn head_of(text: &str) -> String {
    let body = text.strip_prefix("error: ").unwrap_or(text);
    let head = body.split_once("\n\n").map_or(body, |(head, _)| head);
    head.to_string()
}

/// Builds `BgrepCli`'s specification once so raw-argv scanners and the matcher share one truth.
pub fn cli_spec() -> args::Spec {
    args::SPEC
}

/// Whether the ASCII short option `-b` in `spec` consumes a value.
pub fn short_flag_takes_value(spec: &args::Spec, b: u8) -> bool {
    let tok: [u8; 2] = [b'-', b];
    args::next_value_words_bytes(spec, &tok) > 0
}

/// Whether the long option `a` (`--name`, no `=value`) in `spec` consumes a value.
pub fn long_flag_takes_value(spec: &args::Spec, a: &[u8]) -> bool {
    args::next_value_words_bytes(spec, a) > 0
}

/// Which argv token `rg` demands valid UTF-8 from: a pattern, a replacement, a text option value,
/// or a value that only has to be skipped because a path, glob, `-f` or `--ignore-file` may be arbitrary bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextNeed {
    Normal,
    Pattern,
    Replacement,
    FlagValue,
    Skip,
}

pub fn pattern_utf8_fault() -> Fault {
    Fault::Usage {
        msg: "hgrep: pattern given is not valid UTF-8".to_string(),
    }
}

pub fn replacement_utf8_fault() -> Fault {
    Fault::Usage {
        msg: "hgrep: error parsing flag -r: replacement value is not valid UTF-8".to_string(),
    }
}

pub fn bad_utf8_arg_fault(arg_no: usize, base_off: usize, seg: &[u8]) -> Option<Fault> {
    match (|| -> Result<Option<Fault>, Malformed> {
        bytes::validate_utf8(seg)?;
        Ok(None)
    })() {
        Ok(v) => v,
        Err(Malformed { at }) => {
            let bad: u8 = if at < seg.len() { seg[at] } else { 0 };
            let err = args::Utf8Error {
                index: arg_no,
                at: base_off + at,
                byte: bad,
            };
            Some(Fault::Usage {
                msg: format!("hgrep: {}", err.message()),
            })
        }
    }
}

pub fn long_flag_is_raw_or_glob(name: &str) -> bool {
    name == "--file"
        || name == "--ignore-file"
        || name == "--glob"
        || name == "--glob-not"
        || name == "--iglob"
}

pub fn short_flag_is_raw_or_glob(c: u8) -> bool {
    c == b'f' || c == b'g' || c == b'G'
}

/// The text of a raw argv token that is pure ASCII, or `""` when it holds a byte >= 0x80. Flag
/// names and the `-` / `--` markers are always ASCII, so whether a token is a flag never depends
/// on a lossy decode: every offset below is into the raw bytes themselves.
pub fn raw_ascii(b: &[u8]) -> String {
    let mut k: usize = 0;
    while k < b.len() {
        if b[k] >= 0x80 {
            return String::new();
        }
        k += 1;
    }
    from_utf8_lossy(b)
}

pub fn long_flag_is_raw_path(name: &str) -> bool {
    name == "--file" || name == "--ignore-file"
}

pub fn check_argv_utf8_impl(
    raw: &[Vec<u8>],
    check_globs: bool,
    target_os: u8,
) -> Result<(), Fault> {
    let spec = cli_spec();
    let tokens = raw;
    // Pass 1 (bytes only): does a flag supply the pattern (`-e`/`--regexp`/`-f`/`--file`), is
    // this `--files`, or is an info flag (`-h`/`--help`/`-V`/`--version`/`--type-list`) present?
    let mut pattern_flag = false;
    let mut files_mode = false;
    let mut info_flag = false;
    let mut skip_next = false;
    let mut after_dashdash = false;
    for b in tokens {
        let bytes = &b[..];
        if skip_next {
            skip_next = false;
        } else if !after_dashdash {
            if bytes.len() == 2 && bytes[0] == b'-' && bytes[1] == b'-' {
                after_dashdash = true;
            } else if bytes.len() >= 3 && bytes[0] == b'-' && bytes[1] == b'-' {
                let eq = find_byte(bytes, 0, bytes.len(), b'=');
                let name = raw_ascii(&bytes[..eq]);
                if name == "--regexp" || name == "--file" {
                    pattern_flag = true;
                    if eq >= bytes.len() {
                        skip_next = true;
                    }
                } else if name == "--files" {
                    files_mode = true;
                } else if name == "--help" || name == "--version" || name == "--type-list" {
                    info_flag = true;
                } else if eq >= bytes.len() && long_flag_takes_value(&spec, &bytes[..eq]) {
                    skip_next = true;
                }
            } else if bytes.len() >= 2 && bytes[0] == b'-' {
                let mut k: usize = 1;
                while k < bytes.len() {
                    let c = bytes[k];
                    if c >= 0x80 {
                        break;
                    }
                    if c == b'h' || c == b'V' {
                        info_flag = true;
                    }
                    if c == b'e' || c == b'f' {
                        pattern_flag = true;
                        if k + 1 == bytes.len() {
                            skip_next = true;
                        }
                        break;
                    }
                    if short_flag_takes_value(&spec, c) {
                        if k + 1 == bytes.len() {
                            skip_next = true;
                        }
                        break;
                    }
                    k += 1;
                }
            }
        }
    }
    // Pass 2: validate every non-path token `rg` needs text from, straight off the unsplit bytes.
    let mut need = TextNeed::Normal;
    let mut positional_done = false;
    let mut after_dashdash = false;
    let strict_all = target_os == 2;
    let mut idx: usize = 0;
    while idx < tokens.len() {
        let arg_no = idx + 1;
        let bytes = &tokens[idx][..];
        idx += 1;
        if matches!(need, TextNeed::Pattern) {
            if !std::str::from_utf8(bytes).is_ok() {
                return Err(pattern_utf8_fault());
            }
            need = TextNeed::Normal;
            continue;
        }
        if matches!(need, TextNeed::Replacement) {
            if !std::str::from_utf8(bytes).is_ok() {
                return Err(replacement_utf8_fault());
            }
            need = TextNeed::Normal;
            continue;
        }
        if matches!(need, TextNeed::FlagValue) {
            if let Some(err) = bad_utf8_arg_fault(arg_no, 0, bytes) {
                return Err(err);
            }
            need = TextNeed::Normal;
            continue;
        }
        if matches!(need, TextNeed::Skip) {
            if strict_all && let Some(err) = bad_utf8_arg_fault(arg_no, 0, bytes) {
                return Err(err);
            }
            need = TextNeed::Normal;
            continue;
        }
        if after_dashdash {
            if !positional_done {
                positional_done = true;
                if !pattern_flag && !files_mode && !std::str::from_utf8(bytes).is_ok() {
                    return Err(pattern_utf8_fault());
                }
            }
            if strict_all && let Some(err) = bad_utf8_arg_fault(arg_no, 0, bytes) {
                return Err(err);
            }
            continue;
        }
        if bytes.len() == 2 && bytes[0] == b'-' && bytes[1] == b'-' {
            after_dashdash = true;
            continue;
        }
        if bytes.len() >= 3 && bytes[0] == b'-' && bytes[1] == b'-' {
            let eq = find_byte(bytes, 0, bytes.len(), b'=');
            let has_eq = eq < bytes.len();
            if let Some(err) = bad_utf8_arg_fault(arg_no, 0, &bytes[..eq]) {
                return Err(err);
            }
            let name = raw_ascii(&bytes[..eq]);
            if name == "--regexp" {
                if has_eq {
                    let seg = &bytes[eq + 1..];
                    if !std::str::from_utf8(seg).is_ok() {
                        return Err(pattern_utf8_fault());
                    }
                } else {
                    need = TextNeed::Pattern;
                }
            } else if name == "--replace" {
                if has_eq {
                    let seg = &bytes[eq + 1..];
                    if !std::str::from_utf8(seg).is_ok() {
                        return Err(replacement_utf8_fault());
                    }
                } else {
                    need = TextNeed::Replacement;
                }
            } else if long_flag_is_raw_path(&name)
                || (!check_globs && long_flag_is_raw_or_glob(&name))
            {
                if has_eq {
                    if strict_all
                        && let Some(err) = bad_utf8_arg_fault(arg_no, eq + 1, &bytes[eq + 1..])
                    {
                        return Err(err);
                    }
                } else {
                    need = TextNeed::Skip;
                }
            } else if long_flag_takes_value(&spec, &bytes[..eq]) {
                if has_eq {
                    if let Some(err) = bad_utf8_arg_fault(arg_no, eq + 1, &bytes[eq + 1..]) {
                        return Err(err);
                    }
                } else {
                    need = TextNeed::FlagValue;
                }
            } else if has_eq && let Some(err) = bad_utf8_arg_fault(arg_no, eq + 1, &bytes[eq + 1..])
            {
                return Err(err);
            }
        } else if bytes.len() >= 2 && bytes[0] == b'-' {
            let mut k: usize = 1;
            let mut value_at = bytes.len();
            let mut not_flag = false;
            while k < bytes.len() {
                let c = bytes[k];
                if c >= 0x80 {
                    not_flag = true;
                    break;
                }
                if short_flag_takes_value(&spec, c) {
                    value_at = k;
                    break;
                }
                k += 1;
            }
            if value_at < bytes.len() {
                let c = bytes[value_at];
                let kind = if c == b'e' {
                    TextNeed::Pattern
                } else if c == b'r' {
                    TextNeed::Replacement
                } else if c == b'f' || (!check_globs && short_flag_is_raw_or_glob(c)) {
                    TextNeed::Skip
                } else {
                    TextNeed::FlagValue
                };
                if value_at + 1 < bytes.len() {
                    let mut start = value_at + 1;
                    if bytes[start] == b'=' {
                        start += 1;
                    }
                    let seg = &bytes[start..];
                    if matches!(kind, TextNeed::Pattern) && !std::str::from_utf8(seg).is_ok() {
                        return Err(pattern_utf8_fault());
                    }
                    if matches!(kind, TextNeed::Replacement) && !std::str::from_utf8(seg).is_ok() {
                        return Err(replacement_utf8_fault());
                    }
                    if (matches!(kind, TextNeed::FlagValue) || strict_all)
                        && let Some(err) = bad_utf8_arg_fault(arg_no, start, seg)
                    {
                        return Err(err);
                    }
                } else {
                    need = kind;
                }
            } else if not_flag {
                if !check_globs && !info_flag && !positional_done && !pattern_flag && !files_mode {
                    return Err(pattern_utf8_fault());
                }
                if let Some(err) = bad_utf8_arg_fault(arg_no, 0, bytes) {
                    return Err(err);
                }
            }
        } else {
            if !positional_done {
                positional_done = true;
                if !pattern_flag && !files_mode && !std::str::from_utf8(bytes).is_ok() {
                    return Err(pattern_utf8_fault());
                }
            }
            if strict_all && let Some(err) = bad_utf8_arg_fault(arg_no, 0, bytes) {
                return Err(err);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn check_argv_utf8(raw: &[Vec<u8>]) -> Result<(), Fault> {
    check_argv_utf8_impl(raw, false, 0)?;
    Ok(())
}

pub fn check_argv_utf8_cli(raw: &[Vec<u8>], target_os: u8) -> Result<(), Fault> {
    check_argv_utf8_impl(raw, true, target_os)?;
    Ok(())
}

/// Owned raw byte copies of UTF-8 argv or config words.
pub fn roots_from_text(words: &[String]) -> Vec<Vec<u8>> {
    let mut out = Vec::with_capacity(words.len());
    for w in words {
        let mut b = Vec::with_capacity(w.len());
        b.extend_from_slice(w.as_bytes());
        out.push(b);
    }
    out
}

/// Parses a ripgrep-format config file into CLI arguments: strips an optional UTF-8 BOM, splits on
/// newlines, trims surrounding whitespace, and skips blank lines and `#` comments.
pub fn parse_config_bytes(raw: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut lo: usize = if raw.len() >= 3 && raw[0] == 0xEF && raw[1] == 0xBB && raw[2] == 0xBF {
        3
    } else {
        0
    };
    while lo < raw.len() {
        let nl = find_byte(raw, lo, raw.len(), b'\n');
        let line = from_utf8_lossy(&raw[lo..nl]).trim_ascii().to_string();
        if !line.is_empty() && line.as_bytes()[0] != b'#' {
            out.push(line.to_string());
        }
        if nl >= raw.len() {
            break;
        }
        lo = nl + 1;
    }
    out
}

pub fn resolve_config_env() -> Option<(String, String)> {
    if let Some(p) = sys::Env::var("HGREP_CONFIG_PATH")
        && !p.is_empty()
    {
        return Some(("HGREP_CONFIG_PATH".to_string(), p));
    }
    if let Some(p) = sys::Env::var("RIPGREP_CONFIG_PATH")
        && !p.is_empty()
    {
        return Some(("RIPGREP_CONFIG_PATH".to_string(), p));
    }
    None
}

pub fn argv_has_no_config_bytes(raw_argv: &[Vec<u8>]) -> bool {
    let spec = cli_spec();
    let mut skip_next = false;
    for b in raw_argv {
        let a = &b[..];
        if skip_next {
            skip_next = false;
            continue;
        }
        if a.len() == 2 && a[0] == b'-' && a[1] == b'-' {
            break;
        }
        if a == b"--no-config" {
            return true;
        }
        if a.len() >= 3 && a[0] == b'-' && a[1] == b'-' {
            let eq = find_byte(a, 0, a.len(), b'=');
            if eq >= a.len() && long_flag_takes_value(&spec, a) {
                skip_next = true;
            }
        } else if a.len() >= 2 && a[0] == b'-' {
            for k in 1..a.len() {
                if a[k] >= 0x80 {
                    break;
                }
                if short_flag_takes_value(&spec, a[k]) {
                    skip_next = k + 1 == a.len();
                    break;
                }
            }
        }
    }
    false
}

pub fn clone_raw_argv(raw_argv: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out = Vec::with_capacity(raw_argv.len());
    for b in raw_argv {
        out.push(b.clone());
    }
    out
}

pub fn normalize_short_eq_bytes(raw_argv: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let spec = cli_spec();
    let mut out = Vec::with_capacity(raw_argv.len());
    let mut skip_next = false;
    let mut i: usize = 0;
    while i < raw_argv.len() {
        let item = raw_argv[i].clone();
        let a = &item[..];
        i += 1;
        if skip_next {
            skip_next = false;
            out.push(item);
            continue;
        }
        if a.len() == 2 && a[0] == b'-' && a[1] == b'-' {
            out.push(item);
            while i < raw_argv.len() {
                out.push(raw_argv[i].clone());
                i += 1;
            }
            break;
        }
        if a.len() >= 2 && a[0] == b'-' && a[1] == b'-' {
            let eq = find_byte(a, 0, a.len(), b'=');
            if eq >= a.len() && long_flag_takes_value(&spec, a) {
                skip_next = true;
            }
            out.push(item);
            continue;
        }
        let mut at = a.len();
        if a.len() >= 2 && a[0] == b'-' {
            let mut k: usize = 1;
            while k < a.len() {
                if a[k] >= 0x80 {
                    break;
                }
                if short_flag_takes_value(&spec, a[k]) {
                    at = k;
                    if k + 1 == a.len() {
                        skip_next = true;
                    }
                    break;
                }
                k += 1;
            }
        }
        if at + 1 >= a.len() || a[at + 1] != b'=' {
            out.push(item);
        } else {
            out.push(path_bytes(&a[..at + 1]));
            out.push(path_bytes(&a[at + 2..]));
        }
    }
    out
}

pub fn flag_label_for_bytes(raw_argv: &[Vec<u8>], long_flag: &str, short_flag: &str) -> String {
    let mut i = raw_argv.len();
    while i > 0 {
        i -= 1;
        let a = raw_ascii(&raw_argv[i][..]);
        if a == *long_flag || a.starts_with(&format!("{long_flag}=")) {
            return long_flag.to_string();
        }
        if !short_flag.is_empty()
            && a.len() >= 2
            && a.as_bytes()[0] == b'-'
            && a.as_bytes()[1] != b'-'
            && a.contains(&short_flag[1..])
        {
            return short_flag.to_string();
        }
    }
    long_flag.to_string()
}

pub fn map_cli_usage_bytes(raw_argv: &[Vec<u8>], u: &args::Usage) -> Fault {
    match &u.kind {
        args::UsageKind::Completion => Fault::Help,
        args::UsageKind::Help => Fault::Help,
        args::UsageKind::Version => Fault::Version,
        args::UsageKind::Error => {
            let msg = head_of(&u.message);
            if msg.starts_with("unexpected argument '") && msg.ends_with("' found") {
                let tok = &msg[21..msg.len() - 7];
                return usage_err(format!("hgrep: unrecognized flag '{tok}'"));
            }
            if msg.starts_with("a value is required for '") && !raw_argv.is_empty() {
                let last =
                    path::OsPath::from_bytes(&raw_argv[raw_argv.len() - 1][..]).display_safe();
                let tok = if last.starts_with("--") {
                    last.clone()
                } else if last.len() >= 2 {
                    format!("-{}", &last[last.len() - 1..])
                } else {
                    last.clone()
                };
                return usage_err(format!("hgrep: flag '{tok}' requires a value"));
            }
            usage_err(format!("hgrep: {msg}"))
        }
    }
}

pub fn expand_config_argv_bytes(raw_argv: &[Vec<u8>]) -> Vec<Vec<u8>> {
    if argv_has_no_config_bytes(raw_argv) {
        return clone_raw_argv(raw_argv);
    }
    let Some((var_name, path)) = resolve_config_env() else {
        return clone_raw_argv(raw_argv);
    };
    let mut raw = Vec::with_capacity(512);
    let ok = match (|| -> Result<bool, sys::IoError> {
        sys::Fs::read_into(&path, &mut raw)?;
        Ok(true)
    })() {
        Ok(v) => v,
        Err(sys::IoError { kind, .. }) => {
            sys::Stdio::eprintln(&format!(
                "hgrep: failed to read the file specified in {var_name}: {path}: {kind}"
            ));
            false
        }
    };
    if !ok {
        return clone_raw_argv(raw_argv);
    }
    let cfg_words = parse_config_bytes(&raw[..]);
    let mut out = roots_from_text(&cfg_words[..]);
    out.reserve(raw_argv.len());
    for b in raw_argv {
        out.push(b.clone());
    }
    out
}

pub fn format_type_list_for_argv_bytes(raw_argv: &[Vec<u8>]) -> String {
    let normalized = normalize_short_eq_bytes(raw_argv);
    let spec = cli_spec();
    let m_opt: Option<args::Matches> = (|| -> Result<Option<args::Matches>, args::Usage> {
        Ok(Some(args::matches_bytes(spec, &normalized[..])?))
    })()
    .unwrap_or(None);
    let m = match &m_opt {
        Some(v) => v.clone(),
        None => {
            return format_type_list();
        }
    };
    let customized = 'scan: {
        for h in &m.hits {
            let f = m.spec.field(h.arg);
            if f == "type_add" || f == "type_clear" {
                break 'scan true;
            }
        }
        false
    };
    if !customized {
        return format_type_list();
    }
    let mut defs = type_defs_builtin();
    for h in &m.hits {
        let f = m.spec.field(h.arg);
        if let Some(val) = &h.text {
            if f == "type_add" {
                let _ = match (|| -> Result<bool, Fault> {
                    type_defs_add(&mut defs, val)?;
                    Ok(true)
                })() {
                    Ok(v) => v,
                    Err(Fault::Usage { .. }) => false,
                    Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
                };
            } else if f == "type_clear" {
                type_defs_clear(&mut defs, val);
            }
        }
    }
    format_type_list_from(&defs[..])
}

/// Parses raw OS-byte CLI arguments (excluding `argv[0]`) without `.display_safe()` pre-conversion.
pub fn parse_argv_bytes(raw_argv: &[Vec<u8>]) -> Result<Options, Fault> {
    let normalized = normalize_short_eq_bytes(raw_argv);
    let spec = cli_spec();
    let m = match args::matches_bytes(spec, &normalized[..]) {
        Ok(v) => v,
        Err(u) => {
            return Err(map_cli_usage_bytes(raw_argv, &u));
        }
    };
    let mut o = Options::new();
    let mut case_mode = CaseMode::Sensitive;
    let mut unrestricted: usize = 0;
    let mut ctx_val: Option<usize> = None;
    let mut before_val: Option<usize> = None;
    let mut after_val: Option<usize> = None;
    let mut raw_pos: Vec<Vec<u8>> = Vec::new();
    let mut want_type_list = false;
    let mut defs_init = false;
    let mut type_defs: Vec<TypeDef> = Vec::new();
    let mut type_ops_name: Vec<String> = Vec::new();
    let mut type_ops_inc: Vec<bool> = Vec::new();
    let mut glob_raw: Vec<String> = Vec::new();
    let mut glob_ci: Vec<bool> = Vec::new();
    for h in &m.hits {
        let f = m.spec.field(h.arg);
        if f == "type_list" {
            want_type_list = true;
        } else if f == "no_encoding" {
            o.encoding = Encoding::Auto;
        } else if f == "json" {
            o.json = true;
            o.mode = Mode::Lines;
        } else if f == "files" {
            o.mode = Mode::Files;
            o.json = false;
        } else if f == "count" {
            o.mode = Mode::Count;
            o.json = false;
        } else if f == "count_matches" {
            o.mode = Mode::CountMatches;
            o.json = false;
        } else if f == "include_zero" {
            o.include_zero = true;
        } else if f == "no_include_zero" {
            o.include_zero = false;
        } else if f == "sort_files" {
            o.sort_mode = SortMode::Path;
        } else if f == "no_sort_files" {
            o.sort_mode = SortMode::None;
        } else if f == "files_with_matches" {
            o.mode = Mode::List;
            o.json = false;
        } else if f == "files_without_match" {
            o.mode = Mode::FilesWithoutMatch;
            o.json = false;
        } else if f == "hidden" {
            o.hidden = true;
        } else if f == "no_hidden" {
            o.hidden = false;
        } else if f == "no_ignore" {
            o.no_ignore = true;
        } else if f == "no_ignore_vcs" {
            o.no_ignore_vcs = true;
        } else if f == "no_ignore_parent" {
            o.no_ignore_parent = true;
        } else if f == "no_require_git" {
            o.no_require_git = true;
        } else if f == "follow" {
            o.follow = true;
        } else if f == "no_follow" {
            o.follow = false;
        } else if f == "vimgrep" {
            o.vimgrep = true;
        } else if f == "stats" {
            o.stats = true;
        } else if f == "passthru" {
            o.passthru = true;
            before_val = None;
            after_val = None;
            ctx_val = None;
        } else if f == "trim" {
            o.trim = true;
        } else if f == "crlf" {
            o.crlf = true;
            o.null_data = false;
        } else if f == "no_crlf" {
            o.crlf = false;
        } else if f == "unrestricted" {
            // Each level lands in argv order, so a later `--no-hidden` / `--no-ignore` wins:
            // `-uu --no-hidden` keeps hidden off instead of being clobbered after the loop.
            unrestricted += 1;
            if unrestricted == 1 {
                o.no_ignore = true;
            } else if unrestricted == 2 {
                o.hidden = true;
            } else if unrestricted == 3 {
                o.binary = true;
                o.text = false;
            }
        } else if f == "ignore_case" {
            case_mode = CaseMode::Insensitive;
        } else if f == "case_sensitive" {
            case_mode = CaseMode::Sensitive;
        } else if f == "smart_case" {
            case_mode = CaseMode::Smart;
        } else if f == "fixed_strings" {
            o.fixed = true;
        } else if f == "multiline" {
            o.multiline = true;
        } else if f == "no_multiline" {
            o.multiline = false;
        } else if f == "multiline_dotall" {
            o.multiline_dotall = true;
        } else if f == "no_multiline_dotall" {
            o.multiline_dotall = false;
        } else if f == "pcre2" {
            o.engine = RegexEngine::Pcre2;
        } else if f == "no_pcre2" {
            o.engine = RegexEngine::Default;
        } else if f == "auto_hybrid_regex" {
            o.engine = RegexEngine::Auto;
        } else if f == "text" {
            o.text = true;
            o.binary = false;
        } else if f == "binary" {
            o.binary = true;
            o.text = false;
        } else if f == "search_zip" {
            o.search_zip = true;
        } else if f == "no_search_zip" {
            o.search_zip = false;
        } else if f == "cache" {
            o.cache = Some(true);
        } else if f == "no_cache" {
            o.cache = Some(false);
        } else if f == "mmap" {
            o.mmap = MmapMode::Always;
        } else if f == "no_mmap" {
            o.mmap = MmapMode::Never;
        } else if f == "no_messages" {
            o.no_messages = true;
        } else if f == "invert_match" {
            o.invert = true;
        } else if f == "word_regexp" {
            o.word = true;
            o.line_regexp = false;
        } else if f == "line_regexp" {
            o.line_regexp = true;
            o.word = false;
        } else if f == "only_matching" {
            o.only_matching = true;
        } else if f == "quiet" {
            o.quiet = true;
        } else if f == "pretty" {
            o.color = sys::ColorMode::Always;
            o.heading = true;
            o.explicit_heading = true;
            o.line_number = true;
            o.explicit_line_number = true;
        } else if f == "null_sep" {
            o.null_sep = true;
        } else if f == "null_data" {
            o.null_data = true;
            o.crlf = false;
        } else if f == "no_unicode" || f == "no_pcre2_unicode" {
            o.no_unicode = true;
        } else if f == "unicode" || f == "pcre2_unicode" {
            o.no_unicode = false;
        } else if f == "no_glob_case_insensitive" {
            o.no_glob_case_insensitive = true;
            o.glob_case_insensitive = false;
        } else if f == "no_ignore_dot" {
            o.no_ignore_dot = true;
        } else if f == "no_ignore_global" {
            o.no_ignore_global = true;
        } else if f == "no_ignore_exclude" {
            o.no_ignore_exclude = true;
        } else if f == "no_ignore_files" {
            o.no_ignore_files = true;
        } else if f == "ignore_file_case_insensitive" {
            o.ignore_file_case_insensitive = true;
        } else if f == "one_file_system" {
            o.one_file_system = true;
        } else if f == "require_git" {
            o.no_require_git = false;
        } else if f == "column" {
            o.column = true;
            o.explicit_column = true;
        } else if f == "no_column" {
            o.column = false;
            o.explicit_column = true;
        } else if f == "byte_offset" {
            o.byte_offset = true;
        } else if f == "no_byte_offset" {
            o.byte_offset = false;
        } else if f == "heading" {
            o.heading = true;
            o.explicit_heading = true;
        } else if f == "no_heading" {
            o.heading = false;
            o.explicit_heading = true;
        } else if f == "with_filename" {
            o.with_filename = true;
            o.explicit_filename = true;
        } else if f == "no_filename" {
            o.with_filename = false;
            o.explicit_filename = true;
        } else if f == "line_number" {
            o.line_number = true;
            o.explicit_line_number = true;
        } else if f == "no_line_number" {
            o.line_number = false;
            o.explicit_line_number = true;
        } else if f == "no_context_separator" {
            o.context_separator = None;
        } else if f == "glob_case_insensitive" {
            o.glob_case_insensitive = true;
            o.no_glob_case_insensitive = false;
        } else if f == "max_columns_preview" {
            o.max_columns_preview = true;
        } else if f == "no_max_columns_preview" {
            o.max_columns_preview = false;
        } else if f == "line_buffered" {
            o.buffer = BufferMode::Line;
        } else if f == "block_buffered" {
            o.buffer = BufferMode::Block;
        } else if f == "ignore_file" {
            let os_p = h.os_path();
            o.ignore_files.push(os_p.display_safe());
            o.raw_ignore_files.push(os_p);
        } else if f == "file" {
            let os_p = h.os_path();
            o.pattern_files.push(os_p.display_safe());
            o.raw_pattern_files.push(os_p);
        } else if f == "positionals" {
            raw_pos.push(h.os_path().into_bytes());
        } else if let Some(val) = &h.text {
            if f == "threads" {
                o.threads = count_value(val, &flag_label_for_bytes(raw_argv, "--threads", "-j"))?;
            } else if f == "sort" {
                o.sort_mode = sort_value(val, false)?;
            } else if f == "sortr" {
                o.sort_mode = sort_value(val, true)?;
            } else if f == "after_context" {
                after_val = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--after-context", "-A"),
                )?);
                o.passthru = false;
            } else if f == "before_context" {
                before_val = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--before-context", "-B"),
                )?);
                o.passthru = false;
            } else if f == "context" {
                ctx_val = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--context", "-C"),
                )?);
                o.passthru = false;
            } else if f == "max_count" {
                o.limit = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--max-count", "-m"),
                )?);
            } else if f == "max_depth" {
                o.max_depth = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--max-depth", "-d"),
                )?);
            } else if f == "maxdepth" {
                o.max_depth = Some(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--maxdepth", "-d"),
                )?);
            } else if f == "max_filesize" {
                o.max_filesize = Some(parse_filesize(val)?);
            } else if f == "max_columns" {
                o.max_columns = opt_max_cols(count_value(
                    val,
                    &flag_label_for_bytes(raw_argv, "--max-columns", "-M"),
                )?);
            } else if f == "replace" {
                o.replace = Some(val.to_string());
            } else if f == "color" {
                o.color = color_value(val)?;
            } else if f == "colors" {
                apply_color_spec(&mut o.colors, val)?;
            } else if f == "field_match_separator" {
                o.field_sep = FieldSep {
                    custom: true,
                    bytes: unescape_field_sep(val),
                };
            } else if f == "field_context_separator" {
                o.field_context_sep = FieldSep {
                    custom: true,
                    bytes: unescape_field_sep(val),
                };
            } else if f == "path_separator" {
                // `rg` unescapes C-style escapes first, then takes exactly one byte; the empty
                // value unsets it and restores `/`.
                let (sep, bytes) = unescape_sep(val);
                if bytes == 0 {
                    o.path_separator = None;
                } else if bytes != 1 {
                    return Err(usage_err(format!(
                        "hgrep: error parsing flag --path-separator: A path separator must be exactly one byte, but the given separator is {bytes} bytes: {val}"
                    )));
                } else if sep >= 128 {
                    return Err(usage_err("hgrep: error parsing flag --path-separator: a separator byte at or above \\x80 is not valid UTF-8".to_string()));
                } else {
                    o.path_separator = Some(sep);
                }
            } else if f == "hyperlink_format" {
                o.hyperlink = hyperlink_value(val)?;
            } else if f == "context_separator" {
                o.context_separator = Some(val.to_string());
            } else if f == "glob" {
                validate_glob(val)?;
                glob_raw.push(val.to_string());
                glob_ci.push(false);
            } else if f == "glob_not" {
                let neg = match val.strip_prefix('!') {
                    Some(rest) => rest.to_string(),
                    None => format!("!{val}"),
                };
                validate_glob(&neg)?;
                glob_raw.push(neg);
                glob_ci.push(false);
            } else if f == "iglob" {
                validate_glob(val)?;
                glob_raw.push(val.to_string());
                glob_ci.push(true);
            } else if f == "type_add" {
                if !defs_init {
                    type_defs = type_defs_builtin();
                    defs_init = true;
                }
                type_defs_add(&mut type_defs, val)?;
            } else if f == "type_clear" {
                if !defs_init {
                    type_defs = type_defs_builtin();
                    defs_init = true;
                }
                type_defs_clear(&mut type_defs, val);
            } else if f == "want_type" {
                type_ops_name.push(val.to_string());
                type_ops_inc.push(true);
            } else if f == "type_not" {
                type_ops_name.push(val.to_string());
                type_ops_inc.push(false);
            } else if f == "encoding" {
                o.encoding = parse_encoding_mode(val)?;
            } else if f == "engine" {
                o.engine = parse_engine_mode(val)?;
            } else if f == "regexp" {
                o.patterns.push(val.to_string());
            }
        }
    }
    if want_type_list {
        return Err(Fault::TypeList);
    }
    for gi in 0..glob_raw.len() {
        let ci = glob_ci[gi] || o.glob_case_insensitive;
        o.globs.push(if ci {
            walker::Glob::parse_case_insensitive(&glob_raw[gi])
        } else {
            walker::Glob::parse(&glob_raw[gi])
        });
    }
    if !type_ops_name.is_empty() {
        if !defs_init {
            type_defs = type_defs_builtin();
        }
        for ti in 0..type_ops_name.len() {
            type_filter_add_from(
                &type_defs[..],
                &mut o.types,
                &type_ops_name[ti],
                type_ops_inc[ti],
            )?;
        }
    }
    o.before = before_val.or(ctx_val).unwrap_or(0);
    o.after = after_val.or(ctx_val).unwrap_or(0);
    if matches!(o.mode, Mode::Files) {
        o.roots = raw_pos;
    } else if !o.patterns.is_empty() || !o.pattern_files.is_empty() {
        o.query = if !o.patterns.is_empty() {
            o.patterns[0].clone()
        } else {
            String::new()
        };
        o.roots = raw_pos;
    } else if raw_pos.is_empty() {
        return Err(usage_err(USAGE_LINE.to_string()));
    } else {
        let first_b = match remove_at(&mut raw_pos, 0) {
            Ok(v) => v,
            Err(NotFound) => {
                return Err(usage_err(USAGE_LINE.to_string()));
            }
        };
        let first = match to_str(&first_b[..]) {
            Ok(v) => v,
            Err(Malformed { .. }) => {
                return Err(pattern_utf8_fault());
            }
        };
        o.pattern_from_positional = true;
        o.query = first.clone();
        o.patterns.push(first);
        o.roots = raw_pos;
    }
    o.case_mode = case_mode;
    if o.null_data {
        o.text = true;
    }
    o.ignore_case = resolve_case(case_mode, &o.patterns[..], o.fixed, o.engine);
    if o.roots.is_empty() {
        o.implicit_root = true;
        o.roots.push(path_bytes(b"."));
    }
    Ok(o)
}

/// The one release fact: `--version` and the `--help` header both read it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// The `--version` line, derived from `VERSION_TRIPLE`.
pub const VERSION_TEXT: &str = concat!("hgrep ", env!("CARGO_PKG_VERSION"));

pub const USAGE_LINE: &str = "usage: hgrep [OPTIONS] PATTERN [PATH ...]";

pub const HELP_TEXT: &str = include_str!("../help.txt");

/// The full `--help` text: `VERSION_TEXT` heads it, so the header and `--version` cannot drift.
pub fn help_text() -> String {
    format!("{VERSION_TEXT}\n{HELP_TEXT}")
}
