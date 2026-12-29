use std.str
use std.io
use bash_fragments

pub fn long_name(i: i64) -> str {
    match i { 0 => "fixed-strings", 1 => "preview", 2 => "max-replacements", 3 => "flags", 4 => "stdin", 5 => "json", 6 => "help", _ => "version" }
}
pub fn short_name(i: i64) -> str {
    match i { 0 => "F", 1 => "p", 2 => "n", 3 => "f", 6 => "h", 7 => "V", _ => "" }
}
fn label(i: i64) -> str { match i { 2 => "max_replacements", 3 => "flags", _ => "" } }
fn desc(i: i64) -> str { match i { 6 => "Print help", 7 => "Print version", _ => "" } }
fn fish_script() {
    for i in 0..8 {
        io.print("complete -c 'hsd' -n '__fish_use_subcommand' ")
        let s = short_name(i)
        let l = long_name(i)
        if i >= 6 { println("-s "+s+" -l "+l+" -f -d '"+desc(i)+"'"); continue }
        if s != "" { io.print("-s '"+s+"' ") }
        io.print("-l '"+l+"' ")
        let d = str.replace_all(desc(i),"'","\\'")
        if label(i) == "" { println("-f -d '"+d+"'") } else { println("-r -d '"+d+"' -F") }
    }
}
fn zsh_script() {
    println("_hsd_complete() {\n    _arguments -C \\")
    for i in 0..8 {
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
    println("        '1:find:_files' \\\n        '2:repl:_files' \\\n        '*:files:_files'\n}\n_hsd_complete \"$@\"")
}
fn bash_script() {
    // Shell parameter references, not Grace values.
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let cand = "$"+"cand"
    println("_hsd_complete() {")
    io.print(bash_fragments.part7())
    println("    local seen_dd")
    io.print(bash_fragments.part8()); io.print(bash_fragments.part9()); io.print(bash_fragments.part11())
    println("            break\n        fi\n        case \"$path\" in\n            \"\")\n                case \"$w\" in")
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
    println("                esac\n                ;;\n        esac\n        case \"$"+"{path:+$path }$w\" in\n        esac")
    io.print(bash_fragments.part13()); io.print(bash_fragments.part15())
    println("    case \"$path\" in\n        \"\")")
    println("        if (( skip == 0 )) && [[ \"$cur\" == --*=* ]]; then\n            case \"$"+"{cur%%=*}\" in")
    println("                "+longs.join("|")+") opt=\"$"+"{cur%%=*}\"; cur=\"$"+"{cur#*=}\"; skip=1")
    println("                    [[ \"$"+"{COMP_WORDBREAKS-=}\" != *=* ]] && eq_pfx=\"$opt=\" ;;\n            esac\n        fi")
    println("        if (( skip > 0 )); then\n        opt_done=0\n        case \"$opt\" in")
    for i in 0..arms.len() {
        println("        "+arms.get(i)+")\n            _hsd_complete_files -f \"$cur\"\n            opt_done=1\n            ;;")
    }
    println("        esac\n        if (( opt_done )); then")
    println("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
    println("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
    println("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
    println("            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
    println("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n            ;;\n    esac\n}")
    println("_hsd_complete_files() {")
    io.print(bash_fragments.part3()); io.print(bash_fragments.part4()); io.print(bash_fragments.part5())
    io.print(bash_fragments.part0()); io.print(bash_fragments.part1()); io.print(bash_fragments.part2()); io.print(bash_fragments.part6())
    println("if (( BASH_VERSINFO[0] >= 4 )); then")
    println("    complete -o default -F _hsd_complete 'hsd'\nelse\n    complete -o default -o filenames -F _hsd_complete 'hsd'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { println("#compdef hsd") }
    println("# "+shell+" completion for hsd -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
