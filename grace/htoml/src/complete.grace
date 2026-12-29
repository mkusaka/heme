use std.io
use std.str
use spec
use bash_fragments
fn local_options(c: i64) -> StrVec {
    var v = spec.options(c)
    v.push("help")
    if c == 0 { v.push("version") }
    v
}
fn fish_script() {
    for c in 0..4 {
        var head = "complete -c 'htoml' -n '__fish_use_subcommand'"
        if c > 0 { head = "complete -c 'htoml' -n '__fish_seen_subcommand_from "+spec.command(c)+"'" }
        let opts = local_options(c)
        for i in 0..opts.len() {
            let s = opts.get(i)
            let sh = spec.short(s)
            var line = StringBuilder.new(); line.push_str(head)
            if s == "help" || s == "version" { line.push_str(" -s "+sh+" -l "+s) } else {
                if sh != "" { line.push_str(" -s '"+sh+"'") }
                line.push_str(" -l '"+s+"'")
            }
            let takes = spec.label(s) != ""
            if takes { line.push_str(" -r") } else { line.push_str(" -f") }
            line.push_str(" -d '"+spec.desc(c,s)+"'")
            if takes { line.push_str(" -F") }
            println(line.finish())
        }
        if c == 0 { for j in 1..4 { println(head+" -a '"+spec.command(j)+"' -f -d '"+spec.title(j)+"'") } }
    }
}
fn zsh_script() {
    let curcontext = "$"+"curcontext"
    let state = "$"+"state"
    let words = "$"+"words"
    println("_htoml_complete() {\n    local curcontext=\"$curcontext\" state line\n    local -a commands\n    commands=(")
    for i in 1..4 { println("        '"+spec.command(i)+":"+spec.title(i)+"'") }
    println("    )")
    for c in 0..4 {
        if c > 0 { println("_htoml_complete_"+str.from_i64(c+1)+"() {") }
        println("    _arguments -C \\")
        let opts = local_options(c)
        for i in 0..opts.len() {
            let s = opts.get(i)
            if s == "raw" { continue }
            let d = "["+str.replace_all(str.replace_all(str.replace_all(spec.desc(c,s),":","\\:"),"[","\\["),"]","\\]")+"]"
            let l = spec.label(s)
            var names = StrVec.new()
            if spec.short(s) != "" { names.push("-"+spec.short(s)) }
            names.push("--"+s)
            if s == "string" { names.push("--raw") }
            var args = StrVec.new()
            for j in 0..names.len() {
                let nm = names.get(j)
                if l != "" {
                    var sep = "="; if str.len(nm) == 2 { sep = "+" }
                    args.push("'*"+nm+sep+d+":"+l+":_files'")
                } else if names.len() > 1 { args.push("'("+names.join(" ")+")"+nm+d+"'") }
                else { args.push("'"+nm+d+"'") }
            }
            println("        "+args.join(" ")+" \\")
        }
        if c == 0 {
            println("        '1:command:->command' \\\n        '*::arg:->args'\n    case $state in\n        command)\n            _describe -t commands 'htoml command' commands\n            ;;\n        args)\n            case $words[1] in")
            for j in 1..4 { println("                '"+spec.command(j)+"')\n                    _htoml_complete_"+str.from_i64(j+1)+"\n                    ;;") }
            println("                *)\n                    _arguments '*:FILE:_files'\n                    ;;\n            esac\n            ;;\n    esac")
        } else if c == 1 { println("        '*:FILE:_files'") } else if c == 2 { println("        '*:ARG:_files'") } else { println("        '1:PATH:_files' \\\n        '2:FILE:_files'") }
        println("}")
    }
    println("_htoml_complete \"$@\"")
}
fn branch(c: i64) -> str {
    if c == 0 { return "\"\"" }
    "'"+spec.command(c)+"'"
}
fn bash_script() {
    let path = "$"+"path"
    let w = "$"+"w"
    let cur = "$"+"cur"
    let opt = "$"+"opt"
    let eq_pfx = "$"+"eq_pfx"
    let cand = "$"+"cand"
    println("_htoml_complete() {")
    io.print(bash_fragments.part7()); println("    local seen_dd")
    io.print(bash_fragments.part8()); io.print(bash_fragments.part9()); io.print(bash_fragments.part11())
    println("            break\n        fi\n        case \"$path\" in")
    for c in 0..4 {
        println("            "+branch(c)+")\n                case \"$w\" in")
        var opts = spec.options(c)
        if c > 0 { opts.push("toml") }
        for i in 0..opts.len() {
            let s = opts.get(i)
            if spec.label(s) == "" { continue }
            println("                '--"+s+"') skip=1; opt=\"$w\"; eq_ok=1; continue ;;")
            if spec.short(s) != "" { println("                '-"+spec.short(s)+"') skip=1; opt=\"$w\"; eq_ok=2; continue ;;") }
            println("                '--"+s+"'=*) continue ;;")
        }
        println("                esac\n                ;;")
    }
    println("        esac\n        case \"$"+"{path:+$path }$w\" in\n            'fmt'|'set'|'del') path=\"$"+"{path:+$path }$w\" ;;\n        esac")
    io.print(bash_fragments.part13()); io.print(bash_fragments.part15())
    println("    case \"$path\" in")
    for c in 0..4 {
        println("        "+branch(c)+")")
        var words = StrVec.new(); var longs = StrVec.new(); var arms = StrVec.new()
        var opts = spec.options(c)
        if c > 0 { opts.push("toml") }
        for i in 0..opts.len() {
            let s = opts.get(i)
            let sh = "'-"+spec.short(s)+"'"
            let l = "'--"+s+"'"
            if spec.short(s) != "" { words.push(sh) }
            if c == 0 || s != "toml" { words.push(l) }
            if spec.label(s) == "" { continue }
            longs.push(l)
            if spec.short(s) == "" { arms.push(l) } else { arms.push(l+"|"+sh) }
        }
        if c == 0 { for i in 1..4 { words.push(branch(i)) } }
        words.push("'-h' '--help'")
        if c == 0 { words.push("'-V' '--version'") }
        println("        if (( skip == 0 )) && [[ \"$cur\" == --*=* ]]; then\n            case \"$"+"{cur%%=*}\" in")
        println("                "+longs.join("|")+") opt=\"$"+"{cur%%=*}\"; cur=\"$"+"{cur#*=}\"; skip=1")
        println("                    [[ \"$"+"{COMP_WORDBREAKS-=}\" != *=* ]] && eq_pfx=\"$opt=\" ;;\n            esac\n        fi")
        println("        if (( skip > 0 )); then\n        opt_done=0\n        case \"$opt\" in")
        for i in 0..arms.len() { println("        "+arms.get(i)+")\n            _htoml_complete_files -f \"$cur\"\n            opt_done=1\n            ;;") }
        println("        esac\n        if (( opt_done )); then")
        println("            if [[ -n \"$eq_pfx\" && -n \"$"+"{COMPREPLY[@]+x}\" ]]; then")
        println("                for (( i = 0; i < $"+"{#COMPREPLY[@]}; i++ )); do")
        println("                    COMPREPLY[i]=\"$eq_pfx$"+"{COMPREPLY[i]}\"\n                done\n            fi\n            return 0\n        fi\n        fi")
        println("            COMPREPLY=()\n            for cand in "+words.join(" ")+"; do")
        println("                [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n            done\n            ;;")
    }
    println("    esac\n}\n_htoml_complete_files() {")
    io.print(bash_fragments.part3()); io.print(bash_fragments.part4()); io.print(bash_fragments.part5())
    io.print(bash_fragments.part0()); io.print(bash_fragments.part1()); io.print(bash_fragments.part2()); io.print(bash_fragments.part6())
    println("if (( BASH_VERSINFO[0] >= 4 )); then")
    println("    complete -o default -F _htoml_complete 'htoml'\nelse\n    complete -o default -o filenames -F _htoml_complete 'htoml'\nfi")
}
pub fn script(shell: str) {
    if shell == "zsh" { println("#compdef htoml") }
    println("# "+shell+" completion for htoml -- generated by std.cli; edit the spec, not this file.")
    if shell == "fish" { fish_script() } else if shell == "zsh" { zsh_script() } else { bash_script() }
}
