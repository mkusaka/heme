#compdef hsd
# zsh completion for hsd -- keep in step with src/cli.rs
_hsd_complete() {
    _arguments -C \
        '(-F --fixed-strings)-F[]' '(-F --fixed-strings)--fixed-strings[]' \
        '(-p --preview)-p[]' '(-p --preview)--preview[]' \
        '*-n+[]:max_replacements:_files' '*--max-replacements=[]:max_replacements:_files' \
        '*-f+[]:flags:_files' '*--flags=[]:flags:_files' \
        '(-s --stdin)-s[]' '(-s --stdin)--stdin[]' \
        '--json[]' \
        '(-h --help)-h[Print help]' '(-h --help)--help[Print help]' \
        '(-V --version)-V[Print version]' '(-V --version)--version[Print version]' \
        '1:find:_files' \
        '2:repl:_files' \
        '*:files:_files'
}
_hsd_complete "$@"
