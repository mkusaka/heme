use std.str
use std.io
use bash_fragments


pub fn long_name(id: i64) -> str {
    match id {
        0 => "threads",
        1 => "hidden",
        2 => "no-ignore",
        3 => "exclude",
        4 => "type",
        5 => "sort",
        6 => "files",
        7 => "json",
        8 => "compact",
        9 => "help",
        10 => "version",
        _ => ""
    }
}

pub fn short_name(id: i64) -> str {
    match id {
        0 => "j",
        1 => "H",
        3 => "e",
        4 => "t",
        9 => "h",
        10 => "V",
        _ => ""
    }
}

pub fn label(id: i64) -> str {
    match id {
        0 => "N",
        3 => "GLOB",
        4 => "LANG",
        5 => "KEY",
        _ => ""
    }
}

pub fn desc(id: i64) -> str {
    match id {
        0 => "workers (0 = auto, 1 = serial, max 32)",
        1 => "include hidden files and directories",
        2 => "do not read .gitignore, .ignore, .rgignore or global ignore",
        3 => "skip entries matching GLOB (repeatable)",
        4 => "count only matching languages or extensions (repeatable, comma-separated)",
        5 => "files|lines|code|comments|blanks|bytes|name (default: code)",
        6 => "show per-file breakdown under each language",
        7 => "emit compact deterministic JSON",
        8 => "tight table without divider rules",
        9 => "Print help",
        10 => "Print version",
        _ => ""
    }
}
pub fn options() {
    for i in 0..11 {
        let s = short_name(i)
        let v = label(i)
        var b = StringBuilder.new()
        if s != "" { b.push_str("  -"+s+", ") } else { b.push_str("      ") }
        b.push_str("--"+long_name(i))
        if v != "" { b.push_str(" <"+v+">") }
        while b.len() < 24 { b.push_byte(32) }
        b.push_str(desc(i))
        if i == 0 { b.push_str(" [default: 0]") }
        println(b.finish())
    }
}
fn fish_script() {
    for i in 0..11 {
        io.print("complete -c 'hloc' -n '__fish_use_subcommand' ")
        let s = short_name(i)
        let l = long_name(i)
        if i >= 9 { println("-s "+s+" -l "+l+" -f -d '"+desc(i)+"'"); continue }
        if s != "" { io.print("-s '"+s+"' ") }
        io.print("-l '"+l+"' ")
        let d = str.replace_all(desc(i),"'","\\'")
        if label(i) == "" { println("-f -d '"+d+"'") } else { println("-r -d '"+d+"' -F") }
    }
}
fn zsh_script() {
    println("_hloc_complete() {\n    _arguments -C \\")
    for i in 0..11 {
        let s = short_name(i)
        let l = long_name(i)
        let v = label(i)
        let d = "["+str.replace_all(str.replace_all(desc(i),":","\\:"),"'","'\\''")+"]"
        io.print("        '")
        if v != "" {
            let tail = d+":"+v+":_files'"
            if s != "" { io.print("*-"+s+"+"+tail+" '") }
            println("*--"+l+"="+tail+" \\")
        } else {
            if s != "" {
                let g = "(-"+s+" --"+l+")"
                io.print(g+"-"+s+d+"' '"+g)
            }
            println("--"+l+d+"' \\")
        }
    }
    println("        '*:PATH:_files'\n}\n_hloc_complete \"$@\"")
}
fn bash_script() {
    // Shell parameter references, not Grace values.
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let cand = "$"+"cand"
    println("_hloc_complete() {")
    io.print(bash_fragments.part7())
    println("    local seen_dd")
    io.print(bash_fragments.part8()); io.print(bash_fragments.part9()); io.print(bash_fragments.part11())
    println("            break\n        fi\n        case \"$path\" in\n            \"\")\n                case \"$w\" in")
    var words = StrVec.new()
    var longs = StrVec.new()
    var arms = StrVec.new()
    for i in 0..11 {
        let s = short_name(i)
        let sh = "'-"+s+"'"
        let l = "'--"+long_name(i)+"'"
        if s != "" { words.push(sh) }
        words.push(l)
        if label(i) == "" { continue }
        longs.push(l)
        println("                "+l+") skip=1; opt=\"$w\"; eq_ok=1; continue ;;")
        if s != "" {
            arms.push(l+"|"+sh)
            println("                "+sh+") skip=1; opt=\"$w\"; eq_ok=2; continue ;;")
        } else { arms.push(l) }
        println("                "+l+"=*) continue ;;")
    }
    println("                esac\n                ;;\n        esac\n        case \"$"+"{path:+$path }$w\" in\n        esac")
    io.print(bash_fragments.part13()); io.print(bash_fragments.part15())
    println("    case \"$path\" in\n        \"\")")
    println("        if (( skip == 0 )) && [[ \"$cur\" == --*=* ]]; then\n            case \"$"+"{cur%%=*}\" in")
    println("                "+longs.join("|")+") opt=\"$"+"{cur%%=*}\"; cur=\"$"+"{cur#*=}\"; skip=1")
    println("                    [[ \"$"+"{COMP_WORDBREAKS-=}\" != *=* ]] && eq_pfx=\"$opt=\" ;;\n            esac\n        fi")
    println("        if (( skip > 0 )); then\n        opt_done=0\n        case \"$opt\" in")
    for i in 0..arms.len() {
        println("        "+arms.get(i)+")\n            _hloc_complete_files -f \"$cur\"\n            opt_done=1\n            ;;")
    }
    println("        esac\n        if (( opt_done )); then")
    println("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
    println("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
    println("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
    println("            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
    println("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n            ;;\n    esac\n}")
    println("_hloc_complete_files() {")
    io.print(bash_fragments.part3()); io.print(bash_fragments.part4()); io.print(bash_fragments.part5())
    io.print(bash_fragments.part0()); io.print(bash_fragments.part1()); io.print(bash_fragments.part2()); io.print(bash_fragments.part6())
    println("if (( BASH_VERSINFO[0] >= 4 )); then")
    println("    complete -o default -F _hloc_complete 'hloc'\nelse\n    complete -o default -o filenames -F _hloc_complete 'hloc'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { println("#compdef hloc") }
    println("# "+shell+" completion for hloc -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
