use std.str
use std.io
use bash_fragments

pub fn long_name(i: i64) -> str {
    match i { 0 => "commonmark", 1 => "gfm", 2 => "html", 3 => "ansi", 4 => "unsafe-html", 5 => "width", 6 => "version", _ => "help" }
}
fn short_name(i: i64) -> str { match i { 6 => "V", 7 => "h", _ => "" } }
fn label(i: i64) -> str { if i == 5 { "N" } else { "" } }
fn desc(i: i64) -> str {
    match i {
        0 => "CommonMark 0.31.2 (HTML unless --ansi)",
        1 => "GitHub Flavored Markdown (HTML unless --ansi)",
        2 => "Write semantic HTML5",
        3 => "Write ANSI for a terminal (the default)",
        4 => "Trust raw HTML, and all URL schemes with --commonmark or --gfm",
        5 => "Wrap ANSI at N columns (default 80)",
        6 => "Print the version", _ => "Print help"
    }
}
pub fn options() {
    for i in 0..8 {
        let s = short_name(i)
        let v = label(i)
        var b = StringBuilder.new()
        if s != "" { b.push_str("  -"+s+", ") } else { b.push_str("      ") }
        b.push_str("--"+long_name(i))
        if v != "" { b.push_str(" <"+v+">") }
        while b.len() < 21 { b.push_byte(32) }
        b.push_str(desc(i))
        println(b.finish())
    }
}
fn fish_script() {
    for i in 0..8 {
        io.print("complete -c 'hmd' -n '__fish_use_subcommand' ")
        let s = short_name(i)
        let l = long_name(i)
        if i >= 7 { println("-s "+s+" -l "+l+" -f -d '"+desc(i)+"'"); continue }
        if s != "" { io.print("-s '"+s+"' ") }
        io.print("-l '"+l+"' ")
        let d = str.replace_all(desc(i),"'","\\'")
        if label(i) == "" { println("-f -d '"+d+"'") } else { println("-r -d '"+d+"' -f") }
    }
}
fn zsh_script() {
    println("_hmd_complete() {\n    _arguments -C \\")
    for i in 0..8 {
        let s = short_name(i)
        let l = long_name(i)
        let v = label(i)
        let d = "["+str.replace_all(str.replace_all(desc(i),":","\\:"),"'","'\\''")+"]"
        io.print("        '")
        if v != "" {
            let tail = d+":"+v+":'"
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
    println("        '1:file:_files'\n}\n_hmd_complete \"$@\"")
}
fn bash_script() {
    // Shell parameter references, not Grace values.
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let pos = "$"+"pos"
    let cand = "$"+"cand"
    println("_hmd_complete() {")
    io.print(bash_fragments.part7())
    println("    local seen_dd pos prev_path")
    io.print(bash_fragments.part8()); println("    pos=0"); io.print(bash_fragments.part9()); io.print(bash_fragments.part10()); io.print(bash_fragments.part11())
    println("            continue\n        fi\n        case \"$path\" in\n            \"\")\n                case \"$w\" in")
    var words = StrVec.new()
    var longs = StrVec.new()
    var arms = StrVec.new()
    for i in 0..8 {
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
    println("                esac\n                ;;\n        esac\n        prev_path=\"$path\"\n        case \"$"+"{path:+$path }$w\" in\n        esac")
    io.print(bash_fragments.part12()); io.print(bash_fragments.part13()); io.print(bash_fragments.part14())
    println("    case \"$path\" in\n        \"\")")
    println("        if (( !seen_dd && skip == 0 )) && [[ \"$cur\" == --*=* ]]; then\n            case \"$"+"{cur%%=*}\" in")
    println("                "+longs.join("|")+") opt=\"$"+"{cur%%=*}\"; cur=\"$"+"{cur#*=}\"; skip=1")
    println("                    [[ \"$"+"{COMP_WORDBREAKS-=}\" != *=* ]] && eq_pfx=\"$opt=\" ;;\n            esac\n        fi")
    println("        if (( !seen_dd && skip > 0 )); then\n        opt_done=0\n        case \"$opt\" in")
    for i in 0..arms.len() {
        println("        "+arms.get(i)+")\n            COMPREPLY=()\n            opt_done=1\n            ;;")
    }
    println("        esac\n        if (( opt_done )); then")
    println("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
    println("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
    println("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
    println("        if (( !seen_dd )); then\n            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
    println("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n        fi\n        if (( seen_dd )) || [[ \"$cur\" != -* ]]; then\n            case \"$pos\" in\n                0)\n                    _hmd_complete_files -f \"$cur\"\n                    ;;\n            esac\n        fi\n            ;;\n    esac\n}")
    println("_hmd_complete_files() {")
    io.print(bash_fragments.part3()); io.print(bash_fragments.part4()); io.print(bash_fragments.part5())
    io.print(bash_fragments.part0()); io.print(bash_fragments.part1()); io.print(bash_fragments.part2()); io.print(bash_fragments.part6())
    println("if (( BASH_VERSINFO[0] >= 4 )); then")
    println("    complete -F _hmd_complete 'hmd'\nelse\n    complete -o filenames -F _hmd_complete 'hmd'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { println("#compdef hmd") }
    println("# "+shell+" completion for hmd -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
