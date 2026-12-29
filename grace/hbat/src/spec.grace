use std.io
fn line(all: bool,s: str) { if all { io.eprintln(s) } else { println(s) } }
pub fn help(all: bool) {
    line(all,"hbat 0.1.0")
    line(all,"A cat(1) clone with wings: syntax highlighting, git change marks and line ranges.")
    line(all,"")
    line(all,"Usage: hbat [OPTIONS] [FILE]...")
    line(all,"")
    line(all,"Arguments:")
    line(all,"  [FILE]...  Files to print; - reads standard input")
    line(all,"")
    line(all,"Display:")
    line(all,"  -n, --number                        Show line numbers and nothing else")
    line(all,"  -p, --plain                         Plain style; twice also disables paging")
    line(all,"      --style <LIST>                  Comma-separated: auto, default, full, plain, numbers, changes,")
    line(all,"                                      grid, header, header-filename, header-filesize, rule, snip;")
    line(all,"                                      +name adds one, -name removes one")
    line(all,"  -A, --show-all                      Show non-printable characters")
    line(all,"      --nonprintable-notation <MODE>  Notation for non-printable characters (default: unicode)")
    line(all,"                                      [possible values: unicode, caret]")
    line(all,"      --color <WHEN>                  When to color output (default: auto) [possible values: never,")
    line(all,"                                      always, auto]")
    line(all,"      --decorations <WHEN>            When to show decorations (default: auto) [possible values:")
    line(all,"                                      auto, always, never]")
    line(all,"      --strip-ansi <WHEN>             When to strip ANSI sequences (default: auto) [possible values:")
    line(all,"                                      auto, always, never]")
    line(all,"      --tabs <N>                      Tab width (default: pass through, 4 with -A)")
    line(all,"      --wrap <MODE>                   How to wrap long lines (default: auto) [possible values: auto,")
    line(all,"                                      character, never]")
    line(all,"  -S, --chop-long-lines               Do not wrap long lines")
    line(all,"      --terminal-width <N>            Output width; +N or -N is relative to the terminal")
    line(all,"      --file-name <NAME>              Name shown in the header (repeatable)")
    line(all,"")
    line(all,"Highlighting:")
    line(all,"  -l, --language <LANG>        Language for highlighting")
    line(all,"      --theme <NAME>           Color theme")
    line(all,"  -H, --highlight-line <SPEC>  N, N:M or N:+K lines to highlight (repeatable)")
    line(all,"  -r, --line-range <SPEC>      N, N:M, :M, N: or N:+K lines to print (repeatable)")
    line(all,"")
    line(all,"Paging:")
    line(all,"      --paging <WHEN>  When to use the pager (default: auto) [possible values: auto, always, never]")
    line(all,"      --pager <CMD>    Pager command")
    line(all,"")
    line(all,"Diff:")
    line(all,"  -d, --diff              Only show lines with git changes")
    line(all,"      --diff-context <N>  Lines of context around changes (default: 2)")
    line(all,"")
    line(all,"Other:")
    line(all,"  -s, --squeeze-blank      Collapse repeated empty lines")
    line(all,"      --squeeze-limit <N>  Empty lines kept in a squeezed run (default: 1)")
    line(all,"  -L, --list-languages     List known languages and exit")
    line(all,"      --list-themes        List known themes and exit")
    line(all,"  -h, --help               Print this help and exit")
    line(all,"  -V, --version            Print the version and exit")
    line(all,"")
    line(all,"Environment:")
    line(all,"  NO_COLOR, CLICOLOR=0, TERM=dumb     Disable automatic color")
    line(all,"  FORCE_COLOR, CLICOLOR_FORCE         Enable color unless NO_COLOR is non-empty")
    line(all,"  BAT_THEME, BAT_STYLE, BAT_TABS      Defaults for --theme, --style and --tabs")
    line(all,"  BAT_LANGUAGE                        Default language when -l is absent")
    line(all,"  BAT_PAGER, PAGER                    Default pager, BAT_PAGER first")
    line(all,"")
    line(all,"Use -- before a FILE named -. With no FILE, standard input is read.")
}
pub fn name(i: i64) -> str {
    match i {
        0 => "files",
        1 => "number",
        2 => "plain",
        3 => "style",
        4 => "show-all",
        5 => "nonprintable-notation",
        6 => "color",
        7 => "decorations",
        8 => "strip-ansi",
        9 => "tabs",
        10 => "wrap",
        11 => "chop-long-lines",
        12 => "terminal-width",
        13 => "file-name",
        14 => "language",
        15 => "theme",
        16 => "highlight-line",
        17 => "line-range",
        18 => "paging",
        19 => "pager",
        20 => "diff",
        21 => "diff-context",
        22 => "squeeze-blank",
        23 => "squeeze-limit",
        24 => "list-languages",
        25 => "list-themes",
        26 => "help",
        27 => "version",
        _ => "",
    }
}
pub fn short(i: i64) -> str {
    match i {
        1 => "n",
        2 => "p",
        4 => "A",
        11 => "S",
        14 => "l",
        16 => "H",
        17 => "r",
        20 => "d",
        22 => "s",
        24 => "L",
        26 => "h",
        27 => "V",
        _ => "",
    }
}
pub fn arg(i: i64) -> str {
    match i {
        0 => "FILE",
        3 => "LIST",
        5 => "MODE",
        6 => "WHEN",
        7 => "WHEN",
        8 => "WHEN",
        9 => "N",
        10 => "MODE",
        12 => "N",
        13 => "NAME",
        14 => "LANG",
        15 => "NAME",
        16 => "SPEC",
        17 => "SPEC",
        18 => "WHEN",
        19 => "CMD",
        21 => "N",
        23 => "N",
        _ => "",
    }
}
pub fn choices(i: i64) -> str {
    match i {
        5 => "unicode, caret",
        6 => "never, always, auto",
        7 => "auto, always, never",
        8 => "auto, always, never",
        10 => "auto, character, never",
        18 => "auto, always, never",
        _ => "",
    }
}
