//! `apps/bdiff/title.blood`.
use crate::*;

pub(crate) const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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

/// GNU's C-locale pathname quoting. Under `PathFlavor.Windows`, native `'\\'`
/// directory separators emit as `'/'` in diff and patch headers so `git apply`
/// and GNU patch accept them while C-quoting and octal escapes stay identical.
/// Under `PathFlavor.Posix`, literal `'\\'` bytes in filenames stay intact.
pub(crate) fn push_name_in(out: &mut Bytes, path: &[u8], flavor: PathFlavor) {
    let win = matches!(flavor, PathFlavor::Windows);
    let quoted = 'find_1: {
        for &raw in path.iter() {
            let c = if win && raw == b'\\' { b'/' } else { raw };
            if c <= b' ' || c >= 127 || c == b'"' || c == b'\\' {
                break 'find_1 true;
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
    rt::push_byte(out, b'"');
    for &raw in path.iter() {
        let c = if win && raw == b'\\' { b'/' } else { raw };
        match c {
            b'\n' => rt::push_bytes(out, "\\n".as_bytes()),
            b'\r' => rt::push_bytes(out, "\\r".as_bytes()),
            b'\t' => rt::push_bytes(out, "\\t".as_bytes()),
            7 => rt::push_bytes(out, "\\a".as_bytes()),
            8 => rt::push_bytes(out, "\\b".as_bytes()),
            11 => rt::push_bytes(out, "\\v".as_bytes()),
            12 => rt::push_bytes(out, "\\f".as_bytes()),
            b'"' | b'\\' => {
                rt::push_byte(out, b'\\');
                rt::push_byte(out, c);
            }
            _ => {
                if c < b' ' || c >= 127 {
                    rt::push_byte(out, b'\\');
                    rt::push_byte(out, b'0' + (c >> 6));
                    rt::push_byte(out, b'0' + ((c >> 3) & 7));
                    rt::push_byte(out, b'0' + (c & 7));
                } else {
                    rt::push_byte(out, c);
                }
            }
        }
    }
    rt::push_byte(out, b'"');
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

pub(crate) fn push_preamble_in(
    out: &mut Bytes,
    o: &Options,
    pair: &Pair,
    flavor: PathFlavor,
) -> Result<(), IoError> {
    if pair.child {
        rt::push_bytes(out, "diff".as_bytes());
        rt::push_bytes(out, &o.switches);
        rt::push_byte(out, b' ');
        push_file_in(out, &pair.a, &o.label_a, true, flavor);
        rt::push_byte(out, b' ');
        push_file_in(out, &pair.b, &o.label_b, true, flavor);
        rt::push_byte(out, b'\n');
    }
    if matches!(o.style, Style::Unified | Style::Context) {
        let context = matches!(o.style, Style::Context);
        let a = title_in(&pair.a, &o.label_a, context, flavor)?;
        let b = title_in(&pair.b, &o.label_b, context, flavor)?;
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

pub(crate) fn push_preamble(out: &mut Bytes, o: &Options, pair: &Pair) -> Result<(), IoError> {
    push_preamble_in(out, o, pair, rt::path::host_flavor())
}
