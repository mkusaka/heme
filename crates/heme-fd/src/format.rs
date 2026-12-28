//! `apps/bfd/format.blood`.
use crate::*;

/// One piece of a format template: literal text, or one of fd's five placeholders.
#[derive(Clone, Debug)]
pub enum FmtTok {
Text(Bytes),
/// `{}`: the whole path.
Path,
/// `{/}`: the basename.
Base,
/// `{//}`: the parent directory.
Parent,
/// `{.}`: the path without its extension.
Stem,
/// `{/.}`: the basename without its extension.
BaseStem,
}

#[derive(Debug)]
pub struct FmtTemplate {
pub toks: Vec<FmtTok>,
}

/// The placeholder starting at `at` in `raw`, longest spelling first so `{//}` never reads as
/// `{/}` followed by `/`.
pub(crate) fn placeholder_at(raw: &[u8], at: u64) -> Option<(FmtTok, u64)> {
let rest = &raw[at as usize..raw.len()];
if bytes_starts_with(rest, b"{//}") {
return Some((FmtTok::Parent, 4));
}
if bytes_starts_with(rest, b"{/.}") {
return Some((FmtTok::BaseStem, 4));
}
if bytes_starts_with(rest, b"{/}") {
return Some((FmtTok::Base, 3));
}
if bytes_starts_with(rest, b"{.}") {
return Some((FmtTok::Stem, 3));
}
if bytes_starts_with(rest, b"{}") {
return Some((FmtTok::Path, 2));
}
None
}

/// One parsed template or command word: all literal bytes, or bytes interleaved with placeholders.
#[derive(Clone, Debug)]
pub(crate) enum Word {
Plain(Bytes),
Tokens(Vec<FmtTok>),
}

/// Reads raw OS template bytes into literal byte runs and placeholders, collapsing `{{`/`}}` and
/// treating a placeholder whose closing brace is escaped (`{.}}`) as literal bytes, as `fd` does.
/// Works directly on bytes so multi-byte UTF-8 and raw non-UTF-8 OS bytes never trap or degrade to
/// U+FFFD. Shared by `--format` and `-x`/`-X`.
pub(crate) fn parse_word_bytes(raw: &[u8]) -> Word {
let n: u64 = raw.len() as u64;
let mut toks: Vec<FmtTok> = Vec::new();
let mut buf: Bytes = Bytes::with_capacity(n as usize);
let mut i: u64 = 0;
while i < n {
let c: u8 = raw[i as usize];
if c == b'{' {
if i + 1 < n && raw[(i + 1) as usize] == b'{' {
rt::push_byte(&mut buf, b'{');
i += 2;
continue;
}
match placeholder_at(raw, i) {
Some((tok, len)) => {
let end: u64 = i + len;
// A placeholder whose closing brace is escaped (`{.}}`) is literal text, as
// fd reads it.
if end < n && raw[end as usize] == b'}' {
rt::push_bytes(&mut buf, &raw[i as usize..end as usize]);
i = end + 1;
} else {
if !buf.is_empty() {
toks.push(FmtTok::Text(buf));
buf = Bytes::new();
}
toks.push(tok);
i = end;
}
},
None => {
rt::push_byte(&mut buf, b'{');
i += 1;
},
}
continue;
}
if c == b'}' && i + 1 < n && raw[(i + 1) as usize] == b'}' {
rt::push_byte(&mut buf, b'}');
i += 2;
continue;
}
rt::push_byte(&mut buf, c);
i += 1;
}
if toks.is_empty() {
return Word::Plain(buf);
}
if !buf.is_empty() {
toks.push(FmtTok::Text(buf));
}
Word::Tokens(toks)
}

impl FmtTemplate {
pub fn parse(text: &str) -> FmtTemplate {
match parse_word_bytes(text.as_bytes()) {
Word::Plain(b) => if !b.is_empty() {
FmtTemplate { toks: vec![FmtTok::Text(b)] }
} else {
FmtTemplate { toks: Vec::new() }
},
Word::Tokens(toks) => FmtTemplate { toks },
}
}
}

/// `p` with its trailing separators dropped, so `{/}` of a directory record answers the directory
/// itself rather than the empty leaf after its slash (fd asks `Path::file_name`).
pub(crate) fn fmt_trimmed(p: &[u8]) -> &[u8] {
let flavor: PathFlavor = rt::path::host_flavor();
let mut hi: u64 = p.len() as u64;
while hi > 0 && rt::path::is_sep_in(flavor, p[(hi - 1) as usize]) {
hi -= 1;
}
if hi == 0 && !p.is_empty() {
return &p[..1];
}
&p[..hi as usize]
}

/// Expands `tokens` for `path` into `out`. `trim_sep` strips trailing path separators before
/// extracting `{/}`, `{//}`, and `{/.}` (`--format` enables it; `-x`/`-X` leaves it off).
/// `sep_on` rewrites path separators inside expanded placeholders to `sep`.
pub(crate) fn expand_fmt_tokens(tokens: &[FmtTok], path: &[u8], trim_sep: bool, sep_on: bool, sep: &[u8], out: &mut Bytes) {
let trimmed = if trim_sep {
fmt_trimmed(path)
} else {
path
};
for i in 0..tokens.len() as u64 {
match &tokens[i as usize] {
FmtTok::Text(txt) => rt::push_bytes(out, txt),
FmtTok::Path => push_mapped(out, path, sep_on, sep),
FmtTok::Base => push_mapped(out, base_slice_bytes(trimmed), sep_on, sep),
FmtTok::Parent => push_mapped(out, dir_slice_bytes(trimmed), sep_on, sep),
FmtTok::Stem => push_no_ext_bytes(path, sep_on, sep, out),
FmtTok::BaseStem => push_no_ext_bytes(base_slice_bytes(trimmed), sep_on, sep, out),
}
}
}

impl FmtTemplate {
pub fn generate(&self, path: &[u8], sep_on: bool, sep: &[u8], out: &mut Bytes) {
expand_fmt_tokens(&self.toks, path, true, sep_on, sep, out);
}
}
