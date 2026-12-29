use std.str
use std.collections.{Dict}

pub fn help() -> str { "hfd 0.1.0 — a file finder in Rust\n\nusage: hfd [OPTIONS] [PATTERN] [PATH...]\n\n  -e, --extension EXT     only files with this extension (repeatable)\n  -t, --type TYPE         f|file, d|directory|dir, l|symlink, x|executable, e|empty,\n                          s|socket, p|pipe, b|block-device, c|char-device (repeatable)\n  -d, --max-depth N       do not descend deeper than N\n      --min-depth N       only entries at least N deep\n      --exact-depth N     only entries exactly N deep\n  -H, --hidden            include hidden entries (--no-hidden overrides it)\n  -I, --no-ignore         do not read .fdignore, .gitignore, .ignore or .git/info/exclude\n      --no-ignore-vcs     keep .ignore and .fdignore, skip .gitignore/.git/info/exclude\n      --ignore-vcs        undo --no-ignore-vcs\n      --no-ignore-parent  skip .gitignore/.ignore/.fdignore above each search root\n      --ignore-parent     undo --no-ignore-parent\n      --no-require-git    apply git ignore files outside a repository too\n      --require-git       undo --no-require-git (the default)\n      --ignore-file FILE  also read FILE as a .gitignore-format rule file (repeatable, lowest tier)\n      --ignore-contain NAME   skip a directory holding an entry named NAME (e.g. CACHEDIR.TAG)\n  -u, --unrestricted      -H -I\n  -L, --follow            follow symbolic links\n      --no-follow         do not follow symbolic links (default)\n  -E, --exclude GLOB      skip entries matching GLOB (repeatable; a malformed glob is refused)\n  -C, --base-directory DIR   run the search from DIR (records print relative to it)\n      --search-path DIR   an alternative root set to a positional PATH (repeatable)\n      --tracked           list Git's tracked files under each PATH (reads .git/index, no tree walk)\n      --and PATTERN       also require PATTERN (repeatable; a regex unless -g/-F/--exact)\n  -S, --size SPEC         only files of this size: [+|-]N[b|k|m|g|t|ki|mi|gi|ti] (repeatable)\n      --changed-within WHEN   only entries modified in the last WHEN (10min, 2h, 3d, 1w, 1mo, 1y, 2 hours) or after a date (2020-01-01, 2020-01-01T12:00:00Z)\n      --change-newer-than WHEN, --newer WHEN, --changed-after WHEN   aliases of --changed-within\n      --changed-before WHEN   only entries modified before that same kind of WHEN\n      --change-older-than WHEN, --older WHEN   aliases of --changed-before\n  -o, --owner USER:GROUP  only entries owned by USER and/or GROUP (a numeric id, a name from\n                          /etc/passwd or /etc/group, or on macOS a Directory Services account;\n                          a leading ! excludes; POSIX only, refused on Windows)\n  -x, --exec CMD...       run CMD once per result instead of printing it\n  -X, --exec-batch CMD... run CMD once with every result (placeholders: {}, {/}, {//}, {.}, {/.})\n      --batch-size N      the most results one -X child takes (0 = hfd's own cap)\n  -j, --threads N         worker threads for parallel search (0 = auto: up to 32, or 8 on\n                          macOS; 1 = serial)\n  -1                      stop after the first result\n  -l, --list-details      list results like 'ls -l -h' (one row per entry, as fd's batch ls)\n      --max-results N     stop after N results\n      --prune             do not descend into directories that match\n      --one-file-system   do not cross filesystem boundaries\n  -F, --fixed-strings     PATTERN is a plain substring (alias: --literal)\n  -g, --glob              PATTERN is a shell glob\n      --exact             PATTERN must equal the whole name (or path with -p), literally\n      --regex             PATTERN is a regular expression (the default; undoes -g)\n  -p, --full-path         match the full absolute path, as fd does\n  -i, --ignore-case       fold ASCII case (default: smart case)\n  -s, --case-sensitive    never fold case\n  -0, --print0            end each path with NUL\n  -a, --absolute-path     print absolute paths (--relative-path overrides it)\n      --relative-path     undo -a/--absolute-path\n      --path-separator SEP    print SEP between path components instead of the native separator\n      --format TEMPLATE   print TEMPLATE per result: {}, {/}, {//}, {.}, {/.}; {{ and }} are literal\n      --strip-cwd-prefix[=auto|always|never]  drop a leading ./ (default: auto; keeps ./ for -0, -x/-X, or explicit PATH)\n  -c, --color WHEN        never, always or auto\n      --hyperlink[=auto|always|never]  wrap each path in an OSC 8 file:// link (bare = auto)\n  -q, --quiet             no output; stop at the first match\n      --has-results       alias for --quiet: exit 1 when nothing matched\n      --show-errors       report entries the walk could not read (fd is quiet by default)\n  -h, --help              this text\n  -V, --version           the version\n\n.fdignore rules outrank .ignore, .gitignore and the global gitignore, as in fd.\n--tracked reads the file set from Git's index: exactly the paths 'git ls-files' names under each\nPATH, so untracked and ignored files never appear and a deleted path still does. It reads\n<git_dir>/index and lists nothing else, stat'ing a worktree file only for -t e, -t x, -S and\n--changed-*. Dot-entries stay hidden unless -H is passed, -t d matches only submodule entries, and -I/-u/-L/\n--prune/--one-file-system have nothing to act on. Outside a repository it exits 1.\nExits 0 after a search that ran (1 only for -q/--has-results with no match, when no\nroot could be searched, or when --tracked found no repository), 2 on a bad command line.\n" }

pub fn spec(mut names: Dict,mut values: Dict,mut longs: StrVec) {
    longs.push("extension")
    names.set("--extension","extension")
    names.set("-e","extension")
    values.set("extension","Vec<str>")
    longs.push("type")
    names.set("--type","type")
    names.set("-t","type")
    values.set("type","Vec<str>")
    longs.push("max-depth")
    names.set("--max-depth","max-depth")
    names.set("-d","max-depth")
    values.set("max-depth","Option<u64>")
    longs.push("min-depth")
    names.set("--min-depth","min-depth")
    values.set("min-depth","u64")
    longs.push("hidden")
    names.set("--hidden","hidden")
    names.set("-H","hidden")
    longs.push("no-ignore")
    names.set("--no-ignore","no-ignore")
    names.set("-I","no-ignore")
    longs.push("unrestricted")
    names.set("--unrestricted","unrestricted")
    names.set("-u","unrestricted")
    longs.push("follow")
    names.set("--follow","follow")
    names.set("-L","follow")
    longs.push("no-follow")
    names.set("--no-follow","no-follow")
    longs.push("exclude")
    names.set("--exclude","exclude")
    names.set("-E","exclude")
    values.set("exclude","Vec<str>")
    longs.push("tracked")
    names.set("--tracked","tracked")
    longs.push("threads")
    names.set("--threads","threads")
    names.set("-j","threads")
    values.set("threads","u64")
    longs.push("one-result")
    names.set("--one-result","one-result")
    names.set("-1","one-result")
    longs.push("max-results")
    names.set("--max-results","max-results")
    values.set("max-results","u64")
    longs.push("exact-depth")
    names.set("--exact-depth","exact-depth")
    values.set("exact-depth","Option<u64>")
    longs.push("prune")
    names.set("--prune","prune")
    longs.push("one-file-system")
    names.set("--one-file-system","one-file-system")
    longs.push("changed-within")
    names.set("--changed-within","changed-within")
    names.set("--change-newer-than","changed-within")
    names.set("--newer","changed-within")
    names.set("--changed-after","changed-within")
    values.set("changed-within","Option<str>")
    longs.push("changed-before")
    names.set("--changed-before","changed-before")
    names.set("--change-older-than","changed-before")
    names.set("--older","changed-before")
    values.set("changed-before","Option<str>")
    longs.push("fixed-strings")
    names.set("--fixed-strings","fixed-strings")
    names.set("--literal","fixed-strings")
    names.set("-F","fixed-strings")
    longs.push("glob")
    names.set("--glob","glob")
    names.set("-g","glob")
    longs.push("exact")
    names.set("--exact","exact")
    longs.push("regex")
    names.set("--regex","regex")
    longs.push("full-path")
    names.set("--full-path","full-path")
    names.set("-p","full-path")
    longs.push("ignore-case")
    names.set("--ignore-case","ignore-case")
    names.set("-i","ignore-case")
    longs.push("case-sensitive")
    names.set("--case-sensitive","case-sensitive")
    names.set("-s","case-sensitive")
    longs.push("print0")
    names.set("--print0","print0")
    names.set("-0","print0")
    longs.push("absolute-path")
    names.set("--absolute-path","absolute-path")
    names.set("-a","absolute-path")
    longs.push("color")
    names.set("--color","color")
    names.set("-c","color")
    values.set("color","std.sys.ColorMode")
    longs.push("quiet")
    names.set("--quiet","quiet")
    names.set("-q","quiet")
    longs.push("has-results")
    names.set("--has-results","has-results")
    longs.push("base-directory")
    names.set("--base-directory","base-directory")
    names.set("-C","base-directory")
    values.set("base-directory","Option<str>")
    longs.push("and")
    names.set("--and","and")
    values.set("and","Vec<str>")
    longs.push("no-ignore-vcs")
    names.set("--no-ignore-vcs","no-ignore-vcs")
    longs.push("ignore-vcs")
    names.set("--ignore-vcs","ignore-vcs")
    longs.push("no-ignore-parent")
    names.set("--no-ignore-parent","no-ignore-parent")
    longs.push("ignore-parent")
    names.set("--ignore-parent","ignore-parent")
    longs.push("no-require-git")
    names.set("--no-require-git","no-require-git")
    longs.push("require-git")
    names.set("--require-git","require-git")
    longs.push("no-hidden")
    names.set("--no-hidden","no-hidden")
    longs.push("relative-path")
    names.set("--relative-path","relative-path")
    longs.push("show-errors")
    names.set("--show-errors","show-errors")
    longs.push("list-details")
    names.set("--list-details","list-details")
    names.set("-l","list-details")
    longs.push("search-path")
    names.set("--search-path","search-path")
    values.set("search-path","Vec<str>")
    longs.push("path-separator")
    names.set("--path-separator","path-separator")
    values.set("path-separator","Option<str>")
    longs.push("format")
    names.set("--format","format")
    values.set("format","Option<str>")
    longs.push("ignore-file")
    names.set("--ignore-file","ignore-file")
    values.set("ignore-file","Vec<str>")
    longs.push("ignore-contain")
    names.set("--ignore-contain","ignore-contain")
    values.set("ignore-contain","Vec<str>")
    longs.push("batch-size")
    names.set("--batch-size","batch-size")
    values.set("batch-size","Option<u64>")
    longs.push("hyperlink")
    names.set("--hyperlink","hyperlink")
    names.set("--hyper","hyperlink")
    values.set("hyperlink","HyperlinkWhen")
    longs.push("owner")
    names.set("--owner","owner")
    names.set("-o","owner")
    values.set("owner","Option<str>")
    names.set("-S","size"); names.set("--size","size"); values.set("size","size")
}
pub fn usage(msg: str) -> i64 {
    eprintln("hfd: error: "+msg+"\n\nUsage: hfd [OPTIONS] [PATTERN] [ROOTS]...\n\nFor more information, try '--help'.\n")
    2
}
fn distance(a: str,b: str) -> i64 {
    let n = str.len(a)
    let w = str.len(b)+1
    var d: Vec[i64] = Vec.zeroed((n+1)*w)
    for j in 0..w { d[j] = j }
    for i in 1..n+1 {
        d[i*w] = i
        for j in 1..w {
            let p = i*w+j
            var x = d[p-w-1]
            if str.byte_at(a,i-1) != str.byte_at(b,j-1) { x += 1 }
            if d[p-w]+1 < x { x = d[p-w]+1 }
            if d[p-1]+1 < x { x = d[p-1]+1 }
            if i>1 && j>1 && str.byte_at(a,i-1)==str.byte_at(b,j-2) && str.byte_at(a,i-2)==str.byte_at(b,j-1) && d[p-2*w-2]+1 < x { x = d[p-2*w-2]+1 }
            d[p] = x
        }
    }
    d[(n+1)*w-1]
}
pub fn unknown(flag: str,longs: StrVec) -> i64 {
    let s = str.strip_prefix(flag,"--")
    let n = str.len(s)
    var best = 3
    if n > 6 { best = 4 }
    var tip = "to pass '"+flag+"' as a value, use '-- "+flag+"'"
    if n>2 && n<=12 {
        for j in 0..longs.len() {
            let candidate = longs.get(j)
            let d = distance(s,candidate)
            if d < best { best = d; tip = "a similar argument exists: '--"+candidate+"'" }
        }
    }
    usage("unexpected argument '"+flag+"' found\n\n  tip: "+tip)
}
pub fn number(v: str) -> i64 {
    var start = 0
    if str.starts_with(v,"+") { start = 1 }
    let n = str.len(v)
    if n == start { return 1 }
    while start<n && str.byte_at(v,start)==48 { start += 1 }
    for i in start..n { let b = str.byte_at(v,i); if b<48 || b>57 { return 1 } }
    if n-start>20 || (n-start==20 && str.cmp(str.slice(v,start,n),"18446744073709551615")>0) { return 2 }
    0
}
