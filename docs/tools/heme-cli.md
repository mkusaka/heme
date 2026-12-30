# heme-cli

Command-line parsing as a library: Blood's `std/cli`, translated file by file with `blood2rs`. `hwc`, `hhash`, `hloc`, `hdiff`, `htoml` and `hfzf` use it.

## Files

Every function, type and constant has the name it has in Blood, in the case that Rust uses, and is in the file of the same name. Comments come from Blood.

| Blood (`std/cli`) | Heme | State |
|---|---|---|
| `lib.blood`, `spec.blood`, `scan.blood`, `hits.blood`, `matches.blood`, `parse.blood`, `error.blood`, `help.blood`, `complete.blood` | the `.rs` file of the same name; `lib.blood` is `interface.rs`, because `lib.rs` is the root of the crate | translated |
| `complete/bash.blood`, `fish.blood`, `zsh.blood` | `complete/*.rs` | translated |
| `internal/helpers.blood`, `internal/matches.blood` | `internal/*.rs` | translated |
| `testing/contract.blood` | `testing/contract.rs` | translated |
| `internal/derive.blood`, `plan.blood`, `emit.blood`, `decode.blood`, `derive_value.blood` | none | not needed: they run in Blood's compiler, see below |

### Derived commands

`@derive(cli.Command)` and `@derive(cli.Value)` write code while Blood compiles. The Blood compiler prints that code (`blood show --expanded`), and `blood2rs` translates it like any other source. It is in the crate of the tool that has the type, in `expanded/`. The head of each part repeats the definition it comes from.

This keeps the derivers as they are instead of a second version of them in Rust. The price: after a change to a command type the expansion has to be made again with the pinned Blood compiler.

## Differences in form

- A function that fails returns `Result`. One that fails in several ways returns `rt::OneOf2<..>` and the like, with the members sorted by name.
- `str` is `rt::Str`. A borrowed parameter is `&str`.
- The services `Stdio`, `Env`, `Fs` and `Process` are those of `heme-rt`. A test puts a layer in front of them, as in Blood.
- A type with a rule (`type Port = u16 where 1 <= self`) is an alias for the number and a function of the same name that checks the rule.

## Hand edits

They are applied after the translation, and the step stops if one does not fit.

| Where | Edit | Reason |
|---|---|---|
| `interface.rs`: `impl Value for Bytes` | The impl is on a new type, `BytesValue(pub Bytes)` | `Bytes` and `Vec<u8>` are one type in Rust. Blood has `Value` for both: `Bytes` is the text of the last argument, and `Vec<u8>` a list of numbers. No tool uses `Bytes` as an option |

| `tests/fish.rs` | Refer to `ROOT_CMD` in this crate | The runtime does not own the CLI command tree |

## Test map

Blood v0.0.28 has 425 tests here. The translator writes 367 of them.

| Blood test file | Tests | Translated | Left out |
|---|---|---|---|
| `cli_tests.blood` | 147 | 139 | 8 |
| `cli_f32_tests.blood` | 2 | 2 | |
| `spec_tests.blood` | 57 | 57 | |
| `parse_tests.blood` | 30 | 30 | |
| `help_tests.blood` | 24 | 24 | |
| `hits_tests.blood` | 3 | 3 | |
| `error_tests.blood` | 22 | 22 | |
| `complete_tests.blood` | 58 | 58 | |
| `complete/bash_tests.blood` | 3 | 3 | |
| `complete/fish_tests.blood` | 1 | 1 | |
| `derive_tests.blood` | 74 | 28 | 46 |
| `internal/internal_tests.blood` | 4 | 0 | 4 |

The tests left out build a `std.meta.Schema` by hand and pass it to `derive_command` or `derive_value`, and ask what the deriver refuses. The derivers are not in this crate. The names are under [Tests left out](#tests-left-out).

Three tests are translated in part, without the statements that do the same:

- "require: ArgOptions, duplicate-key and self-reference refusal, and option-group keys"
- "expand may target explicit long and short negate tokens"
- "derived cli.Value emits T.parse for public and private enums alongside the impl"

`expect_trap_msg` forks a child in Blood, since a trap ends the process. Here it catches the panic, and `requires_violation` means a failed `assert!`.

### Tests left out

58 tests. They call the derivers, or helpers of the derivers, that run while Blood compiles.
What a deriver writes for a type is checked by the other tests, on the code that Blood printed for that type.

`cli_tests.blood`:

- derive_command refuses invalid count, negatable, value_name, default, short, long, variant, and flattened attrs
- derive_command refuses non-string default AttrValue while preserving empty and absent defaults
- derive_command refuses illegal ArgRole, arity, and RawOperand combinations
- derive_command refuses an illegal alias on a field or an option name
- derive_command refuses two fields claiming the same long, short, or alias
- derive_command refuses a root variant alias and colliding subcommand aliases
- derive_command refuses --no-<name> collisions with negatable flags and aliases in either field order
- derive_command refuses same-field spelling collisions and explicit negate collisions in both orders

`derive_tests.blood`:

- a struct cannot derive a value
- a value variant with fields is refused
- two value spellings a reader cannot tell apart are refused
- a value spelling argv could not carry is refused
- a value trait member the deriver cannot write is refused, and so is a wrong arity
- a literal initializer and a disagreeing default are refused
- require, conflicts and expand name siblings, or are refused
- a flattened command's spellings are checked against its parent's
- an option-group field must name an initializer or an Option, and carries no spelling
- a Vec option group is refused until the matcher orders its arms
- two fields of one option group claim the same spelling and are refused
- an enum mixing flag arms and subcommands is refused
- a standalone option-group enum validates header keys on its variants and payload fields
- a standalone option-group enum still derives with non-header variant keys
- a `default` that disagrees with a boolean initializer is refused
- a count flag's initializer must be 0, since an absent count reads 0
- a subcommand variant's own options are gathered and their relations checked
- an option-group arm's short and long obey the same spelling rules as a flag's
- an option-group arm cannot take a negation another field owns, nor repeat its own long
- a `cli.Value` name is exactly one non-empty spelling
- a `cli.Value` name rejects leading or trailing whitespace
- a `cli.Value` alias cannot repeat a spelling inside its own variant
- empty-string default cannot bypass initializer conflict, boolean default, or multi-arity validation
- flag: true on a bool or Toggle field emits an actionable hint
- a `flag` variant refuses every disallowed `CommandAttrs` key and keeps allowed ones
- option-group fields refuse require/conflicts naming their own arms
- flattened command fields refuse require and conflicts attributes
- flattened command fields refuse header-only keys including after_help
- a command function's exclusive Option option group emits choice_scan and keeps None fallback
- entry for a command function failing another error uses a struct pattern for cli.Usage
- computed field initializer combined with default attribute is refused
- option-group flag variant rejects unsupported payload shapes
- option-group field refuses attributes outside require, conflicts and exclusive
- flattened structs sharing a field name with distinct spellings are refused
- non-boolean short_help attribute is refused
- header attribute rejects field-only keys and field rejects header-only keys
- derive_command refuses def_attrs on synthetic DefShape.Fn
- group_choices refuses def_attrs on non-derived option-group enums and non-header keys unconditionally
- command_schema uses list has no redundant entries
- plan_field refuses `delimiter` on count, negatable, and boolean flags
- enum variant with 20 computed-default fields derives in linear size
- a tuple variant refuses a field that would need a name
- a tuple arm of an option group takes one value
- unsuffixed negative literal defaults check i64 bounds and written agreement
- Option<bool> and Option<cli.Toggle> refuse positional and accept negatable
- derive_command refuses hidden on a root variant and non-boolean hidden on a variant

`internal/internal_tests.blood`:

- group_choices and choice_value refuse empty or non-enum option groups cleanly
- plan_field refuses env on multi-arity options
- typed pair options infer arity 2 and decode without explicit arity
- plan_field rejects unreadable defaults for built-in value types

## Earlier verification (Blood v0.0.25)

All 351 translated tests pass on Linux x86-64, Linux ARM64 and macOS ARM64.
