use std.str
pub fn lookup(name:str) -> i64 {
    if name == "--normal" { return 128 }
    if name == "--unified" { return 85 }
    if name == "--context" { return 67 }
    if name == "--ed" { return 101 }
    if name == "--forward-ed" { return 102 }
    if name == "--rcs" { return 110 }
    if name == "--side-by-side" { return 121 }
    if name == "--width" { return 87 }
    if name == "--left-column" { return 136 }
    if name == "--suppress-common-lines" { return 137 }
    if name == "--label" { return 76 }
    if name == "--brief" { return 113 }
    if name == "--report-identical-files" { return 115 }
    if name == "--recursive" { return 114 }
    if name == "--new-file" { return 78 }
    if name == "--no-dereference" { return 143 }
    if name == "--text" { return 97 }
    if name == "--minimal" { return 100 }
    if name == "--ignore-case" { return 105 }
    if name == "--ignore-all-space" { return 119 }
    if name == "--ignore-space-change" { return 98 }
    if name == "--ignore-trailing-space" { return 90 }
    if name == "--ignore-blank-lines" { return 66 }
    if name == "--strip-trailing-cr" { return 151 }
    if name == "--expand-tabs" { return 116 }
    if name == "--initial-tab" { return 84 }
    if name == "--suppress-blank-empty" { return 154 }
    if name == "--color" { return 155 }
    if name == "--stat" { return 156 }
    if name == "--apply" { return 157 }
    if name == "--check" { return 158 }
    if name == "--output" { return 111 }
    0
}
pub fn usage() -> str {
    var b = Bytes.new()
    b.push_str("Usage: hdiff [OPTIONS] [FILE]...\n\nArguments:\n  [FILE]...  Two files or directories. Use - for stdin.\n\nOptions:\n")
    b.push_str("      --normal                  Normal output (default).\n")
    b.push_str("  -U, --unified <N>             -u or --unified[=N]: unified patch (default 3 lines of context).\n")
    b.push_str("  -C, --context <N>             -c or --context[=N]: context diff (default 3 lines).\n")
    b.push_str("  -e, --ed                      Write an ed script.\n")
    b.push_str("  -f, --forward-ed              Write a forward ed script.\n")
    b.push_str("  -n, --rcs                     Write an RCS diff.\n")
    b.push_str("  -y, --side-by-side            Show both files in columns.\n")
    b.push_str("  -W, --width <N>               Use N columns (default 130).\n")
    b.push_str("      --left-column             Show only the left side for common lines.\n")
    b.push_str("      --suppress-common-lines   Hide common lines in side-by-side output.\n")
    b.push_str("  -L, --label <TEXT>            Replace one filename and timestamp. Repeat for both sides.\n")
    b.push_str("  -q, --brief                   Report only whether files differ.\n")
    b.push_str("  -s, --report-identical-files  Report identical files.\n")
    b.push_str("  -r, --recursive               Recurse into subdirectories.\n")
    b.push_str("  -N, --new-file                Compare missing files as empty.\n")
    b.push_str("      --no-dereference          Compare symbolic links themselves.\n")
    b.push_str("  -a, --text                    Treat binary files as text.\n")
    b.push_str("  -d, --minimal                 Find a smallest set of changes, even on difficult inputs.\n")
    b.push_str("  -i, --ignore-case             Ignore ASCII case.\n")
    b.push_str("  -w, --ignore-all-space        Ignore all white space.\n")
    b.push_str("  -b, --ignore-space-change     Ignore changes in the amount of white space.\n")
    b.push_str("  -Z, --ignore-trailing-space   Ignore trailing white space.\n")
    b.push_str("  -B, --ignore-blank-lines      Ignore changes containing only blank lines.\n")
    b.push_str("      --strip-trailing-cr       Remove a carriage return immediately before a newline.\n")
    b.push_str("  -t, --expand-tabs             Expand tabs in output.\n")
    b.push_str("  -T, --initial-tab             Make tabs line up by prepending a tab.\n")
    b.push_str("      --suppress-blank-empty    Omit the prefix space on blank context lines.\n")
    b.push_str("      --color <COLOR>           Use --color[=WHEN]; bare --color detects a terminal. [possible\n                                values: never, always, auto]\n")
    b.push_str("      --stat                    Count visible additions, deletions and unchanged lines.\n")
    b.push_str("      --apply                   Apply a unified PATCH to BASE.\n")
    b.push_str("      --check                   With --apply, only check whether the patch fits; exit 0, 1, or 2.\n")
    b.push_str("  -o, --output <FILE>           Write the patched file here instead of stdout.\n")
    b.push_str("  -h, --help                    Print help\n")
    b.push_str("  -V, --version                 Print version\n")
    b.push_str("\nRun 'hdiff --help-all' to include hidden options.\n")
    b.slice_str(0,b.len())
}
