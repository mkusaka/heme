# fish completion for hsd -- keep in step with src/cli.rs
complete -c 'hsd' -n '__fish_use_subcommand' -s 'F' -l 'fixed-strings' -f -d ''
complete -c 'hsd' -n '__fish_use_subcommand' -s 'p' -l 'preview' -f -d ''
complete -c 'hsd' -n '__fish_use_subcommand' -s 'n' -l 'max-replacements' -r -d '' -F
complete -c 'hsd' -n '__fish_use_subcommand' -s 'f' -l 'flags' -r -d '' -F
complete -c 'hsd' -n '__fish_use_subcommand' -s 's' -l 'stdin' -f -d ''
complete -c 'hsd' -n '__fish_use_subcommand' -l 'json' -f -d ''
complete -c 'hsd' -n '__fish_use_subcommand' -s h -l help -f -d 'Print help'
complete -c 'hsd' -n '__fish_use_subcommand' -s V -l version -f -d 'Print version'
