use std.str
use std.io
use bash_fragments
use spec
fn desc(i: i64) -> str {
    match i {
        0 => "Files to print; - reads standard input",
        1 => "Show line numbers and nothing else",
        2 => "Plain style; twice also disables paging",
        3 => "Comma-separated: auto, default, full, plain, numbers, changes, grid, header, header-filename, header-filesize, rule, snip; +name adds one, -name removes one",
        4 => "Show non-printable characters",
        5 => "Notation for non-printable characters (default: unicode)",
        6 => "When to color output (default: auto)",
        7 => "When to show decorations (default: auto)",
        8 => "When to strip ANSI sequences (default: auto)",
        9 => "Tab width (default: pass through, 4 with -A)",
        10 => "How to wrap long lines (default: auto)",
        11 => "Do not wrap long lines",
        12 => "Output width; +N or -N is relative to the terminal",
        13 => "Name shown in the header (repeatable)",
        14 => "Language for highlighting",
        15 => "Color theme",
        16 => "N, N:M or N:+K lines to highlight (repeatable)",
        17 => "N, N:M, :M, N: or N:+K lines to print (repeatable)",
        18 => "When to use the pager (default: auto)",
        19 => "Pager command",
        20 => "Only show lines with git changes",
        21 => "Lines of context around changes (default: 2)",
        22 => "Collapse repeated empty lines",
        23 => "Empty lines kept in a squeezed run (default: 1)",
        24 => "List known languages and exit",
        25 => "List known themes and exit",
        26 => "Print this help and exit",
        27 => "Print the version and exit",
        _ => "",
    }
}
fn fish_script() {
    for i in 1..28 {
        io.eprint("complete -c 'hbat' -n '__fish_use_subcommand' ")
        let s = spec.short(i)
        let l = spec.name(i)
        if s != "" { io.eprint("-s '"+s+"' ") }
        io.eprint("-l '"+l+"' ")
        let d = str.replace_all(desc(i),"'","\\'")
        if spec.arg(i) == "" { io.eprintln("-f -d '"+d+"'") } else if spec.choices(i)!="" {
            io.eprintln("-r -d '"+d+"' -f -a '"+str.replace_all(spec.choices(i),", "," ")+"'")
        } else { io.eprintln("-r -d '"+d+"' -F") }
    }
}
fn zsh_script() {
    io.eprintln("_hbat_complete() {\n    _arguments -C \\")
    for i in 1..28 {
        let s = spec.short(i)
        let l = spec.name(i)
        let v = spec.arg(i)
        let d = "["+str.replace_all(str.replace_all(desc(i),":","\\:"),"'","'\\''")+"]"
        io.eprint("        '")
        if v != "" {
            let kind=if spec.choices(i)=="" { "_files" } else { "("+str.replace_all(spec.choices(i),", "," ")+")" }
            let tail = d+":"+v+":"+kind+"'"
            if s != "" { io.eprint("*-"+s+"+"+tail+" '") }
            io.eprintln("*--"+l+"="+tail+" \\")
        } else {
            if s != "" {
                let g = if i==2 { "*" } else { "(-"+s+" --"+l+")" }
                io.eprint(g+"-"+s+d+"' '"+g)
            }
            io.eprintln("--"+l+d+"' \\")
        }
    }
    io.eprintln("        '*:FILE:_files'\n}\n_hbat_complete \"$@\"")
}
fn bash_script() {
    // Shell parameter references, not Grace values.
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let cand = "$"+"cand"
    io.eprintln("_hbat_complete() {")
    io.eprint(bash_fragments.part7())
    io.eprintln("    local seen_dd")
    io.eprint(bash_fragments.part8()); io.eprint(bash_fragments.part9()); io.eprint(bash_fragments.part11())
    io.eprintln("            break\n        fi\n        case \"$path\" in\n            \"\")\n                case \"$w\" in")
    var words = StrVec.new()
    var longs = StrVec.new()
    var arms = StrVec.new()
    var ids: Vec[i64]=Vec.new()
    for i in 1..28 {
        let s = spec.short(i)
        let sh = "'-"+s+"'"
        let l = "'--"+spec.name(i)+"'"
        if s != "" { words.push(sh) }
        words.push(l)
        if spec.arg(i) == "" { continue }
        longs.push(l); ids.push(i)
        io.eprintln("                "+l+") skip=1; opt=\"$w\"; eq_ok=1; continue ;;")
        if s != "" {
            arms.push(l+"|"+sh)
            io.eprintln("                "+sh+") skip=1; opt=\"$w\"; eq_ok=2; continue ;;")
        } else { arms.push(l) }
        io.eprintln("                "+l+"=*) continue ;;")
    }
    io.eprintln("                esac\n                ;;\n        esac\n        case \"$"+"{path:+$path }$w\" in\n        esac")
    io.eprint(bash_fragments.part13()); io.eprint(bash_fragments.part15())
    io.eprintln("    case \"$path\" in\n        \"\")")
    io.eprintln("        if (( skip == 0 )) && [[ \"$cur\" == --*=* ]]; then\n            case \"$"+"{cur%%=*}\" in")
    io.eprintln("                "+longs.join("|")+") opt=\"$"+"{cur%%=*}\"; cur=\"$"+"{cur#*=}\"; skip=1")
    io.eprintln("                    [[ \"$"+"{COMP_WORDBREAKS-=}\" != *=* ]] && eq_pfx=\"$opt=\" ;;\n            esac\n        fi")
    io.eprintln("        if (( skip > 0 )); then\n        opt_done=0\n        case \"$opt\" in")
    for i in 0..arms.len() {
        io.eprintln("        "+arms.get(i)+")")
        let ch=spec.choices(ids[i])
        if ch=="" { io.eprintln("            _hbat_complete_files -f \"$cur\"") } else {
            io.eprintln("            COMPREPLY=()\n            for cand in '"+str.replace_all(ch,", ","' '")+"'; do")
            io.eprintln("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done")
        }
        io.eprintln("            opt_done=1\n            ;;")
    }
    io.eprintln("        esac\n        if (( opt_done )); then")
    io.eprintln("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
    io.eprintln("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
    io.eprintln("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
    io.eprintln("            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
    io.eprintln("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n            ;;\n    esac\n}")
    io.eprintln("_hbat_complete_files() {")
    io.eprint(bash_fragments.part3()); io.eprint(bash_fragments.part4()); io.eprint(bash_fragments.part5())
    io.eprint(bash_fragments.part0()); io.eprint(bash_fragments.part1()); io.eprint(bash_fragments.part2()); io.eprint(bash_fragments.part6())
    io.eprintln("if (( BASH_VERSINFO[0] >= 4 )); then")
    io.eprintln("    complete -o default -F _hbat_complete 'hbat'\nelse\n    complete -o default -o filenames -F _hbat_complete 'hbat'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { io.eprintln("#compdef hbat") }
    io.eprintln("# "+shell+" completion for hbat -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
