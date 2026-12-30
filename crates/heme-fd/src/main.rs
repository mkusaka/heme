//! `apps/bfd/main.blood`.
use crate::*;

/// The release triple on its own: `--version` prints `bfd ` before it. The version and usage
/// text derive from it, so the number is stated once.
pub(crate) const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub(crate) const VERSION: &str = concat!("hfd ", env!("CARGO_PKG_VERSION"));

pub(crate) const USAGE: &str = concat!("hfd ", env!("CARGO_PKG_VERSION"), " — a file finder in Rust\n\nusage: hfd [OPTIONS] [PATTERN] [PATH...]\n\n  -e, --extension EXT     only files with this extension (repeatable)\n  -t, --type TYPE         f|file, d|directory|dir, l|symlink, x|executable, e|empty,\n                          s|socket, p|pipe, b|block-device, c|char-device (repeatable)\n  -d, --max-depth N       do not descend deeper than N\n      --min-depth N       only entries at least N deep\n      --exact-depth N     only entries exactly N deep\n  -H, --hidden            include hidden entries (--no-hidden overrides it)\n  -I, --no-ignore         do not read .fdignore, .gitignore, .ignore or .git/info/exclude\n      --no-ignore-vcs     keep .ignore and .fdignore, skip .gitignore/.git/info/exclude\n      --ignore-vcs        undo --no-ignore-vcs\n      --no-ignore-parent  skip .gitignore/.ignore/.fdignore above each search root\n      --ignore-parent     undo --no-ignore-parent\n      --no-require-git    apply git ignore files outside a repository too\n      --require-git       undo --no-require-git (the default)\n      --ignore-file FILE  also read FILE as a .gitignore-format rule file (repeatable, lowest tier)\n      --ignore-contain NAME   skip a directory holding an entry named NAME (e.g. CACHEDIR.TAG)\n  -u, --unrestricted      -H -I\n  -L, --follow            follow symbolic links\n      --no-follow         do not follow symbolic links (default)\n  -E, --exclude GLOB      skip entries matching GLOB (repeatable; a malformed glob is refused)\n  -C, --base-directory DIR   run the search from DIR (records print relative to it)\n      --search-path DIR   an alternative root set to a positional PATH (repeatable)\n      --tracked           list Git's tracked files under each PATH (reads .git/index, no tree walk)\n      --and PATTERN       also require PATTERN (repeatable; a regex unless -g/-F/--exact)\n  -S, --size SPEC         only files of this size: [+|-]N[b|k|m|g|t|ki|mi|gi|ti] (repeatable)\n      --changed-within WHEN   only entries modified in the last WHEN (10min, 2h, 3d, 1w, 1mo, 1y, 2 hours) or after a date (2020-01-01, 2020-01-01T12:00:00Z)\n      --change-newer-than WHEN, --newer WHEN, --changed-after WHEN   aliases of --changed-within\n      --changed-before WHEN   only entries modified before that same kind of WHEN\n      --change-older-than WHEN, --older WHEN   aliases of --changed-before\n  -o, --owner USER:GROUP  only entries owned by USER and/or GROUP (a numeric id, a name from\n                          /etc/passwd or /etc/group, or on macOS a Directory Services account;\n                          a leading ! excludes; POSIX only, refused on Windows)\n  -x, --exec CMD...       run CMD once per result instead of printing it\n  -X, --exec-batch CMD... run CMD once with every result (placeholders: {}, {/}, {//}, {.}, {/.})\n      --batch-size N      the most results one -X child takes (0 = hfd's own cap)\n  -j, --threads N         worker threads for parallel search (0 = auto: up to 32, or 8 on\n                          macOS; 1 = serial)\n  -1                      stop after the first result\n  -l, --list-details      list results like 'ls -l -h' (one row per entry, as fd's batch ls)\n      --max-results N     stop after N results\n      --prune             do not descend into directories that match\n      --one-file-system   do not cross filesystem boundaries\n  -F, --fixed-strings     PATTERN is a plain substring (alias: --literal)\n  -g, --glob              PATTERN is a shell glob\n      --exact             PATTERN must equal the whole name (or path with -p), literally\n      --regex             PATTERN is a regular expression (the default; undoes -g)\n  -p, --full-path         match the full absolute path, as fd does\n  -i, --ignore-case       fold ASCII case (default: smart case)\n  -s, --case-sensitive    never fold case\n  -0, --print0            end each path with NUL\n  -a, --absolute-path     print absolute paths (--relative-path overrides it)\n      --relative-path     undo -a/--absolute-path\n      --path-separator SEP    print SEP between path components instead of the native separator\n      --format TEMPLATE   print TEMPLATE per result: {}, {/}, {//}, {.}, {/.}; {{ and }} are literal\n      --strip-cwd-prefix[=auto|always|never]  drop a leading ./ (default: auto; keeps ./ for -0, -x/-X, or explicit PATH)\n  -c, --color WHEN        never, always or auto\n      --hyperlink[=auto|always|never]  wrap each path in an OSC 8 file:// link (bare = auto)\n  -q, --quiet             no output; stop at the first match\n      --has-results       alias for --quiet: exit 1 when nothing matched\n      --show-errors       report entries the walk could not read (fd is quiet by default)\n  -h, --help              this text\n  -V, --version           the version\n\n.fdignore rules outrank .ignore, .gitignore and the global gitignore, as in fd.\n--tracked reads the file set from Git's index: exactly the paths 'git ls-files' names under each\nPATH, so untracked and ignored files never appear and a deleted path still does. It reads\n<git_dir>/index and lists nothing else, stat'ing a worktree file only for -t e, -t x, -S and\n--changed-*. Dot-entries stay hidden unless -H is passed, -t d matches only submodule entries, and -I/-u/-L/\n--prune/--one-file-system have nothing to act on. Outside a repository it exits 1.\nExits 0 after a search that ran (1 only for -q/--has-results with no match, when no\nroot could be searched, or when --tracked found no repository), 2 on a bad command line.\n");

#[derive(Debug)]
pub(crate) enum Fault {
Usage,
Help,
Version,
/// A leaf-only pattern holds `/`, so it can never match; `fd` refuses it too.
NeedsFullPath,
/// A refusal already worded for the reader: the flag and the value it refused, never a bare
/// "bad command line".
Message(Str),
}

/// Whether a relative result keeps the `./` `fd` prints (see `keeps_cwd_prefix`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum StripCwd {
Auto,
Always,
Never,
}

/// How a pattern is compared.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
Literal,
/// `--exact`: a literal pattern that must match the whole name or path, not a substring.
Exact,
Glob,
Regex,
}

/// `--hyperlink[=auto|always|never]`: when a printed record is wrapped in an OSC 8 `file://`
/// link. `auto` (the bare flag) follows the resolved colour decision, as fd's does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HyperlinkWhen {
Auto,
Always,
Never,
}
rt::shown_piece!(HyperlinkWhen);
impl std::fmt::Display for HyperlinkWhen {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
HyperlinkWhen::Auto => f.write_str("HyperlinkWhen.Auto"),
HyperlinkWhen::Always => f.write_str("HyperlinkWhen.Always"),
HyperlinkWhen::Never => f.write_str("HyperlinkWhen.Never"),
}
}
}

/// What `-t` asks a result to be, in `fd`'s own vocabulary: a file, a directory, a symlink, an
/// executable file, an empty entry, or one of the special files only `st_mode` names.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Want {
File,
Dir,
Link,
Exec,
Empty,
Socket,
Pipe,
Block,
Char,
}

/// Whether a pattern folds ASCII case (smart case, `-i`) or keeps it exact (`-s`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Case {
Exact,
Folded,
}

/// What a pattern is compared against: the leaf name, or the whole relative path (`-p`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reach {
Leaf,
Path,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExpectVal {
None,
Ext,
Exclude,
/// `-S`/`--size`'s value, which may begin with `+` or `-` (`-S -1k`): the scanner reads it
/// itself so the sign never reads as another flag.
Size,
/// `--format`'s template, which fd also accepts with a leading `-` (`--format -{/}`).
Format,
Other,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
pub pattern: Str,
pub raw_pattern: Option<Bytes>,
pub kind: Kind,
pub case: Case,
pub reach: Reach,
pub roots: Vec<Str>,
pub raw_roots: Vec<Bytes>,
pub exts: Vec<Str>,
pub raw_exts: Vec<Bytes>,
pub wants: Vec<Want>,
pub excludes: Vec<heme_walk::Glob>,
pub hidden: bool,
pub no_ignore: bool,
pub follow: bool,
pub threads: u64,
pub max_depth: Option<u64>,
pub min_depth: u64,
pub min_depth_explicit: bool,
pub max_results: u64,
pub print0: bool,
pub absolute: bool,
pub strip: StripCwd,
/// Whether a PATH was written on the command line (the root then implicit `.`).
pub roots_given: bool,
pub quiet: bool,
pub color: ColorMode,
/// `--tracked`: the file set is Git's index under each root, not a walk of it.
pub tracked: bool,
/// `--prune`: never descend into a directory the pattern and filters accepted.
pub prune: bool,
/// `--one-file-system`: never descend across a mount boundary (`st_dev` differs).
pub one_file_system: bool,
/// Windows `PATHEXT`, read once for `-t x` (empty means the default table).
pub pathext: Str,
/// `-S` constraints; a file must satisfy every one of them, as `fd` ANDs repeated `-S`.
pub sizes: Vec<SizeRange>,
/// `--changed-*` cutoffs in nanoseconds since the epoch, resolved against the clock before the
/// walk (a spec `fd` would refuse is refused then, with exit `1` as `fd` does it).
pub changed_within: Option<i64>,
pub changed_before: Option<i64>,
pub changed_within_spec: Option<Str>,
pub changed_before_spec: Option<Str>,
/// `-x`/`-X`: run these commands over the results instead of printing them. `fd` keeps
/// every run, so a repeated flag stacks another command instead of replacing the first.
pub exec: Vec<Exec>,
/// `--and`: every pattern here must match too, with `and_kind` deciding how each is read
/// (a regex unless `-g`/`-F` said otherwise, as `fd` reads them).
pub ands: Vec<Str>,
pub and_kind: Kind,
/// `-C`/`--base-directory` as the command line wrote it, and `base` once it is resolved to
/// the absolute directory every root is joined under and every record prints relative to.
pub base_dir: Option<Str>,
pub base: Option<Str>,
/// Whether `.gitignore`, `.git/info/exclude` and the global git ignore apply
/// (`--no-ignore-vcs` turns them off while `.ignore` and `.fdignore` keep working).
pub ignore_vcs: bool,
/// `--show-errors`: report an entry the walk could not read. `fd` is quiet about those by
/// default, so bfd is too, and a failed root is always reported because no search ran.
pub show_errors: bool,
/// `-l`/`--list-details`: `fd`'s alias for a batch `ls -l -h`, resolved in [[assemble]] so a
/// command written beside it is refused instead of silently replacing it.
pub list_details: bool,
/// `--path-separator`: rewrite every printed path separator, while matching still reads the
/// native one. Empty means the native separator.
pub path_separator: Option<Str>,
/// `--format`: the printed record is this template, expanded per result (see `format.blood`).
pub format: Option<Str>,
/// `--search-path`: the alternative root set, applied once the positional PATH list is known.
pub search_paths: Vec<Str>,
/// `--ignore-file`: extra `.gitignore`-format files, read once before the walk and applied at
/// the root's lowest precedence tier.
pub ignore_files: Vec<Str>,
pub custom_ignores: Vec<Bytes>,
/// `--ignore-contain`: a directory holding any entry with one of these names is skipped
/// entirely (neither printed nor entered), `CACHEDIR.TAG` being the motivating case.
pub ignore_contain: Vec<Str>,
/// Whether ignore files in a directory *above* the search root apply (`--no-ignore-parent`
/// turns them off while repository detection still runs).
pub ignore_parent: bool,
/// Whether VCS ignore files only apply inside a Git repository (`--no-require-git` relaxes it).
pub require_git: bool,
/// Resolved hyperlink mode (`auto` follows colour) and the directory a printed relative path
/// is made absolute against when the OSC 8 link is built.
pub hyperlink_when: HyperlinkWhen,
pub hyperlink: bool,
pub link_base: Str,
/// `--batch-size`: the most results one `-X` child takes (0 keeps bfd's own cap).
pub batch_size: u64,
/// Whether `--batch-size` was written at all, so one without `-X` is refused like fd's.
pub batch_size_given: bool,
/// `-o`/`--owner` as written, and the parsed filter once names are resolved.
pub owner_spec: Option<Str>,
pub owner: Option<OwnerFilter>,
}

/// Resolves `std.sys.ColorMode.Auto` to `Always` or `Never` for stdout (`fd = 1`).
pub(crate) fn resolve_color_mode(c: ColorMode) -> ColorMode {
if c.is_enabled(1) {
ColorMode::Always
} else {
ColorMode::Never
}
}

#[derive(Debug)]
pub(crate) struct Cli {
pub extension: Vec<Str>,
pub want_type: Vec<Str>,
pub max_depth: Option<u64>,
pub min_depth: u64,
pub hidden: heme_cli::Toggle,
pub no_ignore: heme_cli::Toggle,
pub unrestricted: heme_cli::Toggle,
pub follow: heme_cli::Toggle,
pub no_follow: heme_cli::Toggle,
pub exclude: Vec<Str>,
pub tracked: heme_cli::Toggle,
pub threads: u64,
pub one_result: heme_cli::Toggle,
pub max_results: u64,
pub exact_depth: Option<u64>,
pub prune: heme_cli::Toggle,
pub one_file_system: heme_cli::Toggle,
pub changed_within: Option<Str>,
pub changed_before: Option<Str>,
pub fixed_strings: heme_cli::Toggle,
pub glob: heme_cli::Toggle,
pub exact: heme_cli::Toggle,
pub regex: heme_cli::Toggle,
pub full_path: heme_cli::Toggle,
pub ignore_case: heme_cli::Toggle,
pub case_sensitive: heme_cli::Toggle,
pub print0: heme_cli::Toggle,
pub absolute_path: heme_cli::Toggle,
pub color: ColorMode,
pub quiet: heme_cli::Toggle,
pub has_results: heme_cli::Toggle,
pub base_directory: Option<Str>,
pub and: Vec<Str>,
pub no_ignore_vcs: heme_cli::Toggle,
pub ignore_vcs: heme_cli::Toggle,
pub no_ignore_parent: heme_cli::Toggle,
pub ignore_parent: heme_cli::Toggle,
pub no_require_git: heme_cli::Toggle,
pub require_git: heme_cli::Toggle,
pub no_hidden: heme_cli::Toggle,
pub relative_path: heme_cli::Toggle,
pub show_errors: heme_cli::Toggle,
pub list_details: heme_cli::Toggle,
pub search_path: Vec<Str>,
pub path_separator: Option<Str>,
pub format: Option<Str>,
pub ignore_file: Vec<Str>,
pub ignore_contain: Vec<Str>,
pub batch_size: Option<u64>,
pub hyperlink: HyperlinkWhen,
pub owner: Option<Str>,
pub pattern: Option<Str>,
pub roots: Vec<Str>,
}

/// `-e`'s value without leading dots, matching `fd` (`-e .rs`, `-e ..rs` and `-e rs` all mean `rs`).
pub(crate) fn ext_of(text: &str) -> Str {
let mut i: u64 = 0;
while i < text.len() as u64 && text.as_bytes()[i as usize] == b'.' {
i += 1;
}
Str::from(&text[i as usize..text.len()])
}

pub(crate) fn ext_of_bytes(raw: &[u8]) -> Bytes {
let mut i: u64 = 0;
while i < raw.len() as u64 && raw[i as usize] == b'.' {
i += 1;
}
bytes_from_slice(&raw[i as usize..raw.len()])
}

/// `-t`'s value as the type it names, accepting every spelling `fd 10.5.2` accepts: the one-letter
/// form and the full name. Anything else is a bad command line.
pub(crate) fn want_of(text: &str) -> Result<Want, Fault> {
if text == "f" || text == "file" {
Ok(Want::File)
} else if text == "d" || text == "directory" || text == "dir" {
Ok(Want::Dir)
} else if text == "l" || text == "symlink" {
Ok(Want::Link)
} else if text == "x" || text == "executable" {
Ok(Want::Exec)
} else if text == "e" || text == "empty" {
Ok(Want::Empty)
} else if text == "s" || text == "socket" {
Ok(Want::Socket)
} else if text == "p" || text == "pipe" {
Ok(Want::Pipe)
} else if text == "b" || text == "block-device" {
Ok(Want::Block)
} else if text == "c" || text == "char-device" {
Ok(Want::Char)
} else {
Err(Fault::Message(rt::text(&[&"invalid value '", &text, &"' for '--type'"])))
}
}

pub(crate) fn try_decode_utf8(v: &[u8]) -> Option<Str> {
bytes_to_str(v).ok()
}

pub(crate) fn bytes_starts_with(b: &[u8], pfx: &[u8]) -> bool {
b.len() >= pfx.len() && rt::bytes::eq(&b[..pfx.len()], pfx)
}

/// Builds `Cli`'s specification once so the raw-argv scanner and the matcher share one truth.
pub(crate) fn cli_spec() -> heme_cli::Spec {
heme_cli::with_version(heme_cli::describe::<Cli>("hfd"), VERSION)
}

/// Whether the ASCII short option `-ch` in `spec` consumes a value.
pub(crate) fn short_takes_value(spec: &heme_cli::Spec, ch: u8) -> bool {
let tok: [u8; 2] = [b'-', ch];
heme_cli::next_value_words_bytes(spec, &tok) > 0
}

/// Classifies the short option bundle `v` (`-x...`): returns `ExpectVal` if it expects the next
/// argv word as a value, or `ext_slice_start > 0` when `-e<raw>` carries an inline extension.
pub(crate) fn short_bundle_expect(spec: &heme_cli::Spec, v: &[u8]) -> (ExpectVal, u64) {
let mut j: u64 = 1;
while j < v.len() as u64 {
let ch: u8 = v[j as usize];
if ch == b'e' {
return if j + 1 == v.len() as u64 {
(ExpectVal::Ext, 0)
} else {
(ExpectVal::None, j + 1)
};
}
if ch == b'E' {
return if j + 1 == v.len() as u64 {
(ExpectVal::Exclude, 0)
} else {
(ExpectVal::None, 0)
};
}
if ch >= 128 {
return (ExpectVal::None, 0);
}
if short_takes_value(spec, ch) {
return if j + 1 == v.len() as u64 {
(ExpectVal::Other, 0)
} else {
(ExpectVal::None, 0)
};
}
j += 1;
}
(ExpectVal::None, 0)
}

/// What a pattern looks like to the flag parser: its text (empty when the pattern holds bytes
/// UTF-8 cannot carry), the raw bytes themselves, and the case and engine facts read off them.
#[derive(Debug)]
pub(crate) struct SearchPat {
pub text: Str,
pub raw: Option<Bytes>,
pub upper: bool,
pub engine: bool,
}

/// How raw argv disappointed the line scan: a command line `fd` refuses (`Usage`), or a value `fd`
/// needs as text (an exclude, a `-t`/`-d` value) whose bytes are not UTF-8 (`Malformed`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum LineFault {
None,
Usage,
Malformed,
}

/// One command line split by [[scan_argv]]: the words the generic flag parser reads, and the
/// pattern and roots kept as both text and raw OS bytes.
#[derive(Debug)]
pub(crate) struct RawLine {
pub flags: Vec<Str>,
pub pat: SearchPat,
pub raw_exts: Vec<Bytes>,
pub sizes: Vec<SizeRange>,
pub exec: Vec<Exec>,
pub roots: Vec<Str>,
pub raw_roots: Vec<Bytes>,
pub roots_given: bool,
/// `--strip-cwd-prefix[=<when>]`: present means the flag was written, whatever it said, so
/// `=auto` beside an explicit PATH is refused exactly like the bare form.
pub strip: Option<StripCwd>,
pub fault: LineFault,
}

/// Whether the long option `v` (`--name`, no `=value`) takes the next argv word as its value.
pub(crate) fn long_takes_value(spec: &heme_cli::Spec, v: &[u8]) -> bool {
heme_cli::next_value_words_bytes(spec, v) > 0
}

/// Whether `expect` is waiting for a value that must be a plain word: a size value may begin
/// with `+` or `-`, so `-S` reads its own and never mistakes one for a flag.
pub(crate) fn needs_value(expect: ExpectVal) -> bool {
match expect {
ExpectVal::None => false,
ExpectVal::Size => false,
ExpectVal::Format => false,
_ => true,
}
}

/// Whether `v` is a flag word rather than a value: a lone `-` is a value, `--` and `-x` are not.
pub(crate) fn looks_like_flag(v: &[u8]) -> bool {
v.len() > 1 && v[0] == b'-'
}

/// The line `fd` prints for a value that never arrived, naming the flag that wanted it.
pub(crate) fn missing_value_text(expect: ExpectVal, flags: &[Str]) -> Str {
match expect {
ExpectVal::Ext => Str::lit("a value is required for '--extension <ext>' but none was supplied"),
ExpectVal::Exclude => Str::lit("a value is required for '--exclude <glob>' but none was supplied"),
ExpectVal::Size => Str::lit("a value is required for '--size <size>' but none was supplied"),
ExpectVal::Format => Str::lit("a value is required for '--format <fmt>' but none was supplied"),
ExpectVal::None => Str::lit("a value is required but none was supplied"),
ExpectVal::Other => {
if !flags.is_empty() {
let last = &flags[flags.len() - 1];
if last.len() > 1 && last.as_bytes()[0] == b'-' {
return rt::text(&[&"a value is required for '", &last, &"' but none was supplied"]);
}
}
Str::lit("a value is required but none was supplied")
},
}
}

/// The `WHEN` `--strip-cwd-prefix=<when>` names, or `None` when the bytes are not one of
/// `auto`, `always` and `never` (`fd` refuses every other spelling, including `true`/`false`).
pub(crate) fn strip_when(v: &[u8]) -> Option<StripCwd> {
if rt::bytes::eq(v, b"auto") {
Some(StripCwd::Auto)
} else if rt::bytes::eq(v, b"always") {
Some(StripCwd::Always)
} else if rt::bytes::eq(v, b"never") {
Some(StripCwd::Never)
} else {
None
}
}

/// Reads the flag words into `Options`, with `pat` deciding the pattern itself and the smart-case
/// and engine defaults its bytes imply.
pub(crate) fn parse_flags(spec: heme_cli::Spec, words: &Vec<Str>, pat: SearchPat) -> Result<Options, Fault> {
let pat_text = &pat.text;
let pat_raw = &pat.raw;
let pat_upper: bool = pat.upper;
let pat_engine: bool = pat.engine;
// `fd` spells its stop-after-one switch `-1` and nothing else, but a derived field always
// answers to a kebab-case `--long`, so bfd refuses the long spelling `fd` never had.
for k in 0..words.len() as u64 {
let w = &words[k as usize];
if w == "--one-result" || w.starts_with("--one-result=") {
return Err(Fault::Usage);
}
}
let m: heme_cli::Matches = match heme_cli::matches(spec, words) { Ok(v) => v, // The parser already words what it refused (`invalid value '10x' for '--size <size>'`,
// `unrecognized flag '--bogus'`), so bfd carries that line instead of a bare "bad command
// line" that names nothing.
Err(heme_cli::Usage { kind, message, .. }) => return Err(match kind {
heme_cli::UsageKind::Version => Fault::Version,
heme_cli::UsageKind::Help(_) => Fault::Help,
heme_cli::UsageKind::Completion(_) => Fault::Help,
heme_cli::UsageKind::Error(_) => Fault::Message(message.clone()),
}), };
// Decoding refuses a value a field cannot hold (`-d abc`), and its line names the field, so it
// travels like the parser's own refusal instead of collapsing to a bare "bad command line".
let c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) { Ok(v) => v, Err(heme_cli::Usage { kind, message, .. }) => return Err(match kind {
heme_cli::UsageKind::Version => Fault::Version,
heme_cli::UsageKind::Help(_) => Fault::Help,
heme_cli::UsageKind::Completion(_) => Fault::Help,
heme_cli::UsageKind::Error(_) => Fault::Message(message),
}), };
// Facts about mutually exclusive spellings, read before the destructure moves the values out.
let exact_given: bool = c.exact.on;
let glob_given: bool = c.glob.on;
let fixed_given: bool = c.fixed_strings.on;
let format_given: bool = matches!(c.format, Some(_));
let mut o: Options = Options { pattern: Str::new(), raw_pattern: None, kind: Kind::Literal, case: Case::Exact, reach: Reach::Leaf, roots: Vec::new(), raw_roots: Vec::new(), exts: Vec::new(), raw_exts: Vec::new(), wants: Vec::new(), excludes: Vec::new(), hidden: false, no_ignore: false, follow: false, threads: 0, max_depth: None, min_depth: 1, min_depth_explicit: false, max_results: 0, print0: false, absolute: false, strip: StripCwd::Auto, roots_given: false, quiet: false, color: ColorMode::Auto, tracked: false, prune: false, one_file_system: false, pathext: Str::new(), sizes: Vec::new(), changed_within: None, changed_before: None, changed_within_spec: None, changed_before_spec: None, exec: Vec::new(), ands: Vec::new(), and_kind: Kind::Regex, base_dir: None, base: None, ignore_vcs: true, show_errors: false, list_details: false, path_separator: None, format: None, search_paths: Vec::new(), ignore_files: Vec::new(), custom_ignores: Vec::new(), ignore_contain: Vec::new(), ignore_parent: true, require_git: true, hyperlink_when: HyperlinkWhen::Never, hyperlink: false, link_base: Str::new(), batch_size: 0, batch_size_given: false, owner_spec: None, owner: None };
let mut kind_last: Option<Kind> = None;
let mut case_last: Option<Case> = None;
let mut want_results: bool = false;
let mut depth_given: bool = false;
// Which spelling set the result cap last: `0` none, `1` `--max-results`, `2` `-1`.
let mut cap_last: u8 = 0;
for h in m.hits.iter() {
let f = m.spec.field(h.arg);
let on: bool = match &h.text {
Some(value) => value != "false",
None => true,
};
if f == "hidden" {
o.hidden = on;
} else if f == "no_hidden" {
if on {
o.hidden = false;
}
} else if f == "absolute_path" {
o.absolute = on;
} else if f == "relative_path" {
if on {
o.absolute = false;
}
} else if f == "no_ignore" {
o.no_ignore = on;
} else if f == "unrestricted" {
o.hidden = on;
o.no_ignore = on;
} else if f == "no_ignore_vcs" {
o.ignore_vcs = !on;
} else if f == "ignore_vcs" {
o.ignore_vcs = on;
} else if f == "no_ignore_parent" {
o.ignore_parent = !on;
} else if f == "ignore_parent" {
o.ignore_parent = on;
} else if f == "no_require_git" {
o.require_git = !on;
} else if f == "require_git" {
o.require_git = on;
} else if f == "follow" {
o.follow = on;
} else if f == "no_follow" {
o.follow = !on;
} else if f == "min_depth" {
o.min_depth_explicit = true;
depth_given = true;
} else if f == "max_depth" {
depth_given = true;
} else if f == "fixed_strings" {
if on {
kind_last = Some(Kind::Literal);
} else if matches!(kind_last, Some(Kind::Literal)) {
kind_last = None;
}
} else if f == "glob" {
if on {
kind_last = Some(Kind::Glob);
} else if matches!(kind_last, Some(Kind::Glob)) {
kind_last = None;
}
} else if f == "exact" {
if on {
kind_last = Some(Kind::Exact);
} else if matches!(kind_last, Some(Kind::Exact)) {
kind_last = None;
}
} else if f == "regex" {
if on {
kind_last = Some(Kind::Regex);
} else if matches!(kind_last, Some(Kind::Regex)) {
kind_last = None;
}
} else if f == "ignore_case" {
if on {
case_last = Some(Case::Folded);
} else if matches!(case_last, Some(Case::Folded)) {
case_last = None;
}
} else if f == "case_sensitive" {
if on {
case_last = Some(Case::Exact);
} else if matches!(case_last, Some(Case::Exact)) {
case_last = None;
}
} else if f == "has_results" {
want_results = on;
} else if f == "max_results" {
cap_last = 1;
} else if f == "one_result" {
if on {
cap_last = 2;
}
}
}
let Cli { extension, want_type, max_depth, min_depth, exact_depth, exclude, tracked, threads, max_results, prune, one_file_system, changed_within, changed_before, full_path, print0, color, quiet, fixed_strings, glob, ignore_case, case_sensitive, base_directory, and, show_errors, list_details, search_path, path_separator, format, ignore_file, ignore_contain, batch_size, hyperlink, owner, .. } = c;
for e in extension.iter() {
o.exts.push(ext_of(e));
}
for t in want_type.iter() {
o.wants.push(want_of(t)?);
}
for g in exclude.iter() {
// `fd` refuses a malformed exclude glob (`-E '['`) instead of reading it as a literal,
// which would silently ignore nothing.
match glob_syntax_error(&rt::owned(&g)) {
Some(why) => return Err(Fault::Message(rt::text(&[&"error parsing glob '", &g, &"': ", &why]))),
None => o.excludes.push(heme_walk::Glob::parse(g)),
}
}
o.threads = threads;
o.max_depth = max_depth;
o.min_depth = min_depth;
// `-1` is `--max-results 1`, and the two are read in argv order so the later spelling wins
// exactly as it does in `fd` (`-1 --max-results 5` keeps 5; `--max-results 5 -1` keeps 1).
o.max_results = if cap_last == 2 {
1
} else {
max_results
};
o.tracked = tracked.on;
o.prune = prune.on;
o.one_file_system = one_file_system.on;
// The specs stay text here: resolving a duration or a date needs the clock and the local
// zone, which only the walk's own cap set has (and tests pin the parsers directly).
o.changed_within_spec = changed_within;
o.changed_before_spec = changed_before;
// `--exact-depth` sets both bounds at once, so either bound written beside it is ambiguous
// rather than a silent override (`fd` refuses the combination too). `fd` also refuses
// `--prune` beside `--exact-depth` (while permitting independent `--min-depth`/`--max-depth`
// bounds, even when equal).
match exact_depth {
Some(n) => {
if o.prune {
return Err(Fault::Message(Str::lit("the argument '--prune' cannot be used with '--exact-depth'")));
}
if depth_given {
return Err(Fault::Usage);
}
o.min_depth = n;
o.max_depth = Some(n);
o.min_depth_explicit = true;
},
None => {},
}
o.reach = if full_path.on {
Reach::Path
} else {
Reach::Leaf
};
o.base_dir = base_directory;
o.show_errors = show_errors.on;
o.list_details = list_details.on;
o.ands = and;
// fd refuses `--exact` beside a glob or a fixed-string pattern: one says "the whole name",
// the others say "a substring", so no reading of both is honest.
if exact_given && (glob_given || fixed_given) {
return Err(Fault::Message(Str::lit("the argument '--exact' cannot be used with '--glob' or '--fixed-strings'")));
}
if format_given && o.list_details {
return Err(Fault::Message(Str::lit("the argument '--format' cannot be used with '--list-details'")));
}
o.path_separator = path_separator;
match &o.path_separator {
Some(sep) => {},
None => {},
}
o.format = format;
o.ignore_files = ignore_file;
o.ignore_contain = ignore_contain;
o.batch_size = match batch_size {
Some(n) => n,
None => 0,
};
o.batch_size_given = matches!(batch_size, Some(_));
o.hyperlink_when = hyperlink;
o.owner_spec = owner;
o.search_paths = search_path;
// fd reads each `--and` pattern as a regex unless `--glob` or `--fixed-strings` was asked for,
// whatever the first pattern's own auto-detection decided.
o.and_kind = match kind_last {
Some(Kind::Glob) => Kind::Glob,
Some(Kind::Regex) => Kind::Regex,
Some(Kind::Exact) => Kind::Exact,
Some(Kind::Literal) => Kind::Literal,
_ => if glob.on {
Kind::Glob
} else if fixed_strings.on {
Kind::Literal
} else {
Kind::Regex
},
};
o.print0 = print0.on;
o.quiet = quiet.on || want_results;
// `fd` refuses `--quiet`/`--has-results` beside `--max-results`, while preserving `-q -1`
// (including when a later `-1` overrides an earlier `--max-results`).
if o.quiet && cap_last == 1 {
return Err(Fault::Message(Str::lit("the argument '--quiet' cannot be used with '--max-results'")));
}
o.color = color;
o.pattern = rt::owned(&pat_text);
o.raw_pattern = pat_raw.clone();
o.kind = match kind_last {
Some(k) => k,
None => if glob.on {
Kind::Glob
} else if fixed_strings.on {
Kind::Literal
} else if pat_engine {
Kind::Regex
} else {
Kind::Literal
},
};
o.case = match case_last {
Some(cs) => cs,
None => if case_sensitive.on {
Case::Exact
} else if ignore_case.on {
Case::Folded
} else if !pat_upper {
Case::Folded
} else {
Case::Exact
},
};
Ok(o)
}

/// Reads UTF-8 text argv (a test's `Vec<str>`): every word is already lossless, so it takes the
/// same raw scan and the same options, with a scan fault read as a usage error.
pub(crate) fn parse(words: &Vec<Str>) -> Result<Options, Fault> {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
raw.push(bytes_from_slice(w.as_bytes()));
}
let spec: heme_cli::Spec = cli_spec();
let line: RawLine = scan_argv(&spec, &raw)?;
match line.fault {
LineFault::Usage => Err(Fault::Usage),
LineFault::Malformed => Err(Fault::Usage),
LineFault::None => assemble(spec, line),
}
}

/// Parses raw OS `argv` bytes without lossy `U+FFFD` replacement so non-UTF-8 root paths, literal
/// patterns and `-e` extensions never alias distinct `U+FFFD` paths on disk.
pub(crate) fn parse_raw(raw_words: &Vec<Bytes>) -> Result<Options, rt::OneOf2<Fault, Malformed>> {
let spec: heme_cli::Spec = cli_spec();
let line: RawLine = scan_argv(&spec, raw_words).map_err(rt::OneOf2::A)?;
match line.fault {
LineFault::Usage => Err(rt::OneOf2::A(Fault::Usage)),
LineFault::Malformed => Err(rt::OneOf2::B(Malformed { at: 0 })),
LineFault::None => {
let raw_pattern: bool = matches!(line.pat.raw, Some(_));
let o: Options = assemble(spec, line).map_err(rt::OneOf2::A)?;
// A pattern made of raw bytes is only searchable literally; a regex- or glob-shaped
// pattern would need a text decode bfd never performs.
if raw_pattern && !matches!(o.kind, Kind::Literal) && !matches!(o.kind, Kind::Exact) {
return Err(rt::OneOf2::B(Malformed { at: 0 }));
}
Ok(o)
},
}
}

/// Finishes a scanned line into `Options`, defaulting the root to `.` and refusing
/// `--strip-cwd-prefix` beside an explicit path, whose own prefix is what would have to go.
pub(crate) fn assemble(spec: heme_cli::Spec, line: RawLine) -> Result<Options, Fault> {
let RawLine { flags, pat, raw_exts, sizes, exec, roots, raw_roots, roots_given, strip, fault: _ } = line;
let mut o: Options = parse_flags(spec, &flags, pat)?;
o.raw_exts = raw_exts;
o.sizes = sizes;
// `fd` refuses `--prune` beside `--size`/`-S`.
if o.prune && !o.sizes.is_empty() {
return Err(Fault::Message(Str::lit("the argument '--prune' cannot be used with '--size'")));
}
o.exec = exec;
// `fd`'s `-l` is the batch `ls -l -h -d`: the listing format it documents, spelled as the one
// command it is. `-d` is the difference between a listing and an expansion: without it `ls`
// opens every matched directory, so the directory's own row disappears, each child prints
// twice, `total N` headers leak, and one unreadable directory fails the whole run.
// A command written beside it is refused, as `fd` refuses `--list-details` with `--exec`,
// instead of one silently replacing the other.
if o.list_details {
if !o.exec.is_empty() {
return Err(Fault::Message(Str::lit("the argument '--list-details' cannot be used with '--exec'")));
}
match Exec::parse(&vec![Str::lit("ls"), Str::lit("-l"), Str::lit("-h"), Str::lit("-d")], true) {
Some(ls_spec) => { o.exec = vec![ls_spec]; },
None => return Err(Fault::Usage),
}
}
// `fd` refuses a result cap or quiet mode beside a command: neither has anything to print, and
// a capped search would run only some of the matches.
if !o.exec.is_empty() && (o.quiet || o.max_results > 0) {
return Err(Fault::Message(Str::lit("the argument '--exec' cannot be used with '--quiet' or '--max-results'")));
}
// `--batch-size` only names how `-X` splits its children, so fd refuses it without one.
if o.batch_size_given {
let mut has_batch: bool = false;
for i in 0..o.exec.len() as u64 {
if o.exec[i as usize].batch {
has_batch = true;
}
}
if !has_batch {
return Err(Fault::Message(Str::lit("the argument '--batch-size' requires '--exec-batch'")));
}
}
// One truth: when a PATH does not decode, its own bytes are the root set and the text list
// stays empty ([[Options.roots]] is the all-text form), so no root is ever held twice.
o.roots_given = roots_given;
if !raw_roots.is_empty() {
o.raw_roots = raw_roots;
} else {
o.roots = roots;
}
match strip {
Some(s) => { o.strip = s; },
None => {},
}
let search_paths_given: bool = !o.search_paths.is_empty();
// fd's `--search-path` is the alternative to a positional PATH, never a companion of one.
if search_paths_given && roots_given {
return Err(Fault::Message(Str::lit("the argument '--search-path' cannot be used with '[PATH]...'")));
}
if search_paths_given {
// A `--search-path` root is as explicit as a PATH word, so `--search-path .` keeps the
// './' an implicit root would drop.
o.roots_given = true;
o.roots = o.search_paths;
o.search_paths = Vec::new();
}
if o.roots.is_empty() && o.raw_roots.is_empty() {
o.roots.push(Str::lit("."));
}
// The prefix in question is the current directory's own, so `fd` refuses every form of the
// flag beside a PATH (or `--search-path`) whose prefix would be the one to drop.
if o.roots_given && matches!(strip, Some(_)) {
return Err(Fault::Message(Str::lit("the argument '--strip-cwd-prefix' cannot be used with explicit paths")));
}
Ok(o)
}

/// One finished `-x`/`-X` run: the words after the flag, up to its `;` or the end of argv.
/// `.None` is a run with no word at all, which `fd` refuses with exit 2.
pub(crate) fn finish_exec(words: &Vec<Bytes>, kind: u8) -> Option<Exec> {
Exec::parse_raw(words, kind == 2)
}

/// Splits raw OS argv into flags and operands without decoding a byte it must keep: a token is a
/// flag because its bytes say so, a non-UTF-8 pattern or root stays raw, and `-e`'s value is an
/// extension whatever its bytes. No placeholder ever stands in for a real byte.
pub(crate) fn scan_argv(spec: &heme_cli::Spec, raw_words: &Vec<Bytes>) -> Result<RawLine, Fault> {
let mut flags: Vec<Str> = Vec::with_capacity(raw_words.len());
let mut raw_exts: Vec<Bytes> = Vec::new();
let mut pat_text: Str = Str::new();
let mut raw_pat: Option<Bytes> = None;
let mut roots: Vec<Str> = Vec::new();
let mut all_roots_raw: Vec<Bytes> = Vec::new();
let mut any_raw_root: bool = false;
let mut roots_given: bool = false;
let mut strip: Option<StripCwd> = None;
let mut sizes: Vec<SizeRange> = Vec::new();
let mut exec_words: Vec<Bytes> = Vec::new();
let mut execs: Vec<Exec> = Vec::new();
// Which exec spelling was read: `0` none, `1` `-x`, `2` `-X`. `fd` refuses both at once.
let mut exec_kind: u8 = 0;
let mut exec_mode: bool = false;
let mut after_dd: bool = false;
let mut expect: ExpectVal = ExpectVal::None;
let mut pos_count: u64 = 0;
let mut fault: LineFault = LineFault::None;
for rw in raw_words.iter() {
if !matches!(fault, LineFault::None) {
break;
}
let v = rw;
// A flag word where a value belongs is a missing value, not the value: `fd` refuses
// `-e -x` and `--type --size`, and so does bfd. `-S` reads its own value (a size may
// begin with `+` or `-`), and `-x`/`-X` own every word until their `;`.
if needs_value(expect) && looks_like_flag(v) {
return Err(Fault::Message(missing_value_text(expect, &flags)));
}
match expect {
ExpectVal::Ext => {
expect = ExpectVal::None;
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => {
raw_exts.push(ext_of_bytes(v));
// Drop `-e` / `--extension`, keeping any earlier flags in a bundle (`-HIe` -> `-HI`).
if !flags.is_empty() {
let prev = &flags[flags.len() - 1];
if prev.len() > 2 && prev.as_bytes()[0] == b'-' && prev.as_bytes()[1] != b'-' {
let at_12__ = flags.len() - 1;
flags[at_12__] = Str::from(&prev[..prev.len() - 1]);
} else {
flags.truncate(flags.len() - 1);
}
}
},
}
continue;
},
ExpectVal::Exclude => {
expect = ExpectVal::None;
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => { fault = LineFault::Malformed; },
}
continue;
},
ExpectVal::Size => {
expect = ExpectVal::None;
match try_decode_utf8(v) {
Some(s) => match parse_size(&s) {
Some(r) => sizes.push(r),
None => return Err(Fault::Message(rt::text(&[&"invalid value '", &s, &"' for '--size'"]))),
},
None => { fault = LineFault::Usage; },
}
continue;
},
ExpectVal::Other => {
expect = ExpectVal::None;
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => { fault = LineFault::Usage; },
}
continue;
},
ExpectVal::Format => {
expect = ExpectVal::None;
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => { fault = LineFault::Usage; },
}
continue;
},
ExpectVal::None => {},
}
// `-x`/`-X` own every word after them (flags, patterns, roots) until a lone `;` ends
// the command, exactly as `fd` reads it; the words stay raw OS bytes for the child.
if exec_mode {
if rt::bytes::eq(v, b";") {
exec_mode = false;
match finish_exec(&exec_words, exec_kind) {
Some(e) => execs.push(e),
None => { fault = LineFault::Usage; },
}
exec_words = Vec::with_capacity(4);
} else {
exec_words.push(rt::clone_vec(rw));
}
continue;
}
if !after_dd && rt::bytes::eq(v, b"--") {
after_dd = true;
continue;
}
if !after_dd && v.len() > 1 && v[0] == b'-' {
if v[1] == b'-' {
if rt::bytes::eq(v, b"--extension") {
expect = ExpectVal::Ext;
flags.push(Str::lit("--extension"));
continue;
}
if rt::bytes::eq(v, b"--exclude") {
expect = ExpectVal::Exclude;
flags.push(Str::lit("--exclude"));
continue;
}
// `--strip-cwd-prefix[=<when>]` takes its value only inline, as `fd` does: the bare
// flag means `always`, and a following word stays the pattern.
if rt::bytes::eq(v, b"--strip-cwd-prefix") {
strip = Some(StripCwd::Always);
continue;
}
if bytes_starts_with(v, b"--strip-cwd-prefix=") {
match strip_when(&v[19..v.len()]) {
Some(s) => { strip = Some(s); },
None => { fault = LineFault::Usage; },
}
continue;
}
if rt::bytes::eq(v, b"--size") {
expect = ExpectVal::Size;
continue;
}
if bytes_starts_with(v, b"--size=") {
match try_decode_utf8(&v[7..v.len()]) {
Some(s) => match parse_size(&s) {
Some(r) => sizes.push(r),
None => return Err(Fault::Message(rt::text(&[&"invalid value '", &s, &"' for '--size'"]))),
},
None => { fault = LineFault::Usage; },
}
continue;
}
if rt::bytes::eq(v, b"--exec") || rt::bytes::eq(v, b"--exec-batch") {
let want: u8 = if rt::bytes::eq(v, b"--exec") {
1
} else {
2
};
if exec_kind != 0 && exec_kind != want {
fault = LineFault::Usage;
break;
}
exec_kind = want;
exec_mode = true;
continue;
}
// `--hyperlink`/`--hyper` take their value only inline (fd requires the `=`):
// the bare flag means `auto`, and a following word stays the pattern.
if rt::bytes::eq(v, b"--hyperlink") || rt::bytes::eq(v, b"--hyper") {
flags.push(Str::lit("--hyperlink=auto"));
continue;
}
if rt::bytes::eq(v, b"--format") {
expect = ExpectVal::Format;
flags.push(Str::lit("--format"));
continue;
}
if bytes_starts_with(v, b"--exec=") || bytes_starts_with(v, b"--exec-batch=") {
let batch: bool = bytes_starts_with(v, b"--exec-batch=");
let want: u8 = if batch {
2
} else {
1
};
if exec_kind != 0 && exec_kind != want {
fault = LineFault::Usage;
break;
}
exec_kind = want;
exec_mode = true;
let head: u64 = if batch {
13
} else {
7
};
exec_words.push(bytes_from_slice(&v[head as usize..v.len()]));
continue;
}
if long_takes_value(spec, v) {
expect = ExpectVal::Other;
flags.push(rt::text::from_utf8_lossy(v));
continue;
}
if bytes_starts_with(v, b"--extension=") {
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => raw_exts.push(ext_of_bytes(&v[12..v.len()])),
}
continue;
}
if bytes_starts_with(v, b"--exclude=") {
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => { fault = LineFault::Malformed; },
}
continue;
}
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => { fault = LineFault::Usage; },
}
continue;
}
if rt::bytes::eq(v, b"-S") {
expect = ExpectVal::Size;
continue;
}
if v.len() > 2 && v[1] == b'S' {
match try_decode_utf8(&v[2..v.len()]) {
Some(s) => match parse_size(&s) {
Some(r) => sizes.push(r),
None => { fault = LineFault::Usage; },
},
None => { fault = LineFault::Usage; },
}
continue;
}
if rt::bytes::eq(v, b"-x") || rt::bytes::eq(v, b"-X") {
let want: u8 = if rt::bytes::eq(v, b"-x") {
1
} else {
2
};
if exec_kind != 0 && exec_kind != want {
fault = LineFault::Usage;
break;
}
exec_kind = want;
exec_mode = true;
continue;
}
let (nx, ext_inline) = short_bundle_expect(spec, v);
if ext_inline > 0 {
match try_decode_utf8(v) {
Some(s) => flags.push(s),
None => {
if ext_inline > 2 {
match try_decode_utf8(&v[..(ext_inline - 1) as usize]) {
Some(hs) => flags.push(hs),
None => { fault = LineFault::Usage; },
}
}
raw_exts.push(ext_of_bytes(&v[ext_inline as usize..v.len()]));
},
}
continue;
}
match try_decode_utf8(v) {
Some(s) => {
expect = nx;
flags.push(s);
},
None => {
// A byte >= 0x80 can never sit in a flag name, so this token only fails: `-E`
// wants text (an exclude) while every other flag only asks for a good word.
let mut saw_excl: bool = false;
for bj in 1..v.len() as u64 {
let ch: u8 = v[bj as usize];
if ch == b'E' {
saw_excl = true;
break;
}
if ch >= 128 || short_takes_value(spec, ch) {
break;
}
}
fault = if saw_excl {
LineFault::Malformed
} else {
LineFault::Usage
};
},
}
continue;
}
if pos_count == 0 {
pos_count = 1;
match try_decode_utf8(v) {
Some(s) => { pat_text = s; },
None => { raw_pat = Some(rt::clone_vec(rw)); },
}
} else {
pos_count += 1;
roots_given = true;
all_roots_raw.push(rt::clone_vec(rw));
match try_decode_utf8(v) {
Some(s) => roots.push(s),
None => {
any_raw_root = true;
roots.push(rt::text::from_utf8_lossy(v));
},
}
}
}
// A flag left waiting for its value at the end of argv is refused with exit 2, never run as
// an unfiltered search (a dangling `-S` or `-e` used to be dropped silently).
if !matches!(expect, ExpectVal::None) && matches!(fault, LineFault::None) {
return Err(Fault::Message(missing_value_text(expect, &flags)));
}
let mut raw_roots: Vec<Bytes> = Vec::new();
if any_raw_root {
raw_roots = all_roots_raw;
}
// A run left open at the end of argv is the command `fd` reads too, but a run with no word
// at all (`bfd -x echo a \; -x`) is refused with exit 2.
if exec_mode && matches!(fault, LineFault::None) {
match finish_exec(&exec_words, exec_kind) {
Some(e) => execs.push(e),
None => { fault = LineFault::Usage; },
}
}
let pat: SearchPat = match &raw_pat {
Some(rp) => {
let up: bool = has_upper(rp);
let eng: bool = needs_regex(rp);
SearchPat { text: Str::new(), raw: Some(rt::clone_vec(rp)), upper: up, engine: eng }
},
None => {
let up: bool = has_upper(pat_text.clone().as_bytes());
let eng: bool = needs_regex(pat_text.clone().as_bytes());
SearchPat { text: pat_text, raw: None, upper: up, engine: eng }
},
};
Ok(RawLine { flags, pat, raw_exts, sizes, exec: execs, roots, raw_roots, roots_given, strip, fault })
}

pub(crate) fn write_info(text: &str) -> u8 {
match 'try_14: {
let _ = match rt::sys::stdio::write_out_or_broken_pipe(text.as_bytes()) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { kind, path }) => {
let e: IoError = (IoError { kind, path }).with_path("<stdout>");
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &e.path, &": ", &rt::IoKind::message(e.kind)]));
2
}, }
}

/// Reads one `--ignore-file` whole: its bytes go to the ignore parser unchanged (a rule file is
/// not required to be UTF-8), and a file that cannot be read is reported and skipped.
pub(crate) fn read_custom_ignore(path: &str) -> Option<Bytes> {
match heme_walk::read_ignore_file_fs(&rt::owned(&path)) {
heme_walk::IgnoreRead::Ok(data) => Some(data),
heme_walk::IgnoreRead::Skipped => None,
heme_walk::IgnoreRead::Io(kind) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &path, &": ", &rt::IoKind::message(kind)]));
None
},
}
}

pub(crate) fn compile_pattern(opts: &Options) -> Result<Pattern, heme_regex::Refused> {
match &opts.raw_pattern {
Some(rp) => if matches!(opts.kind, Kind::Exact) {
Ok(Pattern::compile_raw_exact(rp, opts.case, opts.reach))
} else {
Ok(Pattern::compile_raw_literal(rp, opts.case, opts.reach, rt::path::host_flavor()))
},
None => Pattern::compile(&opts.pattern, opts.kind, opts.case, opts.reach, rt::path::host_flavor()),
}
}

/// What checking one PATH root found: a directory the walk can search, an entry that exists but
/// is not a directory (a file PATH, which `fd 10.5.2` refuses), or a failed stat/open with the
/// error the caller reports.
#[derive(Debug)]
pub(crate) enum RootCheck {
Ready,
NotDir,
Failed(IoError),
}

#[derive(Debug)]
pub(crate) enum RootOpen {
Opened(i32),
NotDir,
Failed(IoError),
}

/// Verifies and opens one POSIX root directory in a single `openat(O_RDONLY | O_DIRECTORY)` so
/// the walker reuses the descriptor instead of stat'ing, opening, closing, stat'ing and reopening.
pub(crate) fn verify_open_posix_root(rv: &[u8]) -> RootOpen {
match 'try_15: {
let d: DirFd = match open_walk_dir_bytes(rv, "", true) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(RootOpen::Opened(rt::DirFd::into_raw(d)))
} { Ok(v) => v, Err(Errno { code }) => {
if code == libc::ENOTDIR || code == libc::EACCES || code == libc::EPERM {
match heme_walk::raw_root_stat(rv) {
Ok(st) => {
if !matches!(st.kind, FileKind::Dir) {
return RootOpen::NotDir;
}
},
Err(e) => return RootOpen::Failed(e),
}
}
RootOpen::Failed(rt::sys::io_of(code, &rt::text::from_utf8_lossy(rv)))
}, }
}

/// Checks one raw-byte root before the walk: it must be a directory, following a symlink the way
/// `stat(2)` does (so a link to a directory is a root and a link to a file is not), and unless
/// `-d 0` stops at the root it must open. `fd` treats a file PATH as an error, so a regular file,
/// a device or a broken link is never searched as a single entry.
pub(crate) fn verify_raw_root(rv: &[u8], cwd: &str, max_depth: Option<u64>) -> RootCheck {
let st: Stat = match stat_walk_root_bytes(rv, cwd) { Ok(v) => v, Err(IoError { kind, path }) => return RootCheck::Failed(IoError { kind, path }), };
if !matches!(st.kind, FileKind::Dir) {
return RootCheck::NotDir;
}
if max_depth == Some(0) {
return RootCheck::Ready;
}
let d: DirFd = match open_walk_dir_bytes(rv, cwd, true) { Ok(v) => v, Err(Errno { code }) => return RootCheck::Failed(rt::sys::io_of(code, &rt::text::from_utf8_lossy(rv))), };
rt::DirFd::close_quiet(d);
RootCheck::Ready
}

pub(crate) fn verify_str_root(root: &str, cwd: &str, max_depth: Option<u64>) -> RootCheck {
let st: Stat = {
match heme_walk::root_stat(root) { Ok(v) => v, Err(IoError { kind, path }) => return RootCheck::Failed(IoError { kind, path }), }
};
if !matches!(st.kind, FileKind::Dir) {
return RootCheck::NotDir;
}
if max_depth == Some(0) {
return RootCheck::Ready;
}
let d: DirFd = match open_walk_dir_bytes(root.as_bytes(), cwd, true) { Ok(v) => v, Err(Errno { code }) => return RootCheck::Failed(rt::sys::io_of(code, root)), };
rt::DirFd::close_quiet(d);
RootCheck::Ready
}

pub(crate) fn run_raw_words(raw_words: &Vec<Bytes>) -> Result<u8, rt::OneOf4<Fault, IoError, Malformed, heme_regex::Refused>> {
let mut opts: Options = parse_raw(raw_words).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
// `--ignore-file`: each file is read once here, before anything is searched, so every root
// shares one copy of its rules. fd warns about a file it cannot read and keeps going.
if !opts.ignore_files.is_empty() {
let mut loaded: Vec<Bytes> = Vec::new();
for f in opts.ignore_files.iter() {
match read_custom_ignore(&rt::owned(&f)) {
Some(data) => loaded.push(data),
None => {},
}
}
opts.custom_ignores = loaded;
}
// `-o`/`--owner`: a name is resolved once, before the walk; Windows has no uid/gid to match.
match opts.owner_spec {
Some(ref spec) => {
opts.owner = owner_of(&rt::owned(&spec)).map_err(rt::OneOf4::A)?;
},
None => {},
}
// `-C`/`--base-directory` makes that directory the search's own: every root is resolved under
// it, a record is printed relative to it, and a child runs in it. Nothing here changes this
// process's working directory, so the caller keeps the one it had.
match &opts.base_dir {
Some(dir) => {
let resolved: Str = rt::sys::fs::resolve(&rt::owned(&dir)).map_err(rt::OneOf4::B)?;
let base_raw: Bytes = bytes_from_slice(resolved.as_bytes());
match verify_raw_root(&base_raw, "", None) {
RootCheck::Ready => {
opts.base = Some(resolved.clone());
// The base's own directory prints bare names unless the walk keeps a `./`
// prefix, and an explicit `.` always keeps the one it wrote (`fd -C d '' .`
// prints `./one.txt`).
let keep: bool = keeps_cwd_prefix(&opts);
// The root set has one form before the join and one after it: the bytes of
// each PATH (its own, or the text one's) resolved under the base. No text
// twin is kept, so `-C` can never search a lossy stand-in for a real root.
let mut joined: Vec<Bytes> = Vec::new();
if !opts.raw_roots.is_empty() {
for r in opts.raw_roots.iter() {
joined.push(under_base(&resolved, r, keep));
}
} else {
for r in opts.roots.iter() {
let rv: Bytes = bytes_from_slice(r.as_bytes());
joined.push(under_base(&resolved, &rv, keep));
}
}
// Filled in place: the two root lists are owning slots, and `-C` replaces
// what the command line wrote rather than storing over it.
opts.raw_roots.truncate(0);
for r in joined.iter() {
opts.raw_roots.push(rt::clone_vec(r));
}
opts.roots.truncate(0);
},
RootCheck::NotDir => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: --base-directory '", &dir, &"': not a directory"]));
return Ok(1);
},
RootCheck::Failed(e) => {
let why: Str = rt::IoKind::message(e.kind);
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: --base-directory '", &dir, &"': ", &why]));
return Ok(1);
},
}
},
None => {},
}
if matches!(opts.changed_within_spec, Some(_)) || matches!(opts.changed_before_spec, Some(_)) {
// The clock and the local zone are the caller's to hand over (`main` wires the system
// ones): holding `std.os.Libc` is no licence to conjure them here.
let now_ns: i64 = rt::time::wall_ns();
match resolve_changed(&mut opts, now_ns) {
Some(spec) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: '", &spec, &"' is not a valid date or duration"]));
return Ok(1);
},
None => {},
}
}
if matches!(opts.reach, Reach::Leaf) && pattern_has_separator(&opts) {
return Err(rt::OneOf4::A(Fault::NeedsFullPath));
}
let only_when_found: bool = opts.quiet;
let pat_is_empty: bool = opts.pattern.is_empty() && matches!(opts.raw_pattern, None) && opts.ands.is_empty();
let need_color_resolve: bool = opts.exec.is_empty() && !opts.quiet && (matches!(opts.hyperlink_when, HyperlinkWhen::Auto) || (matches!(opts.format, None) && !pat_is_empty));
if need_color_resolve {
opts.color = resolve_color_mode(opts.color);
} else {
opts.color = ColorMode::Never;
}
// `--hyperlink=auto` follows the colour decision, as fd's `auto` does; a link needs the
// absolute directory a relative record is resolved against.
opts.hyperlink = match opts.hyperlink_when {
HyperlinkWhen::Always => true,
HyperlinkWhen::Never => false,
HyperlinkWhen::Auto => matches!(opts.color, ColorMode::Always),
};
if opts.hyperlink {
opts.link_base = match &opts.base {
Some(b) => rt::owned(&b),
None => rt::sys::fs::resolve(".").map_err(rt::OneOf4::B)?,
};
}
// A malformed `-g` glob is refused before anything is searched, as fd refuses it: the matcher
// would otherwise read `[` as a literal and print silent nonsense with exit 0.
if matches!(opts.kind, Kind::Glob) {
match opts.raw_pattern {
None => match glob_syntax_error(&opts.pattern) {
Some(why) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: error parsing glob '", &opts.pattern, &"': ", &why]));
return Ok(1);
},
None => {},
},
Some(_) => {},
}
}
if matches!(opts.and_kind, Kind::Glob) {
for i in 0..opts.ands.len() as u64 {
match glob_syntax_error(&opts.ands[i as usize]) {
Some(why) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: error parsing glob '", &opts.ands[i as usize], &"': ", &why]));
return Ok(1);
},
None => {},
}
}
}
let mut pat: Pattern = compile_pattern(&opts).map_err(rt::OneOf4::D)?;
// Every `--and` pattern reads the same subject as the first, so one result must satisfy all of
// them (fd's AND, never an alternation).
for extra in opts.ands.iter() {
pat.and_text(&rt::owned(&extra), opts.and_kind, opts.case).map_err(rt::OneOf4::D)?;
}
// `--tracked` replaces the walk with Git's index: it verifies its own roots, so the root
// checks below (which open directories) never run for it.
if opts.tracked {
return Ok(run_tracked(opts, &pat).map_err(rt::OneOf4::B)?);
}
let win_cwd: Str = {
Str::new()
};
let n_roots_in: u64 = if !opts.raw_roots.is_empty() {
opts.raw_roots.len() as u64
} else {
opts.roots.len() as u64
};
// Pre-open only a single root so multi-root invocations never hold extra descriptors under tight RLIMIT_NOFILE.
let pre_open: bool = !(opts.max_depth == Some(0)) && n_roots_in == 1;
let mut pre_fds: Vec<i32> = Vec::new();
let end_22__ = 'defer_22: {
if !opts.raw_roots.is_empty() {
let mut good_raw: Vec<Bytes> = Vec::new();
for rr in opts.raw_roots.iter() {
let rv = rr;
let lbl: Str = rt::text::from_utf8_lossy(rv);
if pre_open {
match verify_open_posix_root(rv) {
RootOpen::Opened(fd) => {
good_raw.push(rt::clone_vec(rr));
pre_fds.push(fd);
},
RootOpen::NotDir => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &lbl, &": is not a directory"])),
RootOpen::Failed(e) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &lbl, &": ", &rt::IoKind::message(e.kind)])),
}
} else {
match verify_raw_root(rv, &win_cwd, opts.max_depth) {
RootCheck::Ready => good_raw.push(rt::clone_vec(rr)),
RootCheck::NotDir => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &lbl, &": is not a directory"])),
RootCheck::Failed(e) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &lbl, &": ", &rt::IoKind::message(e.kind)])),
}
}
}
// `fd` exits 1 only when there was no root to search at all; one bad root beside a good
// one warns on stderr and the search that ran still exits 0.
if good_raw.is_empty() {
break 'defer_22 Ok(1);
}
opts.raw_roots = good_raw;
} else {
let mut good_roots: Vec<Str> = Vec::new();
for root in opts.roots.iter() {
if pre_open {
match verify_open_posix_root(root.as_bytes()) {
RootOpen::Opened(fd) => {
good_roots.push(rt::owned(&root));
pre_fds.push(fd);
},
RootOpen::NotDir => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": is not a directory"])),
RootOpen::Failed(e) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": ", &rt::IoKind::message(e.kind)])),
}
} else {
match verify_str_root(root, &win_cwd, opts.max_depth) {
RootCheck::Ready => good_roots.push(rt::owned(&root)),
RootCheck::NotDir => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": is not a directory"])),
RootCheck::Failed(e) => rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &root, &": ", &rt::IoKind::message(e.kind)])),
}
}
}
if good_roots.is_empty() {
break 'defer_22 Ok(1);
}
opts.roots = good_roots;
}
// `-x`/`-X` replace printing: the walk captures its results (NUL-separated, no trailing
// directory slash) and every run sees that same set, so stacked commands agree on their input
// and the first failing child still makes the exit `1`. Stacked `-x` commands run per result
// (all of one result's commands, then the next result's), as `fd` runs them.
if !opts.exec.is_empty() {
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
let res: ParRunOutcome = if plan.workers > 1 || opts.follow {
match par_search_run_fds(&opts, &pat, plan, OutMode::Capture, &mut pre_fds) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf4::B(e)) }
} else {
match serial_search_run_fds(&opts, &pat, OutMode::Capture, &mut pre_fds) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf4::B(e)) }
};
if opts.show_errors {
report_par_diags(&res.diags);
}
break 'defer_22 Ok(Exec::run_many(&opts.exec, &res.captured, opts.threads, &opts.base, opts.batch_size, &opts.path_separator));
}
let plan: heme_walk::FdPlan = resolve_par_plan(opts.threads);
// `-j 1` takes the serial depth-first engine: `openat` off the directory already open, the
// kernel's dirent chunks straight to the sink, no threads and no shared writer. `-L` stays on
// the parallel engine, whose sorted single-worker pass is what its traversal order promises.
let res: ParRunOutcome = if opts.follow || plan.workers > 1 {
match par_search_run_fds(&opts, &pat, plan, OutMode::Stdout, &mut pre_fds) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf4::B(e)) }
} else {
match serial_search_run_fds(&opts, &pat, OutMode::Stdout, &mut pre_fds) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf4::B(e)) }
};
if res.epipe {
break 'defer_22 Ok(0);
}
if opts.show_errors {
report_par_diags(&res.diags);
}
if res.found || !only_when_found {
Ok(0)
} else {
Ok(1)
}
};
close_raw_fds(&mut pre_fds);
end_22__
}

/// Whether PATTERN holds a path separator, which a leaf-only match can never reach (so `fd` and
/// `bfd` both refuse it instead of printing nothing). On Windows, literal and glob patterns also
/// treat `\\` as a path separator (while regex patterns keep `\\` for escapes like `\\.`).
pub(crate) fn pattern_has_separator_for(opts: &Options, os: Os) -> bool {
let check_backslash: bool = matches!(os, Os::Windows) && (matches!(opts.kind, Kind::Literal) || matches!(opts.kind, Kind::Glob));
match &opts.raw_pattern {
Some(rp) => has_sep_byte(rp, check_backslash),
None => has_sep_byte(opts.pattern.as_bytes(), check_backslash),
}
}

pub(crate) fn pattern_has_separator(opts: &Options) -> bool {
pattern_has_separator_for(opts, target_os())
}

pub(crate) fn has_sep_byte(b: &[u8], check_backslash: bool) -> bool {
for i in 0..b.len() as u64 {
let c: u8 = b[i as usize];
if c == b'/' || (check_backslash && c == b'\\') {
return true;
}
}
false
}

pub(crate) fn exec_raw_words(raw_words: &Vec<Bytes>) -> u8 {
match run_raw_words(raw_words) { Ok(v) => v, Err(rt::OneOf4::A(Fault::Help)) => write_info(USAGE), Err(rt::OneOf4::A(Fault::Version)) => write_info(&rt::text(&[&VERSION, &"\n"])), Err(rt::OneOf4::A(Fault::Message(text))) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &text]));
2
}, Err(rt::OneOf4::A(Fault::Usage)) => {
rt::sys::stdio::eprintln("hfd: bad command line; try `hfd -h`");
2
}, Err(rt::OneOf4::A(Fault::NeedsFullPath)) => {
rt::sys::stdio::eprintln("hfd: the pattern holds a path separator, so it can only match a whole path; add -p/--full-path");
1
}, Err(rt::OneOf4::D(heme_regex::Refused { from, to, why })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: regex: ", &why, &" (bytes ", &from, &"..", &to, &")"]));
2
}, Err(rt::OneOf4::B(IoError { kind, path })) => {
let why: Str = rt::IoKind::message(kind);
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: ", &path, &": ", &why]));
2
}, Err(rt::OneOf4::C(Malformed { .. })) => {
rt::sys::stdio::eprintln("hfd: a path, pattern, or ignore file is not UTF-8");
2
}, }
}

/// Runs `exec_raw_words` under a scoped `SIGPIPE` guard so `bfd` still turns closed-pipe writes
/// into `EPIPE`, while `std.sys.WatchedSpawn` resets an owned `SIG_IGN` to `SIG_DFL` in spawned
/// children (`-x`/`-X`, `--owner`) and preserves an inherited `SIG_IGN`.
pub(crate) fn exec_raw_words_scoped(raw_words: &Vec<Bytes>) -> u8 {
let sigpipe: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let code: u8 = exec_raw_words(raw_words);
match sigpipe {
Some(g) => g.restore(),
None => {},
}
code
}

pub fn main() -> u8 {
{
let raw_args: Vec<Bytes> = rt::os::args_bytes();
exec_raw_words_scoped(&raw_args)
}
}

/// `root` resolved under the absolute base directory `base`. A root that is already absolute keeps
/// its own bytes, and `.` is the base itself: as `base/.` when the walk keeps a `./` prefix, so an
/// explicit `.` still prints the `./` it wrote.
pub(crate) fn under_base(base: &str, root: &[u8], keep_cwd_pfx: bool) -> Bytes {
let flavor: PathFlavor = rt::path::host_flavor();
if rt::bytes::eq(root, b".") && !keep_cwd_pfx {
return bytes_from_slice(base.as_bytes());
}
resolve_abs_bytes_in(flavor, base, root)
}
