use std.str
use std.io
use bash_fragments

fn long_name(i: i64) -> str {
    match i {
        0 => "query", 1 => "filter", 2 => "limit", 3 => "threads", 4 => "ignore-case",
        5 => "case-sensitive", 6 => "exact", 7 => "no-sort", 8 => "score", 9 => "highlight",
        10 => "color", 11 => "read0", 12 => "print0", 13 => "help", _ => "version"
    }
}
fn short_name(i: i64) -> str {
    match i { 0 => "f", 3 => "j", 4 => "i", 13 => "h", 14 => "V", _ => "" }
}
fn label(i: i64) -> str {
    match i { 0 => "Q", 1 => "Q", 2 => "N", 3 => "N", 10 => "WHEN", _ => "" }
}
fn desc(i: i64) -> str {
    match i {
        0 => "the query (default: the first free argument)",
        1 => "alias for --query",
        2 => "print at most N matches (default: every match)",
        3 => "maximum scoring workers for large inputs",
        4 => "compare without case",
        5 => "compare with case (also +i)",
        6 => "every plain term is a substring, not fuzzy (' flips one back)",
        7 => "keep input order instead of best first",
        8 => "prefix each line with its score and a tab",
        9 => "paint the matched bytes",
        10 => "paint the matched bytes (always or never)",
        11 => "candidates are NUL separated",
        12 => "terminate each match with NUL",
        13 => "Print help", _ => "Print version"
    }
}
pub fn options() {
    for i in 0..15 {
        let s = short_name(i)
        let v = label(i)
        var b = StringBuilder.new()
        if s != "" { b.push_str("  -"+s+", ") } else { b.push_str("      ") }
        b.push_str("--"+long_name(i))
        if v != "" { b.push_str(" <"+v+">") }
        while b.len() < 24 { b.push_byte(32) }
        b.push_str(desc(i))
        if i == 10 { b.push_str(" [default: never]") }
        println(b.finish())
    }
}
fn fish_script() {
    for i in 0..15 {
        io.print("complete -c 'hfzf' -n '__fish_use_subcommand' ")
        let s = short_name(i)
        let l = long_name(i)
        if i >= 13 { println("-s "+s+" -l "+l+" -f -d '"+desc(i)+"'"); continue }
        if s != "" { io.print("-s '"+s+"' ") }
        io.print("-l '"+l+"' ")
        let d = str.replace_all(desc(i),"'","\\'")
        if label(i) == "" { println("-f -d '"+d+"'") } else { println("-r -d '"+d+"' -F") }
    }
}
fn zsh_script() {
    println("_hfzf_complete() {\n    _arguments -C \\")
    for i in 0..15 {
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
    println("        '*:ARG:_files'\n}\n_hfzf_complete \"$@\"")
}
fn bash_script() {
    // Shell parameter references, not Grace values.
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let cand = "$"+"cand"
    println("_hfzf_complete() {")
    io.print(bash_fragments.part7())
    println("    local seen_dd")
    io.print(bash_fragments.part8()); io.print(bash_fragments.part9()); io.print(bash_fragments.part11())
    println("            break\n        fi\n        case \"$path\" in\n            \"\")\n                case \"$w\" in")
    var words = StrVec.new()
    var longs = StrVec.new()
    var arms = StrVec.new()
    for i in 0..15 {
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
        println("        "+arms.get(i)+")\n            _hfzf_complete_files -f \"$cur\"\n            opt_done=1\n            ;;")
    }
    println("        esac\n        if (( opt_done )); then")
    println("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
    println("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
    println("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
    println("            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
    println("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n            ;;\n    esac\n}")
    println("_hfzf_complete_files() {")
    io.print(bash_fragments.part3()); io.print(bash_fragments.part4()); io.print(bash_fragments.part5())
    io.print(bash_fragments.part0()); io.print(bash_fragments.part1()); io.print(bash_fragments.part2()); io.print(bash_fragments.part6())
    println("if (( BASH_VERSINFO[0] >= 4 )); then")
    println("    complete -o default -F _hfzf_complete 'hfzf'\nelse\n    complete -o default -o filenames -F _hfzf_complete 'hfzf'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { println("#compdef hfzf") }
    println("# "+shell+" completion for hfzf -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
