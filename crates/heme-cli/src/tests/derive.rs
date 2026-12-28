//! `std/cli/derive_tests.blood`.
#[allow(unused_imports)]
use crate::tests_expanded_derive::*;
use crate::*;

// ── `@derive(cli.Value)` ─────────────────────────────────────────────────────────────────────
/// Local fixture trait carrying all four members `cli.internal.derive_value` can emit (`kind`, `read`,
/// `parse`, and `choices`); `cli.Value` itself declares `kind`, `read`, and `choices`.
pub trait ValueOfDeriveTests: Sized {
    fn kind() -> Kind;
    fn read(texts: Vec<Str>) -> Result<Self, ValueError>;
    fn parse(text: &str) -> Result<Self, ValueError>;
    fn choices() -> Vec<Str>;
}

/// Acronym-aware kebab names, `name`, `alias`, `case_insensitive` and `hidden` all at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Auto,
    Never,
    Utf8,
    Utf16Le,
    Latin1,
    Internal,
}
rt::shown_piece!(Encoding);
impl std::fmt::Display for Encoding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Encoding::Auto => f.write_str("Encoding.Auto"),
            Encoding::Never => f.write_str("Encoding.Never"),
            Encoding::Utf8 => f.write_str("Encoding.Utf8"),
            Encoding::Utf16Le => f.write_str("Encoding.Utf16Le"),
            Encoding::Latin1 => f.write_str("Encoding.Latin1"),
            Encoding::Internal => f.write_str("Encoding.Internal"),
        }
    }
}

#[test]
fn a_derived_value_reads_every_spelling_folds_case_where_asked_and_lists_only_visible_names() {
    rt::testing::check(|| {
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::kind(),
            Kind::One
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("auto")?,
            Encoding::Auto
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("AUTO")?,
            Encoding::Auto
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("Never")?,
            Encoding::Never
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("utf8")?,
            Encoding::Utf8
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("UTF-8")?,
            Encoding::Utf8
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("utf16le")?,
            Encoding::Utf16Le
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("iso-8859-1")?,
            Encoding::Latin1
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("l1")?,
            Encoding::Latin1
        ));
        // A hidden variant is still read; it is only never advertised.
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::parse("internal")?,
            Encoding::Internal
        ));
        assert!(
            <Encoding as ValueOfDeriveTests>::choices()
                == vec![
                    Str::lit("auto"),
                    Str::lit("never"),
                    Str::lit("utf-8"),
                    Str::lit("utf-16le"),
                    Str::lit("latin1")
                ]
        );
        Ok(())
    });
}

#[test]
fn a_derived_value_takes_the_last_text_given_so_a_last_wins_option_keeps_its_second() {
    rt::testing::check(|| {
        let first: Vec<Str> = vec![Str::lit("latin-1")];
        let second: Vec<Str> = vec![Str::lit("latin-1"), Str::lit("utf-8")];
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::read(first)?,
            Encoding::Latin1
        ));
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::read(second)?,
            Encoding::Utf8
        ));
        Ok(())
    });
}

#[test]
fn a_derived_value_names_what_a_reader_could_have_typed_instead() {
    rt::testing::check(|| {
        let message: Str = match 'try_1: {
            let _ = match <Encoding as ValueOfDeriveTests>::parse("nope") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*message, "one of: auto, never, utf-8, utf-16le, latin1");
        let empty: Str = match 'try_2: {
            let _ = match <Encoding as ValueOfDeriveTests>::read(Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { text, .. }) => text.clone(),
        };
        assert_eq!(&*empty, "");
        Ok(())
    });
}

#[test]
fn a_derived_value_is_one_argument_of_a_derived_command() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("encoding"),
            <Encoding as ValueOfDeriveTests>::kind(),
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let m: Matches = matches(s, &vec![Str::lit("-e"), Str::lit("UTf-8")])?;
        assert!(matches!(
            <Encoding as ValueOfDeriveTests>::read(texts(&m, ROOT_CMD, "encoding"))?,
            Encoding::Utf8
        ));
        Ok(())
    });
}

// ── `cli.internal.derive_command`: initializers, docs, relations and option groups ──────────────────
pub(crate) fn words(line: &str) -> Vec<Str> {
    rt::text::split_whitespace(line)
}

pub(crate) fn parsed<T: Command>(line: &str) -> Result<T, Usage> {
    parse::<T>(&words(line))
}

/// The sentence `line` is refused with: a rendered error drops its `error: ` opening and the
/// block after its blank line, which the renderer owns.
pub(crate) fn said<T: Command>(line: &str) -> Str {
    match 'try_3: {
        let _ = match parse::<T>(&words(line)) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => {
            let body: Str = if message.starts_with("error: ") {
                Str::from(&message[7..message.len()])
            } else {
                message.clone()
            };
            let parts: Pair = rt::text::split_once(&body, "\n\n").unwrap_or_else(|_| Pair {
                before: body.clone(),
                after: Str::new(),
            });
            parts.before
        }
    }
}

/// A field's own initializer is its default, and its doc comment (or `help:`) is its help.
#[derive(Clone, Debug)]
pub struct Defaults {
    pub count: u64,
    pub limit: u64,
    pub verbose: bool,
    pub tag: Option<Str>,
}

#[test]
fn a_field_s_initializer_is_its_default_and_its_help_line_comes_from_the_help_key() {
    rt::testing::check(|| {
        let bare: Defaults = parsed::<Defaults>("")?;
        assert!(bare.count == 3 && !bare.verbose && matches!(bare.tag, None) && bare.limit == 9);
        let given: Defaults = parsed::<Defaults>("-n 7 -v")?;
        assert!(given.count == 7 && given.verbose);
        let h: Str = help(&describe::<Defaults>("d"), ROOT_CMD, HelpLevel::Long);
        assert!(
            h.contains("-n, --count <COUNT>")
                && h.contains("How many to print.")
                && h.contains("[default: 3]")
        );
        assert!(h.contains("--limit <LIMIT>") && h.contains("[default: 9]"));
        assert!(h.contains("Tag to add"));
        Ok(())
    });
}

/// Header override test struct doc.
/// Second line ignored by the header fallback.
#[derive(Clone, Debug)]
pub struct HeaderOverrideStruct {
    pub verbose: bool,
}

/// Header override test enum doc.
#[derive(Clone, Debug)]
pub enum HeaderOverrideEnum {
    Run,
}

/// Fallback struct documentation line.
/// More detail than the header shows.
#[derive(Clone, Debug)]
pub struct HeaderFallbackStruct {
    pub verbose: bool,
}

/// Fallback enum documentation line.
/// More detail than the header shows.
#[derive(Clone, Debug)]
pub enum HeaderFallbackEnum {
    Run,
}

/// Option-group doc line.
#[derive(Clone, Debug)]
pub enum HeaderFallbackGroup {
    On,
    Off,
}

/// Version header test.
#[derive(Clone, Debug)]
pub struct HeaderVersionCli {
    pub verbose: bool,
}

#[test]
fn header_attribute_overrides_name_about_version_and_after_help_on_struct_and_enum() {
    rt::testing::check(|| {
        let hs: Header = <HeaderOverrideStruct as Command>::header();
        assert!(hs.name == "custom-tool" && hs.about == "Overridden about");
        assert!(hs.version == "1.2.3" && hs.after_help == "Extra footer");
        let he: Header = <HeaderOverrideEnum as Command>::header();
        assert!(he.name == "custom-enum" && he.about == "Enum about override");
        assert!(he.version == "4.5.6" && he.after_help == "Enum footer");
        let ss: Spec = describe::<HeaderOverrideStruct>("");
        assert!(ss.cmds[0].name == "custom-tool" && ss.version == "1.2.3");
        let sh: Str = help(&ss, ROOT_CMD, HelpLevel::Long);
        assert!(sh.contains("Overridden about") && sh.contains("Extra footer"));
        let es: Spec = describe::<HeaderOverrideEnum>("");
        assert!(es.cmds[0].name == "custom-enum" && es.version == "4.5.6");
        let eh: Str = help(&es, ROOT_CMD, HelpLevel::Long);
        assert!(eh.contains("Enum about override") && eh.contains("Enum footer"));
        Ok(())
    });
}

#[test]
fn header_attribute_falls_back_to_kebab_name_and_doc_comment_when_omitted() {
    rt::testing::check(|| {
        let hs: Header = <HeaderFallbackStruct as Command>::header();
        assert_eq!(&*hs.name, "header-fallback-struct");
        assert_eq!(&*hs.about, "Fallback struct documentation line.");
        assert!(hs.version == "" && hs.after_help == "");
        let he: Header = <HeaderFallbackEnum as Command>::header();
        assert_eq!(&*he.name, "header-fallback-enum");
        assert_eq!(&*he.about, "Fallback enum documentation line.");
        assert!(he.version == "" && he.after_help == "");
        let hg: Header = <HeaderFallbackGroup as Command>::header();
        assert!(hg.name == "header-fallback-group" && hg.about == "");
        Ok(())
    });
}

#[test]
fn header_attribute_version_is_honored_by_describe() {
    rt::testing::check(|| {
        let s: Spec = describe::<HeaderVersionCli>("");
        assert_eq!(&*s.version, "9.9.9");
        let u: Usage = match 'try_4: {
            let _ = match parse_spec::<HeaderVersionCli>(s.clone(), &[Str::lit("--version")]) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have short-circuited")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(u.code == 0 && u.message == "9.9.9\n");
        Ok(())
    });
}

pub(crate) fn version_bytes() -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(9);
    rt::push_bytes(&mut b, b"--version");
    b
}

#[test]
fn header_version_is_shown_through_parse_parse_bytes_and_try_parse_env_as_and_an_explicit_version_overrides_it()
 {
    rt::testing::check(|| {
        let from_parse: Usage = match 'try_5: {
            let _ = match parse::<HeaderVersionCli>(&vec![Str::lit("--version")]) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have short-circuited")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(from_parse.code == 0 && from_parse.message == "9.9.9\n");
        let from_bytes: Usage = match 'try_6: {
            let _ = match parse_bytes::<HeaderVersionCli>(&[version_bytes()]) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have short-circuited")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(from_bytes.code == 0 && from_bytes.message == "9.9.9\n");
        {
            let _layer_8 = rt::sys::env::Test::provide();

            rt::sys::env::Test::push_arg("--version");
            let from_env: Usage = match 'try_7: {
                let _ = match try_parse_env_as::<HeaderVersionCli>("tool", "") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(refuse(Str::lit("the parse should have short-circuited")))
            } {
                Ok(v) => v,
                Err(u) => u,
            };
            assert!(from_env.code == 0 && from_env.message == "9.9.9\n");
        }
        let override_: Usage = match 'try_9: {
            let _ = match parse_versioned::<HeaderVersionCli>(
                "tool",
                "7.7.7",
                &vec![Str::lit("--version")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have short-circuited")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(override_.code == 0 && override_.message == "7.7.7\n");
        let kept: Usage = match 'try_10: {
            let _ =
                match parse_versioned::<HeaderVersionCli>("tool", "", &vec![Str::lit("--version")])
                {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
            Ok(refuse(Str::lit("the parse should have short-circuited")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(kept.code == 0 && kept.message == "9.9.9\n");
        let absent: Usage = match 'try_11: {
            let _ = match parse_versioned::<HeaderFallbackStruct>(
                "tool",
                "",
                &vec![Str::lit("--version")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have refused --version")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert_eq!(absent.code, 2);
        assert_eq!(
            &*absent.message,
            "error: unexpected argument '--version' found\n\nUsage: tool [OPTIONS]\n\nFor more information, try '--help'.\n"
        );
        Ok(())
    });
}

/// An option-group enum: each variant is one flag on the parent command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMode {
    Insensitive,
    Sensitive,
    Smart,
}
rt::shown_piece!(CaseMode);
impl std::fmt::Display for CaseMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaseMode::Insensitive => f.write_str("CaseMode.Insensitive"),
            CaseMode::Sensitive => f.write_str("CaseMode.Sensitive"),
            CaseMode::Smart => f.write_str("CaseMode.Smart"),
        }
    }
}

/// One variant takes a value; one does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engine {
    Regex(Str),
    Literal,
}
rt::shown_piece!(Engine);
impl std::fmt::Display for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Engine::Regex(v0) => write!(f, "Engine.Regex {{ kind: {} }}", v0),
            Engine::Literal => f.write_str("Engine.Literal"),
        }
    }
}

/// The last arm hit wins, and an untouched group keeps its declared initializer.
#[derive(Clone, Copy, Debug)]
pub struct CaseCli {
    pub mode: CaseMode,
}

/// An untouched `Option<T>` group is `.None`; a hit fills it.
#[derive(Clone, Copy, Debug)]
pub struct OnlyCli {
    pub mode: Option<CaseMode>,
}

/// A second hit on an exclusive group is a conflict.
#[derive(Clone, Copy, Debug)]
pub struct LinkCli {
    pub link: Option<CaseMode>,
}

#[derive(Clone, Debug)]
pub struct EngineCli {
    pub quiet: bool,
    pub engine: Engine,
}

#[test]
fn an_option_group_decodes_the_last_arm_hit_and_keeps_its_initializer() {
    rt::testing::check(|| {
        let bare: CaseCli = parsed::<CaseCli>("")?;
        assert!(matches!(bare.mode, CaseMode::Sensitive));
        let one: CaseCli = parsed::<CaseCli>("-i")?;
        assert!(matches!(one.mode, CaseMode::Insensitive));
        let last: CaseCli = parsed::<CaseCli>("-i -s")?;
        assert!(matches!(last.mode, CaseMode::Sensitive));
        let smart: CaseCli = parsed::<CaseCli>("--smart")?;
        assert!(matches!(smart.mode, CaseMode::Smart));
        let swapped: CaseCli = parsed::<CaseCli>("-S -i")?;
        assert!(matches!(swapped.mode, CaseMode::Insensitive));
        Ok(())
    });
}

#[test]
fn an_option_group_is_none_until_an_arm_is_hit() {
    rt::testing::check(|| {
        let bare: OnlyCli = parsed::<OnlyCli>("")?;
        assert!(matches!(bare.mode, None));
        let held: OnlyCli = parsed::<OnlyCli>("-i")?;
        assert!(matches!(held.mode, Some(value) if matches!(value, CaseMode::Insensitive)));
        Ok(())
    });
}

#[test]
fn an_exclusive_option_group_refuses_a_second_arm_and_one_hit_is_fine() {
    rt::testing::check(|| {
        let bare: LinkCli = parsed::<LinkCli>("")?;
        assert!(matches!(bare.link, None));
        let once: LinkCli = parsed::<LinkCli>("-i")?;
        assert!(matches!(once.link, Some(value) if matches!(value, CaseMode::Insensitive)));
        let msg: Str = said::<LinkCli>("-i -s");
        assert!(msg.contains("the argument '--insensitive' cannot be used with '--sensitive'"));
        let twice: Str = said::<LinkCli>("-i -i");
        assert_eq!(&*twice, "only one arm of an option group may be used");
        Ok(())
    });
}

#[test]
fn an_option_group_variant_takes_its_payload() {
    rt::testing::check(|| {
        let re: EngineCli = parsed::<EngineCli>("--engine pcre")?;
        assert!(matches!(&re.engine, Engine::Regex(kind) if kind == "pcre"));
        let lit: EngineCli = parsed::<EngineCli>("-f")?;
        assert!(matches!(lit.engine, Engine::Literal));
        assert!(said::<EngineCli>("--engine").contains("a value is required"));
        Ok(())
    });
}

#[test]
fn help_lists_an_option_group_s_arms_with_their_own_help() {
    rt::testing::check(|| {
        let h: Str = help(&describe::<CaseCli>("c"), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("-i, --insensitive") && h.contains("Ignore case"));
        assert!(h.contains("-s, --sensitive") && h.contains("Match case"));
        assert!(h.contains("-S, --smart") && h.contains("Smart case"));
        let e: Str = help(&describe::<EngineCli>("e"), ROOT_CMD, HelpLevel::Long);
        assert!(e.contains("--engine <RE>") && e.contains("-f, --literal"));
        Ok(())
    });
}

/// `require`, `conflicts` and `expand` all name siblings the matcher already knows.
#[derive(Clone, Copy, Debug)]
pub struct RelCli {
    pub alpha: bool,
    pub beta: bool,
    pub gamma: bool,
    pub pretty: bool,
}

#[test]
fn require_conflicts_and_expand_read_as_argv_shortcuts() {
    rt::testing::check(|| {
        let ok: RelCli = parsed::<RelCli>("-a -b")?;
        assert!(ok.alpha && ok.beta);
        assert_eq!(
            &*said::<RelCli>("-a"),
            "the argument '--alpha' requires '--beta'"
        );
        assert_eq!(
            &*said::<RelCli>("-c -b"),
            "the argument '--gamma' cannot be used with '--beta'"
        );
        let expanded: RelCli = parsed::<RelCli>("-p")?;
        assert!(expanded.pretty && expanded.beta && !expanded.alpha);
        Ok(())
    });
}

// ── R2: `Field.default` SSOT, subcommand gathers, `cli.Value` names, group spellings ──────────
/// A flag's `= true` and a value type's computed `= .Auto` are both defaults: an empty argv keeps
/// them, and neither becomes a missing required argument.
#[derive(Clone, Copy, Debug)]
pub struct ColorCli {
    pub color: bool,
    pub paint: ColorMode,
}

#[test]
fn a_bool_true_flag_and_a_computed_auto_value_keep_their_initializers_on_an_empty_argv() {
    rt::testing::check(|| {
        let bare: ColorCli = parsed::<ColorCli>("")?;
        assert!(bare.color && matches!(bare.paint, ColorMode::Auto));
        let given: ColorCli = parsed::<ColorCli>("--paint never")?;
        assert!(given.color && matches!(given.paint, ColorMode::Never));
        // A computed initializer is not a required argument: usage names no `--paint` ahead of it.
        assert_eq!(
            &*usage(&describe::<ColorCli>("c"), ROOT_CMD),
            "Usage: c [OPTIONS]"
        );
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub(crate) struct EmptyDefaultAttr {
    pub out: Str,
}

#[derive(Clone, Debug)]
pub(crate) struct EmptyDefaultInit {
    pub out: Str,
}

#[derive(Clone, Debug)]
pub(crate) struct RequiredOut {
    pub out: Str,
}

#[test]
fn empty_string_defaults_work_via_both_attr_and_initializer_while_omitted_required_options_still_exit_2()
 {
    rt::testing::check(|| {
        let a0: EmptyDefaultAttr = parse_versioned::<EmptyDefaultAttr>("tool", "", &Vec::new())?;
        assert_eq!(&*a0.out, "");
        let a1: EmptyDefaultAttr = parse_versioned::<EmptyDefaultAttr>(
            "tool",
            "",
            &vec![Str::lit("--out"), Str::lit("report.txt")],
        )?;
        assert_eq!(&*a1.out, "report.txt");
        let b0: EmptyDefaultInit = parse_versioned::<EmptyDefaultInit>("tool", "", &Vec::new())?;
        assert_eq!(&*b0.out, "");
        let b1: EmptyDefaultInit = parse_versioned::<EmptyDefaultInit>(
            "tool",
            "",
            &vec![Str::lit("-o"), Str::lit("out.log")],
        )?;
        assert_eq!(&*b1.out, "out.log");
        let req_code: u8 = match 'try_12: {
            let _ = match parse_versioned::<RequiredOut>("tool", "", &Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(req_code, 2);
        let ha: Str = help(
            &with_wrap(describe::<EmptyDefaultAttr>("tool"), 80),
            ROOT_CMD,
            HelpLevel::Long,
        );
        let hb: Str = help(
            &with_wrap(describe::<EmptyDefaultInit>("tool"), 80),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert!(ha.contains("[default: \"\"]"));
        assert!(hb.contains("[default: \"\"]"));
        Ok(())
    });
}

#[test]
fn require_argoptions_duplicate_key_and_self_reference_refusal_and_option_group_keys() {
    rt::testing::check(|| {
        let default_opts: ArgOptions = ArgOptions {
            default_missing: Str::new(),
            delimiter: Str::new(),
            negate: Vec::new(),
            expand: Vec::new(),
            allow_hyphen_values: false,
            allow_non_letter_hyphens: false,
            trailing_var_arg: false,
            prescan: false,
            early_exit: false,
            require: Vec::new(),
            conflicts: Vec::new(),
            env: Str::new(),
            raw_bytes: false,
            raw_pair_value: false,
        };
        assert!(default_opts.require.is_empty());
        let opts_req: ArgOptions = ArgOptions {
            require: vec![Str::lit("b")],
            default_missing: Str::new(),
            delimiter: Str::new(),
            negate: Vec::new(),
            expand: Vec::new(),
            allow_hyphen_values: false,
            allow_non_letter_hyphens: false,
            trailing_var_arg: false,
            prescan: false,
            early_exit: false,
            conflicts: Vec::new(),
            env: Str::new(),
            raw_bytes: false,
            raw_pair_value: false,
        };
        assert!(opts_req.require.len() == 1 && opts_req.require[0] == "b");
        Ok(())
    });
}

/// Option-group fields forward `require` and `conflicts` onto every emitted arm.
#[derive(Clone, Debug)]
pub struct GroupRelCli {
    pub token: Option<Str>,
    pub quiet: bool,
    pub mode: Option<CaseMode>,
    pub engine: Engine,
}

#[test]
fn option_group_require_and_conflicts_are_enforced_on_every_arm_at_runtime() {
    rt::testing::check(|| {
        let bare: GroupRelCli = parse_spec::<GroupRelCli>(describe::<GroupRelCli>("gr"), &[])?;
        assert!(
            matches!(bare.mode, None)
                && matches!(bare.engine, Engine::Literal)
                && matches!(bare.token, None)
                && !bare.quiet
        );
        let quiet_only: GroupRelCli =
            parse_spec::<GroupRelCli>(describe::<GroupRelCli>("gr"), &[Str::lit("--quiet")])?;
        assert!(quiet_only.quiet && matches!(quiet_only.mode, None));
        let ok_mode: GroupRelCli = parse_spec::<GroupRelCli>(
            describe::<GroupRelCli>("gr"),
            &[
                Str::lit("--insensitive"),
                Str::lit("--token"),
                Str::lit("abc"),
            ],
        )?;
        assert!(matches!(ok_mode.mode, Some(m) if matches!(m, CaseMode::Insensitive)));
        assert!(matches!(&ok_mode.token, Some(tok) if tok == "abc"));
        let ok_engine: GroupRelCli = parse_spec::<GroupRelCli>(
            describe::<GroupRelCli>("gr"),
            &[
                Str::lit("--engine"),
                Str::lit("pcre"),
                Str::lit("--token"),
                Str::lit("abc"),
            ],
        )?;
        assert!(matches!(&ok_engine.engine, Engine::Regex(kind) if kind == "pcre"));
        let miss_i: Usage = match 'try_13: {
            let _ = match parse_spec::<GroupRelCli>(
                describe::<GroupRelCli>("gr"),
                &[Str::lit("--insensitive")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(refuse(Str::lit("expected missing dependency")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            miss_i.code == 2
                && matches!(
                    miss_i.kind,
                    UsageKind::Error(ParseError::MissingDependency { .. })
                )
        );
        let miss_s: Usage = match 'try_14: {
            let _ = match parse_spec::<GroupRelCli>(
                describe::<GroupRelCli>("gr"),
                &[Str::lit("--sensitive")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(refuse(Str::lit("expected missing dependency")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            miss_s.code == 2
                && matches!(
                    miss_s.kind,
                    UsageKind::Error(ParseError::MissingDependency { .. })
                )
        );
        let miss_eng: Usage = match 'try_15: {
            let _ = match parse_spec::<GroupRelCli>(
                describe::<GroupRelCli>("gr"),
                &[Str::lit("--engine"), Str::lit("pcre")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(refuse(Str::lit("expected missing dependency")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            miss_eng.code == 2
                && matches!(
                    miss_eng.kind,
                    UsageKind::Error(ParseError::MissingDependency { .. })
                )
        );
        let conf: Usage = match 'try_16: {
            let _ = match parse_spec::<GroupRelCli>(
                describe::<GroupRelCli>("gr"),
                &[
                    Str::lit("--insensitive"),
                    Str::lit("--token"),
                    Str::lit("abc"),
                    Str::lit("--quiet"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(refuse(Str::lit("expected conflict")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            conf.code == 2 && matches!(conf.kind, UsageKind::Error(ParseError::Conflict { .. }))
        );
        // `exclusive: true` still rejects a second arm alongside the propagated relations.
        let excl: Usage = match 'try_17: {
            let _ = match parse_spec::<GroupRelCli>(
                describe::<GroupRelCli>("gr"),
                &[
                    Str::lit("--insensitive"),
                    Str::lit("--sensitive"),
                    Str::lit("--token"),
                    Str::lit("abc"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            };
            Ok(refuse(Str::lit("expected exclusive conflict")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            excl.code == 2 && matches!(excl.kind, UsageKind::Error(ParseError::Conflict { .. }))
        );
        Ok(())
    });
}

/// Real fn-target derive carrying an exclusive `Option<CaseMode>` option group (load-checked).
pub fn exclusive_group_fn_cmd(mode: Option<CaseMode>) -> u8 {
    match mode {
        Some(CaseMode::Insensitive) => 1,
        Some(CaseMode::Sensitive) => 2,
        Some(CaseMode::Smart) => 3,
        None => 0,
    }
}

// ── H5-3 regression tests ───────────────────────────────────────────────────────────────────
#[derive(Clone, Copy, Debug)]
pub struct EntryFault {
    pub code: u8,
}

/// Real command function failing a non-Usage error: entry must catch `cli.Usage` structurally
/// and pass `EntryFault` through.
pub fn failing_entry_cmd(flag: bool) -> Result<u8, EntryFault> {
    if flag {
        return Err(EntryFault { code: 7 });
    }
    Ok(0)
}

/// Real command function failing both `cli.Usage` and `EntryFault`.
pub fn failing_both_cmd(flag: bool) -> Result<u8, rt::OneOf2<EntryFault, Usage>> {
    if flag {
        return Err(rt::OneOf2::B(refuse(Str::lit("bad"))));
    }
    Err(rt::OneOf2::A(EntryFault { code: 9 }))
}

pub(crate) fn check_failing_entry_sig(run: bool) -> Result<u8, EntryFault> {
    if run {
        Command_for_failing_entry_cmd()
    } else {
        Command_for_failing_both_cmd()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisMode {
    Public,
    Secret,
    SecretVal(Str),
}
rt::shown_piece!(VisMode);
impl std::fmt::Display for VisMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VisMode::Public => f.write_str("VisMode.Public"),
            VisMode::Secret => f.write_str("VisMode.Secret"),
            VisMode::SecretVal(v0) => write!(f, "VisMode.SecretVal {{ value: {} }}", v0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct VisCli {
    pub mode: VisMode,
}

#[test]
fn option_group_hidden_true_hides_variants_from_h_and_help_and_shows_them_in_help_all() {
    rt::testing::check(|| {
        let s: Spec = describe::<VisCli>("vis");
        let short_h: Str = help(&s, ROOT_CMD, HelpLevel::Short);
        let long_h: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        let all_h: Str = help(&s, ROOT_CMD, HelpLevel::All);
        assert!(short_h.contains("--public") && !short_h.contains("--secret"));
        assert!(long_h.contains("--public") && !long_h.contains("--secret"));
        assert!(
            all_h.contains("--public")
                && all_h.contains("--secret")
                && all_h.contains("--secret-val")
        );
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct NegExpandCli {
    pub color: bool,
    pub quiet: bool,
    pub raw: bool,
}

#[test]
fn expand_may_target_explicit_long_and_short_negate_tokens() {
    rt::testing::check(|| {
        let p: NegExpandCli = parsed::<NegExpandCli>("--quiet")?;
        assert!(p.quiet && !p.color);
        let r: NegExpandCli = parsed::<NegExpandCli>("--raw")?;
        assert!(r.raw && !r.color);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealFormat {
    Text,
    Yaml,
    Wire,
}
rt::shown_piece!(RealFormat);
impl std::fmt::Display for RealFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RealFormat::Text => f.write_str("RealFormat.Text"),
            RealFormat::Yaml => f.write_str("RealFormat.Yaml"),
            RealFormat::Wire => f.write_str("RealFormat.Wire"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrivMode {
    Fast,
    Safe,
}

#[test]
fn derived_cli_value_emits_t_parse_for_public_and_private_enums_alongside_the_impl() {
    rt::testing::check(|| {
        assert!(RealFormat::parse("text")? == RealFormat::Text);
        assert!(RealFormat::parse("yaml")? == RealFormat::Yaml);
        assert!(RealFormat::parse("YML")? == RealFormat::Yaml);
        assert!(RealFormat::parse("wire")? == RealFormat::Wire);
        assert!(<RealFormat as Value>::read(vec![Str::lit("YML")])? == RealFormat::Yaml);
        assert!(<RealFormat as Value>::choices() == vec![Str::lit("text"), Str::lit("yaml")]);
        assert!(matches!(<RealFormat as Value>::kind(), Kind::One));
        let bad: (Str, Str) = match 'try_18: {
            let _ = match RealFormat::parse("toml") {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Ok((Str::new(), Str::new()))
        } {
            Ok(v) => v,
            Err(ValueError { text, expected, .. }) => (text.clone(), expected.clone()),
        };
        assert_eq!(&*bad.0, "toml");
        assert_eq!(&*bad.1, "one of: text, yaml");
        assert!(PrivMode::parse("fast")? == PrivMode::Fast);
        assert!(PrivMode::parse("SAFE")? == PrivMode::Safe);
        Ok(())
    });
}

pub(crate) fn default_variant_label() -> Str {
    Str::lit("fallback")
}

#[derive(Clone, Debug)]
pub(crate) struct DeferredTestVal {
    pub x: u64,
}

#[derive(Clone, Debug)]
pub(crate) enum GenericDeferredCmd<T> {
    Run { label: Str, flag: bool },
    Show(T),
}

#[test]
fn derived_generic_multi_variant_enum_with_deferred_default_decodes_both_absent_and_present() {
    rt::testing::check(|| {
        let bare: GenericDeferredCmd<DeferredTestVal> =
            parsed::<GenericDeferredCmd<DeferredTestVal>>("run")?;
        assert!(
            matches!(&bare, GenericDeferredCmd::Run { label, flag } if label == "fallback" && !*flag)
        );
        let set: GenericDeferredCmd<DeferredTestVal> =
            parsed::<GenericDeferredCmd<DeferredTestVal>>("run --label custom --flag")?;
        assert!(
            matches!(&set, GenericDeferredCmd::Run { label, flag } if label == "custom" && *flag)
        );
        let sh: GenericDeferredCmd<DeferredTestVal> =
            parsed::<GenericDeferredCmd<DeferredTestVal>>("show --x 7")?;
        assert!(matches!(&sh, GenericDeferredCmd::Show(item) if item.x == 7));
        Ok(())
    });
}

/// A tuple variant's command: one operand, one defaulted option, one computed default, one option
/// group and one repeated option, so every way `decode` fills a field runs inside a tuple variant.
#[derive(Clone, Debug)]
pub(crate) struct TupleAdd {
    pub(crate) file: Str,
    pub(crate) count: u64,
    pub(crate) label: Str,
    pub(crate) mode: CaseMode,
    pub(crate) tag: Vec<Str>,
}

#[derive(Clone, Debug)]
pub(crate) struct TupleOwner {
    pub(crate) owner: Str,
}

#[derive(Clone, Debug)]
pub(crate) enum TupleRemote {
    Prune(TupleOwner),
    List,
}

#[derive(Clone, Debug)]
pub(crate) enum TupleVerb {
    /// Add one file.
    Add(TupleAdd),
    Both(TupleAdd, TupleOwner),
    Remote(TupleRemote),
    Named(TupleOwner),
    Status(DeferredTestVal),
    Clean,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TupleGeneric<T> {
    Show(T),
}

#[derive(Clone, Debug)]
pub(crate) enum TupleLevel {
    Fast,
    Level(u64),
    Config(OsPath),
}

#[derive(Clone, Debug)]
pub(crate) struct TupleRun {
    pub(crate) level: Option<TupleLevel>,
}

#[derive(Clone, Debug)]
pub(crate) struct TupleRunDefault {
    pub(crate) level: TupleLevel,
}

#[test]
fn a_tuple_variant_s_command_decodes_its_own_arguments_and_defaults() {
    rt::testing::check(|| {
        let bare = parsed::<TupleVerb>("add a.fa")?;
        assert!(
            matches!(&bare, TupleVerb::Add(a) if a.file == "a.fa" && a.count == 3 && a.label == "fallback" && matches!(a.mode, CaseMode::Sensitive) && a.tag.is_empty())
        );
        let full = parsed::<TupleVerb>("add a.fa -n 7 --label x --smart --tag p --tag q")?;
        assert!(
            matches!(&full, TupleVerb::Add(a) if a.count == 7 && a.label == "x" && matches!(a.mode, CaseMode::Smart) && a.tag == vec![Str::lit("p"), Str::lit("q")])
        );
        assert!(said::<TupleVerb>("add").contains("<FILE>"));
        assert!(said::<TupleVerb>("add a.fa -n x").contains("--count"));
        Ok(())
    });
}

#[test]
fn a_tuple_variant_holds_several_commands_a_subcommand_enum_or_the_root_action() {
    rt::testing::check(|| {
        let both = parsed::<TupleVerb>("both b.fa --owner me --label y -i")?;
        assert!(
            matches!(&both, TupleVerb::Both(a, o) if a.file == "b.fa" && a.count == 3 && a.label == "y" && matches!(a.mode, CaseMode::Insensitive) && o.owner == "me")
        );
        assert!(said::<TupleVerb>("both b.fa").contains("--owner <OWNER>"));
        assert!(
            (if let TupleVerb::Remote(r) = parsed::<TupleVerb>("remote prune --owner me")?
                && let TupleRemote::Prune(o) = &r
                && o.owner == "me"
            {
                true
            } else {
                false
            })
        );
        assert!(
            matches!(parsed::<TupleVerb>("remote list")?, TupleVerb::Remote(r) if matches!(r, TupleRemote::List))
        );
        assert!(
            matches!(parsed::<TupleVerb>("named --owner me")?, TupleVerb::Named(args) if args.owner == "me")
        );
        assert!(matches!(parsed::<TupleVerb>("")?, TupleVerb::Status(v) if v.x == 1));
        assert!(matches!(parsed::<TupleVerb>("--x 4")?, TupleVerb::Status(v) if v.x == 4));
        assert!(matches!(parsed::<TupleVerb>("clean")?, TupleVerb::Clean));
        let shown = parsed::<TupleGeneric<DeferredTestVal>>("show --x 7")?;
        assert!(matches!(&shown, TupleGeneric::Show(v) if v.x == 7));
        Ok(())
    });
}

#[test]
fn a_tuple_arm_of_an_option_group_reads_its_value() {
    rt::testing::check(|| {
        assert!(matches!(parsed::<TupleRun>("")?.level, None));
        assert!(
            (if let Some(v) = &parsed::<TupleRun>("--level 9")?.level
                && let TupleLevel::Level(n) = v
                && *n == 9
            {
                true
            } else {
                false
            })
        );
        assert!(
            matches!(&parsed::<TupleRun>("-l 9 --fast")?.level, Some(v) if matches!(v, TupleLevel::Fast))
        );
        assert!(
            (if let Some(v) = &parsed::<TupleRun>("--config a.toml")?.level
                && let TupleLevel::Config(c) = v
                && c.eq_bytes(b"a.toml")
            {
                true
            } else {
                false
            })
        );
        assert!(said::<TupleRun>("--level x").contains("'x' for '--level <LEVEL>'"));
        assert!(matches!(&parsed::<TupleRunDefault>("")?.level, TupleLevel::Level(n) if *n == 1));
        assert!(
            matches!(&parsed::<TupleRunDefault>("--level 2")?.level, TupleLevel::Level(n) if *n == 2)
        );
        Ok(())
    });
}

/// The whole page or error block `line` stops at.
pub(crate) fn said_page<T: Command>(line: &str) -> Str {
    match 'try_19: {
        let _ = match parsed::<T>(line) {
            Ok(v) => v,
            Err(e) => break 'try_19 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => message,
    }
}

#[test]
fn help_for_tuple_variants_lists_the_held_command_s_arguments_and_no_field_numbers() {
    rt::testing::check(|| {
        assert!(
            said_page::<TupleVerb>("--help")
                .contains("  add     Add one file.\n  both\n  remote\n")
        );
        assert!(said_page::<TupleVerb>("add --help").starts_with("Add one file.\n\nUsage: tuple-verb add [OPTIONS] <FILE>\n\nArguments:\n  <FILE>  File to add\n"));
        assert!(
            said_page::<TupleVerb>("both --help")
                .starts_with("Usage: tuple-verb both [OPTIONS] --owner <OWNER> <FILE>\n")
        );
        assert!(
            said_page::<TupleVerb>("remote prune --help")
                .contains("      --owner <OWNER>  Who adds it\n")
        );
        assert_eq!(
            &*said_page::<TupleRun>("--help"),
            "Usage: tuple-run [OPTIONS]\n\nOptions:\n      --fast             Skip the slow checks\n  -l, --level <LEVEL>    How deep to check\n      --config <CONFIG>\n  -h, --help             Print help\n"
        );
        for &line in [
            "--help",
            "add --help",
            "both --help",
            "remote --help",
            "remote prune --help",
        ]
        .iter()
        {
            let page = said_page::<TupleVerb>(line);
            assert!(
                !page.contains("--0")
                    && !page.contains("<0>")
                    && !page.contains("--1")
                    && !page.contains("<1>")
            );
        }
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HiddenChild {
    /// List entries.
    List,
    /// Purge entries.
    Purge,
}

#[derive(Clone, Debug)]
pub(crate) enum HiddenVerb {
    /// Run normally.
    Run,
    /// Explicitly visible.
    Shown,
    /// Hidden unit.
    Secret,
    /// Hidden struct.
    Inspect(bool),
    /// Hidden tuple.
    Wrap(TupleOwner),
    /// Hidden aliased.
    Debug,
    /// Nested group.
    Group(HiddenChild),
}

#[test]
fn hidden_subcommand_variants_stay_out_of_short_and_long_help_show_in_all_and_still_parse() {
    rt::testing::check(|| {
        let short = said_page::<HiddenVerb>("-h");
        let long = said_page::<HiddenVerb>("--help");
        let all = said_page::<HiddenVerb>("--help-all");
        for page in [short.clone(), long.clone()].iter() {
            assert!(page.contains("  run"));
            assert!(page.contains("  shown"));
            assert!(page.contains("  group"));
            assert!(!page.contains("secret"));
            assert!(!page.contains("inspect"));
            assert!(!page.contains("wrap"));
            assert!(!page.contains("debug"));
            assert!(!page.contains("dbg"));
        }
        assert!(short.contains("Run 'hidden-verb --help' for the full reference."));
        assert!(long.contains("Run 'hidden-verb --help-all' to include hidden options."));
        assert!(all.contains("  secret"));
        assert!(all.contains("  inspect"));
        assert!(all.contains("  wrap"));
        assert!(all.contains("  debug, dbg"));
        let group_short = said_page::<HiddenVerb>("group -h");
        let group_long = said_page::<HiddenVerb>("group --help");
        let group_all = said_page::<HiddenVerb>("group --help-all");
        assert!(group_short.contains("  list"));
        assert!(!group_short.contains("purge"));
        assert!(group_long.contains("  list"));
        assert!(!group_long.contains("purge"));
        assert!(group_all.contains("  purge"));
        assert!(matches!(
            parsed::<HiddenVerb>("secret")?,
            HiddenVerb::Secret
        ));
        assert!(
            matches!(parsed::<HiddenVerb>("inspect --verbose")?, HiddenVerb::Inspect(verbose) if verbose)
        );
        assert!(
            matches!(parsed::<HiddenVerb>("wrap --owner me")?, HiddenVerb::Wrap(o) if o.owner == "me")
        );
        assert!(matches!(parsed::<HiddenVerb>("debug")?, HiddenVerb::Debug));
        assert!(matches!(parsed::<HiddenVerb>("dbg")?, HiddenVerb::Debug));
        assert!(
            matches!(parsed::<HiddenVerb>("group purge")?, HiddenVerb::Group(c) if matches!(c, HiddenChild::Purge))
        );
        Ok(())
    });
}
