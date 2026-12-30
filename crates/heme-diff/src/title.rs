//! `apps/bdiff/title.blood`.
use crate::*;

pub(crate) const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum TimeLayout {
    Ctime,
    Iso,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Quote {
    Single,
    Double,
}

/// Matches GNU diff's `LC_TIME` selection for context headers, env-only (no
/// `setlocale`): `C`, `POSIX`, and unset/empty values keep ctime; any other
/// locale uses full ISO.
pub(crate) fn context_time_layout() -> TimeLayout {
    for &key in ["LC_ALL", "LC_TIME", "LANG"].iter() {
        if let Some(v) = rt::sys::env::var_non_empty(key) {
            return if v == "C" || v == "POSIX" {
                TimeLayout::Ctime
            } else {
                TimeLayout::Iso
            };
        }
    }
    TimeLayout::Ctime
}

pub(crate) fn timestamp(t: Timestamp, context: bool) -> Result<Str, IoError> {
    let offset = rt::sys::clock::zone_offset(t)?;
    let dt = rt::time::at_offset(t, offset);
    let date = dt.date;
    let time = dt.time;
    let zero = rt::text::Char(b'0' as u32);
    let mut s: Str = Str::new();
    if context {
        let day: &str = match rt::time::weekday(date) {
            Weekday::Mon => "Mon",
            Weekday::Tue => "Tue",
            Weekday::Wed => "Wed",
            Weekday::Thu => "Thu",
            Weekday::Fri => "Fri",
            Weekday::Sat => "Sat",
            Weekday::Sun => "Sun",
        };
        s.push_str(&rt::text(&[&day, &" "]));
        s.push_str(MONTHS[(date.month as u64 - 1) as usize]);
        s.push_str(" ");
        rt::text::push_u64_pad_start(&mut s, date.day as u64, 2, rt::text::Char(b' ' as u32));
    } else {
        s.push_str(&rt::text(&[&date.year, &"-"]));
        rt::text::push_u64_pad_start(&mut s, date.month as u64, 2, zero);
        s.push_str("-");
        rt::text::push_u64_pad_start(&mut s, date.day as u64, 2, zero);
    }
    s.push_str(" ");
    rt::text::push_u64_pad_start(&mut s, time.hour as u64, 2, zero);
    s.push_str(":");
    rt::text::push_u64_pad_start(&mut s, time.minute as u64, 2, zero);
    s.push_str(":");
    rt::text::push_u64_pad_start(&mut s, time.second as u64, 2, zero);
    if context {
        s.push_str(&rt::text(&[&" ", &date.year]));
    } else {
        s.push_str(".");
        rt::text::push_u64_pad_start(&mut s, time.nano as u64, 9, zero);
        let mins = (if offset < 0 { 0 - offset } else { offset }) as u64 / 60;
        s.push_str(if offset < 0 { " -" } else { " +" });
        rt::text::push_u64_pad_start(&mut s, mins / 60, 2, zero);
        rt::text::push_u64_pad_start(&mut s, mins % 60, 2, zero);
    }
    Ok(s)
}

/// Appends `raw` wrapped in `quote` using GNU's C-locale escapes (strictly
/// printable ASCII). Under `PathFlavor.Windows`, native `'\\'` emits as `'/'`.
pub(crate) fn push_c_quoted(out: &mut Str, raw: &[u8], quote: Quote, flavor: PathFlavor) {
    let win = matches!(flavor, PathFlavor::Windows);
    let delim: u8 = match quote {
        Quote::Single => b'\'',
        Quote::Double => b'"',
    };
    rt::text::push_byte(out, delim);
    for &b in raw.iter() {
        let c = if win && b == b'\\' { b'/' } else { b };
        match c {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            7 => out.push_str("\\a"),
            8 => out.push_str("\\b"),
            11 => out.push_str("\\v"),
            12 => out.push_str("\\f"),
            b'\\' => out.push_str("\\\\"),
            _ => {
                if c == delim {
                    rt::text::push_byte(out, b'\\');
                    rt::text::push_byte(out, delim);
                } else if c >= b' ' && c < 127 {
                    rt::text::push_byte(out, c);
                } else {
                    rt::text::push_byte(out, b'\\');
                    rt::text::push_byte(out, b'0' + (c >> 6));
                    rt::text::push_byte(out, b'0' + ((c >> 3) & 7));
                    rt::text::push_byte(out, b'0' + (c & 7));
                }
            }
        }
    }
    rt::text::push_byte(out, delim);
}

/// GNU's C-locale pathname quoting. Under `PathFlavor.Windows`, native `'\\'`
/// directory separators emit as `'/'` in diff and patch headers so `git apply`
/// and GNU patch accept them while C-quoting and octal escapes stay identical.
/// Under `PathFlavor.Posix`, literal `'\\'` bytes in filenames stay intact.
pub(crate) fn push_name_in(out: &mut Bytes, path: &[u8], flavor: PathFlavor) {
    let win = matches!(flavor, PathFlavor::Windows);
    let quoted = 'find_3: {
        for &raw in path.iter() {
            let c = if win && raw == b'\\' { b'/' } else { raw };
            if c <= b' ' || c >= 127 || c == b'"' || c == b'\\' {
                break 'find_3 true;
            }
        }
        false
    };
    if !quoted {
        if !win {
            rt::push_bytes(out, path);
            return;
        }
        for &raw in path.iter() {
            rt::push_byte(out, if raw == b'\\' { b'/' } else { raw });
        }
        return;
    }
    let mut escaped = Str::new();
    push_c_quoted(&mut escaped, path, Quote::Double, flavor);
    rt::push_bytes(out, escaped.as_bytes());
}

pub(crate) fn title_in(
    f: &File,
    label: &Option<OsPath>,
    context: bool,
    flavor: PathFlavor,
) -> Result<Bytes, IoError> {
    let mut out = Bytes::with_capacity((f.path.len() + 48) as usize);
    if let Some(name) = label {
        rt::push_bytes(&mut out, name.view_of());
    } else {
        push_name_in(&mut out, f.path.view_of(), flavor);
        rt::push_byte(&mut out, b'\t');
        rt::push_bytes(&mut out, timestamp(f.modified, context)?.as_bytes());
    }
    Ok(out)
}

pub(crate) fn push_preamble(
    out: &mut Bytes,
    o: &Options,
    pair: &Pair,
    flavor: PathFlavor,
) -> Result<(), IoError> {
    if pair.child {
        rt::push_bytes(out, "diff".as_bytes());
        rt::push_bytes(out, &o.switches);
        rt::push_byte(out, b' ');
        push_file(out, &pair.a, &o.label_a, NameStyle::Command, flavor);
        rt::push_byte(out, b' ');
        push_file(out, &pair.b, &o.label_b, NameStyle::Command, flavor);
        rt::push_byte(out, b'\n');
    }
    if matches!(o.style, Style::Unified | Style::Context) {
        let context = matches!(o.style, Style::Context);
        let ctime = context && matches!(o.time_layout, TimeLayout::Ctime);
        let a = title_in(&pair.a, &o.label_a, ctime, flavor)?;
        let b = title_in(&pair.b, &o.label_b, ctime, flavor)?;
        heme_diff_lib::push_title(
            out,
            if context { "*** " } else { "--- " },
            &a,
            o.presentation.color,
        );
        heme_diff_lib::push_title(
            out,
            if context { "--- " } else { "+++ " },
            &b,
            o.presentation.color,
        );
    };
    Ok(())
}
