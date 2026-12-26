# bash completion for hsd -- keep in step with src/cli.rs
_hsd_complete() {
    local cur prev path w cand skip opt seen_dd
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    path=""
    skip=0
    opt=""
    seen_dd=0
    for w in "${COMP_WORDS[@]:1:$((COMP_CWORD - 1))}"; do
        if (( skip > 0 )); then
            skip=$((skip - 1))
            (( skip == 0 )) && opt=""
            continue
        fi
        if [[ "$w" == "--" ]]; then
            seen_dd=1
            break
        fi
        case "$path" in
            "")
                case "$w" in
                '--max-replacements'|'-n') skip=1; opt="$w"; continue ;;
                '--flags'|'-f') skip=1; opt="$w"; continue ;;
                esac
                ;;
        esac
        case "${path:+$path }$w" in
        esac
    done
    if (( seen_dd )); then
        COMPREPLY=()
        return 0
    fi
    case "$path" in
        "")
        if (( skip > 0 )); then
        case "$opt" in
        '--max-replacements'|'-n')
            while IFS= read -r cand; do COMPREPLY+=( "$cand" ); done < <(compgen -f -- "$cur")
            return 0
            ;;
        '--flags'|'-f')
            while IFS= read -r cand; do COMPREPLY+=( "$cand" ); done < <(compgen -f -- "$cur")
            return 0
            ;;
        esac
        fi
            COMPREPLY=()
            for cand in '-F' '--fixed-strings' '-p' '--preview' '-n' '--max-replacements' '-f' '--flags' '-s' '--stdin' '--json' '-h' '--help' '-V' '--version'; do
                [[ "$cand" == "$cur"* ]] && COMPREPLY+=( "$cand" )
            done
            ;;
    esac
}
complete -o default -F _hsd_complete 'hsd'
