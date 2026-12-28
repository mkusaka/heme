//! `apps/bjq/builtins_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

/// The second-round fixes for issue #254's builtins, pinned against system `jq 1.7.1` for every
/// case jq defines and against jq's own `builtin.jq` for the rest. Each case is a fail-first
/// regression: the first patch's implementation answered differently (or trapped) for it.
/// The shared helpers live in `bjq_tests.blood`; the `r2_` prefix keeps this file's own small
/// helpers apart from them.
pub(crate) fn r2_run(filter: &str, input: &str) -> Result<Str, Fault> {
    run_filter(filter, input, true)
}

/// The fault a filter raises, so a test can read both its kind and its message.
pub(crate) fn r2_fault(filter: &str, input: &str) -> Fault {
    match 'try_1: {
        let _ = match run_filter(filter, input, true) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(usage())
    } {
        Ok(v) => v,
        Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
    }
}

pub(crate) fn r2_msg(filter: &str, input: &str) -> Str {
    r2_fault(filter, input).msg
}

/// Every byte the run queued for stderr: what `stderr`, `halt_error` and `debug` write.
pub(crate) fn r2_diag(filter: &str, input: &str) -> Result<Str, Fault> {
    let vars: Vec<Var> = Vec::new();
    let mut ast: Ast = parse_query(rt::owned(&filter), vars)?;
    let root: NodeId = ast.root;
    let value: Value = match decode_strict_str(input) {
        Ok(v) => v,
        Err(Bad { .. }) => return Err(parse_fault("invalid JSON")),
    };
    // A halt/halt_error is a fault, not a result: collect what it queued and answer that.
    let _ = match 'try_2: {
        let _ = {
            let _layer_3 = TestHost::provide();

            match eval(&mut ast, root, value) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
    };
    let mut out: Bytes = Bytes::new();
    for i in 0..ast.diag.len() as u64 {
        rt::push_bytes(&mut out, ast.diag[i as usize].as_bytes());
    }
    Ok(bytes_to_str(&out).unwrap_or_default())
}

/// The bytes one document wrote before its fault, from a single pass.
pub(crate) fn r2_doc_prefix(filter: &str, doc: &str) -> Result<(Str, FaultKind), Fault> {
    {
        let _layer_6 = NoWriteStdio::provide();
        let _layer_7 = TestHost::provide();

        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(rt::owned(&filter), vars)?;
        let opts: RunOptions = RunOptions {
            fmt: Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            style: EmitStyle::Json,
            slurp: false,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        };
        let mut ctx: Ctx = make_ctx(ast, opts);
        let bytes: Vec<u8> = doc.as_bytes().to_vec();
        let kind: FaultKind = match 'try_5: {
            match document(&mut ctx, &bytes, true) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(FaultKind::Usage)
        } {
            Ok(v) => v,
            Err(Fault { kind, .. }) => kind,
        };
        Ok((bytes_to_str(&ctx.out).unwrap_or_default(), kind))
    }
}

/// The bytes a `-s` run wrote before its fault, and the fault's kind.
pub(crate) fn r2_slurp_prefix(filter: &str, input: &str) -> Result<(Str, FaultKind), Fault> {
    {
        let _layer_9 = NoWriteStdio::provide();
        let _layer_10 = TestHost::provide();

        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(rt::owned(&filter), vars)?;
        let opts: RunOptions = RunOptions {
            fmt: Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            style: EmitStyle::Json,
            slurp: true,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        };
        let mut ctx: Ctx = make_ctx(ast, opts);
        let bytes: Vec<u8> = input.as_bytes().to_vec();
        let mut cur: Cursor = Cursor::new();
        rt::push_bytes(&mut cur.buf, &bytes);
        pump(&mut cur, true, &mut ctx)?;
        let kind: FaultKind = match 'try_8: {
            match slurped(&mut ctx) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(FaultKind::Usage)
        } {
            Ok(v) => v,
            Err(Fault { kind, .. }) => kind,
        };
        Ok((bytes_to_str(&ctx.out).unwrap_or_default(), kind))
    }
}

/// The exit status a halt/halt_error filter leaves.
pub(crate) fn r2_halt_status(filter: &str, input: &str) -> u8 {
    match 'try_11: {
        let _ = match run_filter(filter, input, true) {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(f) => f.code(),
    }
}

#[test]
fn jq_1_7_1_trusts_all_eight_strftime_fields_and_bounds_checks_the_tables() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_msg("[1970,0,1,0,0,0] | strftime(\"%A %j\")", "null"),
            "strftime/1 requires parsed datetime inputs"
        );
        assert_eq!(
            &*r2_run("[1970,0,1,0,0,0,4,0] | strftime(\"%A %j\")", "null")?,
            "\"Thursday 001\""
        );
        assert_eq!(
            &*r2_run("[2020,13,1,0,0,0,0,0] | strftime(\"%F %a %b %j\")", "null")?,
            "\"2020-14-01 Sun ? 001\""
        );
        assert_eq!(
            &*r2_run("[2020,0,1,0,0,0,9,999] | strftime(\"%a %j\")", "null")?,
            "\"? 1000\""
        );
        assert_eq!(
            &*r2_run("[2020,0,1,25,61,61,0,0] | strftime(\"%F %T\")", "null")?,
            "\"2020-01-01 25:61:61\""
        );
        assert_eq!(
            &*r2_run("[-1,0,1,0,0,0,0,0] | strftime(\"%D %y %Y\")", "null")?,
            "\"01/01/99 99 -1\""
        );
        assert_eq!(
            &*r2_run("[-100,0,1,0,0,0,0,0] | strftime(\"%D %Y\")", "null")?,
            "\"01/01/00 -100\""
        );
        assert_eq!(&*r2_run("\"bad\" | strftime(empty)", "null")?, "");
        assert_eq!(
            &*r2_msg("0 | strftime(\"\")", "null"),
            "strftime/1: unknown system failure"
        );
        assert!(matches!(
            r2_fault("[1970,0,1,0,0,0] | strftime(1)", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_msg("[1969,11,31,23,59,59,3,364] | mktime", "null"),
            "invalid gmtime representation"
        );
        Ok(())
    });
}

#[test]
fn strftime_applies_padding_flags_and_widths_to_entire_fields() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"1425599621 | strftime("%-m/%-d/%Y %-I:%M %p")"#, "null")?,
            r#""3/5/2015 11:53 PM""#
        );
        assert_eq!(
            &*r2_run(
                r#""3/5/2015" | strptime("%-_0^#4m/%-d/%Y") | strftime("%F")"#,
                "null"
            )?,
            r#""2015-03-05""#
        );
        assert_eq!(
            &*r2_run(
                r#"0 | strftime("%-j|%-H:%-M:%-S|%_d|%0e|%-k|%0l|%_0d|%0_d")"#,
                "null"
            )?,
            r#""1|0:0:0| 1|01|0|12|01| 1""#
        );
        assert_eq!(
            &*r2_run(
                r#"0 | strftime("%4d|%_4d|%-4d|%1j|%06Y|%5a|%09B|%12F|%3s")"#,
                "null"
            )?,
            r#""0001|   1|   1|001|001970|  Thu|00January|  1970-01-01|  0""#
        );
        assert_eq!(
            &*r2_run(r#"[-1,0,1,0,0,0,0,0] | strftime("%05Y|%_5Y")"#, "null")?,
            r#""-0001|   -1""#
        );
        assert_eq!(
            &*r2_run(
                r#"[500,0,-1,0,0,0,0,-2] | strftime("%C|%02C|%e|%j")"#,
                "null"
            )?,
            r#""5|05|-1|-01""#
        );
        assert_eq!(
            &*r2_run(r#"0 | strftime("%-z|%_z|%4z")"#, "null")?,
            r#""+0|+   0|   +0000""#
        );
        Ok(())
    });
}

#[test]
fn strftime_changes_case_by_directive_and_preserves_unknown_and_incomplete_formats() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"0 | strftime("%^A %#b %_0^#6h %#p %^P %#Z %^c")"#, "null")?,
            r#""THURSDAY JAN 000JAN am am utc THU JAN  1 00:00:00 1970""#
        );
        assert_eq!(
            &*r2_run(
                r#"[1970,0,1,2,3,4,4,0] | strflocaltime("%-I:%_M:%03S %#p")"#,
                "null"
            )?,
            r#""2: 3:004 am""#
        );
        assert_eq!(
            &*r2_run(r#"(-1) | strftime("%05s|%^#p|%^#Z|%5λ")"#, "null")?,
            r#""000-1|pm|utc|  %5λ""#
        );
        assert_eq!(
            &*r2_run(r#"0 | strftime("λ%%-m %_Q %^q %_5")"#, "null")?,
            r#""λ%-m %_Q %^Q   %_5""#
        );
        Ok(())
    });
}

#[test]
fn strftime_applies_flags_before_glibc_c_locale_modifiers() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"1425599621 | strftime("%Ey|%Od|%-Om")"#, "null")?,
            r#""15|05|3""#
        );
        assert_eq!(
            &*r2_run(
                r#"1425599621 | strftime("%05Od|%^Ey|%^Ec|%Oe|%OZ")"#,
                "null"
            )?,
            r#""00005|15|THU MAR  5 23:53:41 2015| 5|UTC""#
        );
        assert_eq!(
            &*r2_run(
                r#"1425599621 | strftime("%Ea|%Oa|%OY|%5Ed|%^Ed|%#Ea|%#Eb|%#Eh|%5O")"#,
                "null"
            )?,
            r#""%Ea|%Oa|%OY| %5Ed|%^ED|%#Ea|%#EB|%#EH|  %5O""#
        );
        Ok(())
    });
}

pub struct MultibyteZone;
impl MultibyteZone {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for MultibyteZone {
    fn refill(
        &self,
        source: &Input,
        fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        query_host::refill(source, fd, data)
    }
    fn release(&self, fd: &mut Option<i32>) {
        query_host::release(fd)
    }
    fn diagnostic(&self, tape: &mut Vec<Str>, text: &str) {
        query_host::diagnostic(tape, text)
    }
    fn now_ns(&self) -> i64 {
        query_host::now_ns()
    }
    fn zone_offset(&self, seconds: i64) -> Option<i64> {
        query_host::zone_offset(seconds)
    }
    fn zone_name(&self, _offset: i64) -> Str {
        Str::lit("λ")
    }
    fn no_color(&self) -> bool {
        query_host::no_color()
    }
    fn environment(&self) -> Value {
        query_host::environment()
    }
    fn program_name(&self) -> Str {
        query_host::program_name()
    }
    fn origin(&self) -> Str {
        query_host::origin()
    }
    fn directory(&self) -> Str {
        query_host::directory()
    }
    fn home(&self) -> Str {
        query_host::home()
    }
    fn module_file(&self, path: &OsPath) -> Option<ModuleFile> {
        query_host::module_file(path)
    }
}

#[test]
fn strftime_measures_the_host_zone_name_in_bytes() {
    rt::testing::check(|| {
        let _layer_13 = TestHost::provide();

        {
            let _layer_12 = MultibyteZone::provide();

            assert_eq!(&*format_civil(civil_of_seconds(0)?, "%2Z|%5Z"), "λ|   λ");
            Ok(())
        }
    });
}

#[test]
fn strftime_stops_scanning_and_sizing_the_format_at_the_first_nul() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"0 | strftime("a\u0000%105d")"#, "null")?,
            r#""a""#
        );
        assert_eq!(
            &*r2_msg(r#"0 | strftime("%105d\u0000xyz")"#, "null"),
            "strftime/1: unknown system failure"
        );
        Ok(())
    });
}

#[test]
fn strftime_rejects_widths_that_exceed_jq_s_output_buffer() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"0 | strftime("%104d") | length"#, "null")?,
            "104"
        );
        assert_eq!(
            &*r2_msg(r#"0 | strftime("%105d")"#, "null"),
            "strftime/1: unknown system failure"
        );
        assert_eq!(
            &*r2_msg(r#"0 | strftime("%9999999999999999999999999d")"#, "null"),
            "strftime/1: unknown system failure"
        );
        assert_eq!(
            &*r2_msg(r#"0 | strftime("%52z")"#, "null"),
            "strftime/1: unknown system failure"
        );
        assert_eq!(
            &*r2_msg(r#"0 | strftime("%60d%60m")"#, "null"),
            "strftime/1: unknown system failure"
        );
        Ok(())
    });
}

#[test]
fn r2_gmtime_mktime_and_strftime_refuse_seconds_with_no_32_bit_year() {
    rt::testing::check(|| {
        assert_eq!(&*r2_run("0 | gmtime", "null")?, "[1970,0,1,0,0,0,4,0]");
        assert_eq!(&*r2_run("1.9 | gmtime", "null")?, "[1970,0,1,0,0,1.9,4,0]");
        assert_eq!(
            &*r2_run("(-1.5) | gmtime", "null")?,
            "[1969,11,31,23,59,59.5,3,364]"
        );
        assert_eq!(
            &*r2_run("253402300799 | gmtime", "null")?,
            "[9999,11,31,23,59,59,5,364]"
        );
        // jq 1.7.1 reports `error converting number of seconds since epoch to datetime` here; a
        // wrapping or trapping i64 conversion is what this pins against.
        assert!(matches!(
            r2_fault("1e18 | gmtime", "null").kind,
            FaultKind::Runtime
        ));
        assert!(matches!(
            r2_fault("1e17 | gmtime", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_msg("1e18 | gmtime", "null"),
            "error converting number of seconds since epoch to datetime"
        );
        assert!(matches!(
            r2_fault("(1e18) | strftime(\"%Y\")", "null").kind,
            FaultKind::Runtime
        ));
        assert!(matches!(
            r2_fault("[-1e18,0,1,0,0,0,0,0] | mktime", "null").kind,
            FaultKind::Runtime
        ));
        assert!(matches!(
            r2_fault("[1e18,0,1,0,0,0,0,0] | mktime", "null").kind,
            FaultKind::Runtime
        ));
        assert!(matches!(
            r2_fault("[2020,0,1,1e18,0,0,0,0] | mktime", "null").kind,
            FaultKind::Runtime
        ));
        assert!(matches!(
            r2_fault("[2020,0,1,0,0,1e18,0,0] | mktime", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_msg("null | mktime", "null"),
            "mktime requires array inputs"
        );
        assert_eq!(
            &*r2_run("[2023,12,1,0,0,0,0,0] | mktime", "null")?,
            "1704067200"
        );
        assert_eq!(
            &*r2_msg("[2020,13,1,0,0,0] | mktime", "null"),
            "mktime requires parsed datetime inputs"
        );
        assert_eq!(
            &*r2_run("[2020,13,1,0,0,0,0,0] | mktime", "null")?,
            "1612137600"
        );
        Ok(())
    });
}

#[test]
fn r2_flatten_keeps_objects_inside_arrays_and_follows_jq_s_float_depths() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run("[[1,[2]],{\"a\":{\"b\":1}}] | flatten", "null")?,
            "[1,2,{\"a\":{\"b\":1}}]"
        );
        assert_eq!(&*r2_run("[[{\"a\":1}]] | flatten", "null")?, "[{\"a\":1}]");
        assert_eq!(
            &*r2_run("{\"a\":{\"b\":1},\"c\":[2]} | flatten", "null")?,
            "[{\"b\":1},2]"
        );
        assert_eq!(&*r2_run("[[1,[2]]] | flatten(0)", "null")?, "[[1,[2]]]");
        assert_eq!(&*r2_run("[[1,[2]]] | flatten(1)", "null")?, "[1,[2]]");
        assert_eq!(&*r2_run("[[1,[2]]] | flatten(0.5)", "null")?, "[1,2]");
        assert_eq!(&*r2_run("[[1,[[2]]]] | flatten(1.5)", "null")?, "[1,2]");
        assert_eq!(&*r2_run("[[[1]]] | flatten(0.9)", "null")?, "[1]");
        assert_eq!(
            &*r2_run("[[1,[[2]]]] | flatten(infinite)", "null")?,
            "[1,2]"
        );
        assert_eq!(&*r2_run("[[1,[[2]]]] | flatten(1e30)", "null")?, "[1,2]");
        // jq orders NaN below every number, so a NaN depth is the negative-depth error.
        assert_eq!(
            &*r2_msg("[[1]] | flatten(nan)", "null"),
            "flatten depth must not be negative"
        );
        assert_eq!(
            &*r2_msg("[[1]] | flatten(-1)", "null"),
            "flatten depth must not be negative"
        );
        assert_eq!(&*r2_run("[[1]] | flatten(empty)", "null")?, "");
        Ok(())
    });
}

#[test]
fn r2_any_and_all_read_every_condition_output_and_stop_infinite_generators() {
    rt::testing::check(|| {
        // `all` needs EVERY condition output truthy: `(true, false)` is false.
        assert_eq!(&*r2_run("[1] | all((true,false))", "null")?, "false");
        assert_eq!(&*r2_run("[1] | all(.[]; (true,false))", "null")?, "false");
        assert_eq!(&*r2_run("[1] | all(.[]; (true,true))", "null")?, "true");
        assert_eq!(&*r2_run("[1] | any((true,false))", "null")?, "true");
        // jq's `isempty(gen|cond or empty)` stops the generator at the first decision, so an
        // infinite or huge generator answers instead of running out.
        assert_eq!(&*r2_run("any(repeat(true); .)", "null")?, "true");
        assert_eq!(&*r2_run("any(recurse(.+1); . > 3)", "0")?, "true");
        assert_eq!(&*r2_run("any((true, 1/0); .)", "null")?, "true");
        assert_eq!(&*r2_run("all((false, 1/0); .)", "null")?, "false");
        assert_eq!(&*r2_run("2 | IN(2, 1/0)", "null")?, "true");
        assert_eq!(&*r2_run("[1,2] | IN(.[]; 2)", "null")?, "true");
        assert!(matches!(
            r2_fault("null | IN(1/0; 1)", "null").kind,
            FaultKind::Runtime
        ));
        // The second filter of `IN/2` runs first: an empty one never evaluates the source.
        assert_eq!(&*r2_run("null | IN(1/0; empty)", "null")?, "false");
        assert_eq!(&*r2_run("[1,2,3] | all(.[]; empty)", "null")?, "true");
        assert_eq!(&*r2_run("[1,2,3] | any(.[]; empty)", "null")?, "false");
        Ok(())
    });
}

#[test]
fn r2_getpath_and_setpath_handle_nan_slices_the_index_cap_and_argument_order() {
    rt::testing::check(|| {
        assert_eq!(&*r2_run("[10,20] | getpath([nan])", "null")?, "null");
        assert_eq!(&*r2_run("null | getpath([nan])", "null")?, "null");
        assert!(matches!(
            r2_fault("{\"a\":1} | getpath([nan])", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_msg("null | setpath([nan]; 1)", "null"),
            "Cannot set array element at NaN index"
        );
        assert_eq!(
            &*r2_msg("[1,2] | setpath([nan]; 1)", "null"),
            "Cannot set array element at NaN index"
        );
        // jq 1.7.1 segfaults on an enormous index; bjq refuses it instead of allocating.
        assert_eq!(
            &*r2_msg("null | setpath([1e18]; 1)", "null"),
            "Array index too large"
        );
        assert_eq!(
            &*r2_msg("null | setpath([536870912]; 1)", "null"),
            "Array index too large"
        );
        // Slice elements are `{"start": .., "end": ..}` with both members required; end rounds up.
        assert_eq!(
            &*r2_run("[1,2,3,4] | getpath([{\"start\":1,\"end\":3}])", "null")?,
            "[2,3]"
        );
        assert_eq!(
            &*r2_run("[1,2,3] | getpath([{\"start\":1.9,\"end\":2.1}])", "null")?,
            "[2,3]"
        );
        assert!(matches!(
            r2_fault("[1,2,3] | getpath([{\"start\":1}])", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_run("[1,2,3] | getpath([{\"start\":null,\"end\":null}])", "null")?,
            "[1,2,3]"
        );
        assert_eq!(
            &*r2_run(
                "[1,2,3,4] | setpath([{\"start\":1,\"end\":3}]; [9])",
                "null"
            )?,
            "[1,9,4]"
        );
        assert_eq!(
            &*r2_run(
                "[1,2,3] | setpath([{\"start\":1,\"end\":1}]; [9,8])",
                "null"
            )?,
            "[1,9,8,2,3]"
        );
        assert_eq!(
            &*r2_run("[1,2,3] | setpath([{\"start\":3,\"end\":1}]; [9])", "null")?,
            "[1,2,3,9]"
        );
        assert_eq!(
            &*r2_run("[1,2,3,4] | delpaths([[{\"start\":1,\"end\":3}]])", "null")?,
            "[1,4]"
        );
        // Both argument filters run; only the pairs they make are written, values outer.
        assert_eq!(&*r2_run("null | setpath(123; empty)", "null")?, "");
        assert_eq!(
            &*r2_run("null | setpath([1]; 1,2)", "null")?,
            "[null,1]\n[null,2]"
        );
        assert!(matches!(
            r2_fault("null | setpath(empty; 1/0)", "null").kind,
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_msg("[1,2,3] | setpath([-5]; 1)", "null"),
            "Out of bounds negative array index"
        );
        Ok(())
    });
}

#[test]
fn r2_fmod_is_exact_and_the_math_pair_order_follows_jq() {
    rt::testing::check(|| {
        assert_eq!(&*r2_run("fmod(1e20; 3)", "null")?, "1");
        assert_eq!(
            &*r2_run("fmod(1e308; 1e-10)", "null")?,
            "8.242447678659312e-11"
        );
        assert_eq!(&*r2_run("fmod(1e-10; 1e308)", "null")?, "1e-10");
        assert_eq!(
            &*r2_run("fmod(7;3), fmod(-7;3), fmod(7;-3)", "null")?,
            "1\n-1\n1"
        );
        assert_eq!(&*r2_run("fmod(1;0)", "null")?, "null");
        assert_eq!(&*r2_run("pow(\"bad\"; empty)", "null")?, "");
        assert_eq!(&*r2_run("pow(2; empty)", "null")?, "");
        assert_eq!(&*r2_run("pow(empty; 2)", "null")?, "");
        assert_eq!(&*r2_run("pow(2,3; 2)", "null")?, "4\n9");
        Ok(())
    });
}

#[test]
fn r2_stderr_and_halt_error_write_jq_s_exact_bytes_and_exit_codes() {
    rt::testing::check(|| {
        assert_eq!(&*r2_diag("null | stderr", "null")?, "null");
        assert_eq!(&*r2_diag("\"a\" | stderr", "null")?, "a");
        assert_eq!(&*r2_diag("123 | stderr", "null")?, "123");
        assert_eq!(&*r2_run("null | stderr", "null")?, "null");
        // halt_error: a string raw with no newline, null nothing, anything else JSON plus newline.
        assert_eq!(&*r2_diag("null | halt_error", "null")?, "");
        assert_eq!(&*r2_diag("123 | halt_error", "null")?, "123\n");
        assert_eq!(&*r2_diag("{\"a\":1} | halt_error", "null")?, "{\"a\":1}\n");
        assert_eq!(&*r2_diag("\"oops\" | halt_error", "null")?, "oops");
        assert_eq!(&*r2_diag("\"x\" | halt_error(7)", "null")?, "x");
        assert_eq!(r2_halt_status("5 | halt_error(-1)", "null"), 0);
        assert_eq!(r2_halt_status("5 | halt_error(nan)", "null"), 0);
        assert_eq!(r2_halt_status("5 | halt_error(1e18)", "null"), 0);
        assert_eq!(r2_halt_status("5 | halt_error(256)", "null"), 0);
        assert_eq!(r2_halt_status("5 | halt_error(3.7)", "null"), 3);
        assert_eq!(r2_halt_status("\"x\" | halt_error(7)", "null"), 7);
        assert_eq!(r2_halt_status("null | halt_error", "null"), 5);
        Ok(())
    });
}

#[test]
fn r2_raw_input_propagates_halt_and_flushes_diagnostics_at_each_boundary() {
    rt::testing::check(|| {
        {
            let _layer_15 = NoWriteStdio::provide();
            let _layer_16 = TestHost::provide();

            // Raw input must let a Halt escape unwrapped: `-R 'halt'` is a clean exit 0, not a
            // per-line runtime error.
            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("halt"), vars)?;
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            let f: Fault = match 'try_14: {
                match deliver(&mut ctx, Value::Str(Str::lit("a"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(usage())
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
            };
            assert!(matches!(f.kind, FaultKind::Halt) && f.code() == 0);
            assert_eq!(ctx.ast.diag.len() as u64, 0);
        }
        {
            let _layer_18 = NoWriteStdio::provide();
            let _layer_19 = TestHost::provide();

            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("\"boom\" | halt_error(7)"), vars)?;
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            let f: Fault = match 'try_17: {
                match deliver(&mut ctx, Value::Str(Str::lit("a"))) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                Ok(usage())
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
            };
            assert!(matches!(f.kind, FaultKind::Halt) && f.code() == 7);
            assert_eq!(ctx.ast.diag.len() as u64, 1);
            assert_eq!(&*ctx.ast.diag[0], "boom");
            Ok(())
        }
    });
}

#[test]
fn r2_raw_input_halt_and_halt_error_end_to_end() {
    rt::testing::check(|| {
        {
            let _layer_21 = rt::sim::SimDisk::provide();
            let _layer_22 = rt::sys::stdio::Capture::provide();
            let _layer_23 = TestHost::provide();

            {
                let _layer_20 = rt::sys::SimFs::provide();

                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(
                        &[Str::lit("-R"), Str::lit("-c"), Str::lit("halt")],
                        DEFAULT_STACK_BYTES
                    ),
                    0
                );
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
                assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
                // `halt_error` exits with its code and makes no value; its payload goes straight to
                // descriptor 2 (pinned byte-for-byte at the eval level above).
                rt::sys::stdio::Capture::clear_stdout();
                rt::sys::stdio::Capture::clear_stderr();
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(
                        &[Str::lit("-R"), Str::lit("-c"), Str::lit("halt_error(7)")],
                        DEFAULT_STACK_BYTES
                    ),
                    7
                );
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
                // A halt on the first line stops the run even when each line would answer.
                rt::sys::stdio::Capture::clear_stdout();
                rt::sys::stdio::Capture::clear_stderr();
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(
                        &[
                            Str::lit("-R"),
                            Str::lit("-c"),
                            Str::lit("if . == \"a\" then halt else . end")
                        ],
                        DEFAULT_STACK_BYTES
                    ),
                    0
                );
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
                Ok(())
            }
        }
    });
}

#[test]
fn a_generator_failure_keeps_diagnostics_queued_by_earlier_documents() {
    rt::testing::check(|| {
        {
            let _layer_25 = NoWriteStdio::provide();
            let _layer_26 = TestHost::provide();

            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("debug | ., (1/0)"), vars)?;
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            ctx.ast.diag.push_grown(Str::lit("earlier\n"));
            let f: Fault = match 'try_24: {
                match document(&mut ctx, b"1", true) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                Ok(usage())
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
            };
            assert!(matches!(f.kind, FaultKind::Runtime));
            // The prefix written before the fault stays, and both diagnostics are queued.
            assert_eq!(&*bytes_to_str(&ctx.out).unwrap_or_default(), "1\n");
            assert_eq!(ctx.ast.diag.len() as u64, 2);
            assert_eq!(&*ctx.ast.diag[0], "earlier\n");
            assert_eq!(&*ctx.ast.diag[1], "[\"DEBUG:\",1]\n");
            Ok(())
        }
    });
}

#[test]
fn r2_streaming_tables_keep_generators_streaming() {
    rt::testing::check(|| {
        {
            let _layer_27 = TestHost::provide();

            // skip: the dropped values are never materialized, and the rest streams.
            assert_eq!(
                &*r2_run("[limit(2; skip(1; range(1000000000)))]", "null")?,
                "[1,2]"
            );
            assert_eq!(
                &*r2_run("[limit(3; skip(2; repeat(1)))]", "null")?,
                "[1,1,1]"
            );
            assert_eq!(&*r2_run("[skip(2; 1,2,3)]", "null")?, "[3]");
            // A multi-valued truthy predicate descends a node once per truthy output.
            assert_eq!(
                &*r2_run("{\"a\":1} | [recurse(.[]?; true,true)]", "null")?,
                "[{\"a\":1},1,1]"
            );
            assert_eq!(
                &*r2_run("{\"a\":{\"b\":1}} | [recurse(.[]?; true,true)]", "null")?,
                "[{\"a\":{\"b\":1}},{\"b\":1},1,1,{\"b\":1},1,1]"
            );
            assert_eq!(
                &*r2_run("{\"a\":1} | [paths(true,true)]", "null")?,
                "[[\"a\"],[\"a\"]]"
            );
            assert_eq!(
                &*r2_run("{\"a\":[1,2]} | [limit(2; paths)]", "null")?,
                "[[\"a\"],[\"a\",0]]"
            );
            // JOIN's index filter runs first: an empty index makes the whole call empty.
            assert_eq!(&*r2_run("5 | JOIN(empty; .id)", "null")?, "");
            assert_eq!(&*r2_run("5 | [JOIN(empty; .id)]", "null")?, "[]");
            // Under -s a bare recurse/paths/skip/JOIN is a generator root, so it streams its values.
            assert_eq!(
                &*run_slurp_stream("recurse", "[1,2]\n")?,
                "[[1,2]]\n[1,2]\n1\n2\n"
            );
            assert_eq!(
                &*run_slurp_stream("paths", "[1,2]\n")?,
                "[0]\n[0,0]\n[0,1]\n"
            );
            assert_eq!(&*run_slurp_stream("skip(1; .[])", "[1,2]\n")?, "");
            assert_eq!(
                &*run_slurp_stream("[.[] | recurse]", "[1,2]\n")?,
                "[[1,2],1,2]\n"
            );
            Ok(())
        }
    });
}

#[test]
fn r2_streaming_roots_keep_the_values_a_later_fault_follows() {
    rt::testing::check(|| {
        {
            let _layer_28 = TestHost::provide();

            // Bare `recurse` is a generator root: jq writes every value it makes before the
            // predicate faults on 4 (0 through 4), and bjq's buffered road used to write none.
            let (r_out, r_kind) = r2_doc_prefix("recurse(if . > 3 then 1/0 else . + 1 end)", "0")?;
            assert!(matches!(r_kind, FaultKind::Runtime));
            assert_eq!(&*r_out, "0\n1\n2\n3\n4\n");
            // The unlisted `skip` extension streams too.
            let (s_out, s_kind) = r2_doc_prefix("skip(0; 1,2,(1/0))", "null")?;
            assert!(matches!(s_kind, FaultKind::Runtime));
            assert_eq!(&*s_out, "1\n2\n");
            Ok(())
        }
    });
}

#[test]
fn r2_flow_planning_keeps_a_slurped_generator_s_prefix_on_a_fault() {
    rt::testing::check(|| {
        {
            let _layer_29 = TestHost::provide();

            // The plan used to call this query at-most-one, so `-s` evaluated it buffered and the
            // fault erased the values already made. jq writes them all before the error.
            let q: Str = Str::lit(
                "recurse(if type == \"array\" then .[0] else . + 1 end | if . > 3 then 1/0 else . end)",
            );
            let (out, kind) = r2_slurp_prefix(&q, "0\n")?;
            assert!(matches!(kind, FaultKind::Runtime));
            assert_eq!(&*out, "[0]\n0\n1\n2\n3\n");
            Ok(())
        }
    });
}

#[test]
fn r2_flow_planning_walks_a_deep_flat_pipeline_without_native_recursion() {
    rt::testing::check(|| {
        {
            let _layer_31 = TestHost::provide();

            // One hundred thousand `| .` steps: the old recursive readiness check ran out of native
            // stack here, and `-s` must answer with the held array moved through them.
            let mut q: Bytes = Bytes::new();
            rt::push_bytes(&mut q, ".".as_bytes());
            for i in 0..100000u64 {
                rt::push_bytes(&mut q, " | .".as_bytes());
            }
            let deep: Str = bytes_to_str(&q).unwrap_or_default();
            assert_eq!(&*run_slurp_stream(&deep, "[1]\n")?, "[[1]]\n");
            Ok(())
        }
    });
}

#[test]
fn elementary_helpers_reject_non_elementary_builtins_with_a_runtime_fault() {
    rt::testing::check(|| {
        let u_err: Fault = match 'try_32: {
            let _ = match extra_unary(Builtin::Length, 3.0) {
                Ok(v) => v,
                Err(e) => break 'try_32 Err(e),
            };
            Ok(usage())
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
        };
        assert!(matches!(u_err.kind, FaultKind::Runtime) && u_err.msg.contains("length"));
        let b_err: Fault = match 'try_33: {
            let _ = match extra_binary(Builtin::Length, 3.0, 4.0) {
                Ok(v) => v,
                Err(e) => break 'try_33 Err(e),
            };
            Ok(usage())
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
        };
        assert!(matches!(b_err.kind, FaultKind::Runtime) && b_err.msg.contains("length"));
        {
            let _layer_34 = TestHost::provide();

            assert_eq!(&*r2_run("acosh", "1")?, "0");
            assert_eq!(&*r2_run("ldexp(3; 2)", "null")?, "12");
            Ok(())
        }
    });
}

pub(crate) fn math_num_text(v: &Value) -> Str {
    match v {
        Value::Number(value) => value.text.clone(),
        _ => Str::new(),
    }
}

#[test]
fn delegated_log1p_sinh_cosh_erf_and_erfc_preserve_jq_edge_contracts() {
    rt::testing::check(|| {
        let nan: f64 = f64::NAN;
        let pos_inf: f64 = f64::INFINITY;
        let neg_inf: f64 = f64::NEG_INFINITY;
        let neg_zero: f64 = -0.0;
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Log1p, nan)?), "+nan");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Log1p, -1.0)?),
            "+-inf"
        );
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Log1p, -2.0)?), "+nan");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Log1p, neg_inf)?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Log1p, pos_inf)?),
            "+inf"
        );
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Log1p, 0.0)?), "+0");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Log1p, neg_zero)?),
            "+-0"
        );
        assert!(as_f64(&extra_unary(Builtin::Log1p, 1.0e-300)?) == 1.0e-300);
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Sinh, nan)?), "+nan");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Sinh, pos_inf)?),
            "+inf"
        );
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Sinh, neg_inf)?),
            "+-inf"
        );
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Sinh, 0.0)?), "+0");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Sinh, neg_zero)?),
            "+-0"
        );
        assert!(as_f64(&extra_unary(Builtin::Sinh, 710.0)?).is_finite());
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Sinh, 711.0)?), "+inf");
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Cosh, nan)?), "+nan");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Cosh, pos_inf)?),
            "+inf"
        );
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Cosh, neg_inf)?),
            "+inf"
        );
        assert!(as_f64(&extra_unary(Builtin::Cosh, 0.0)?) == 1.0);
        assert!(as_f64(&extra_unary(Builtin::Cosh, neg_zero)?) == 1.0);
        assert!(as_f64(&extra_unary(Builtin::Cosh, -710.0)?).is_finite());
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Cosh, -711.0)?),
            "+inf"
        );
        assert_eq!(&*math_num_text(&special_unary(Builtin::Erf, nan)), "+nan");
        assert_eq!(&*math_num_text(&special_unary(Builtin::Erf, 0.0)), "+0");
        assert_eq!(
            &*math_num_text(&special_unary(Builtin::Erf, neg_zero)),
            "+-0"
        );
        assert!(as_f64(&special_unary(Builtin::Erf, pos_inf)) == 1.0);
        assert!(as_f64(&special_unary(Builtin::Erf, neg_inf)) == -1.0);
        assert_eq!(&*math_num_text(&special_unary(Builtin::Erfc, nan)), "+nan");
        assert!(as_f64(&special_unary(Builtin::Erfc, 0.0)) == 1.0);
        assert!(as_f64(&special_unary(Builtin::Erfc, neg_zero)) == 1.0);
        assert_eq!(
            &*math_num_text(&special_unary(Builtin::Erfc, pos_inf)),
            "+0"
        );
        assert!(as_f64(&special_unary(Builtin::Erfc, neg_inf)) == 2.0);
        Ok(())
    });
}

#[test]
fn delegated_tanh_expm1_nearbyint_rint_and_fma_preserve_jq_edge_contracts() {
    rt::testing::check(|| {
        let nan: f64 = f64::NAN;
        let pos_inf: f64 = f64::INFINITY;
        let neg_inf: f64 = f64::NEG_INFINITY;
        let neg_zero: f64 = -0.0;
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Tanh, nan)?), "+nan");
        assert!(as_f64(&extra_unary(Builtin::Tanh, pos_inf)?) == 1.0);
        assert!(as_f64(&extra_unary(Builtin::Tanh, neg_inf)?) == -1.0);
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Tanh, 0.0)?), "+0");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Tanh, neg_zero)?),
            "+-0"
        );
        assert!(as_f64(&extra_unary(Builtin::Tanh, 1.0e-300)?) == 1.0e-300);
        assert!(as_f64(&extra_unary(Builtin::Tanh, -1.0e-300)?) == -1.0e-300);
        assert!(as_f64(&extra_unary(Builtin::Tanh, 20.0)?) == 1.0);
        assert!(as_f64(&extra_unary(Builtin::Tanh, -20.0)?) == -1.0);
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Expm1, nan)?), "+nan");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Expm1, pos_inf)?),
            "+inf"
        );
        assert!(as_f64(&extra_unary(Builtin::Expm1, neg_inf)?) == -1.0);
        assert_eq!(&*math_num_text(&extra_unary(Builtin::Expm1, 0.0)?), "+0");
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Expm1, neg_zero)?),
            "+-0"
        );
        assert!(as_f64(&extra_unary(Builtin::Expm1, 1.0e-300)?) == 1.0e-300);
        assert!(as_f64(&extra_unary(Builtin::Expm1, -100.0)?) == -1.0);
        assert_eq!(
            &*math_num_text(&extra_unary(Builtin::Expm1, 710.0)?),
            "+inf"
        );
        for &op in [Builtin::Nearbyint, Builtin::Rint].iter() {
            assert_eq!(&*math_num_text(&extra_unary(op, nan)?), "+nan");
            assert_eq!(&*math_num_text(&extra_unary(op, pos_inf)?), "+inf");
            assert_eq!(&*math_num_text(&extra_unary(op, neg_inf)?), "+-inf");
            assert_eq!(&*math_num_text(&extra_unary(op, 0.0)?), "+0");
            assert_eq!(&*math_num_text(&extra_unary(op, neg_zero)?), "+-0");
            assert_eq!(&*math_num_text(&extra_unary(op, 0.5)?), "+0");
            assert_eq!(&*math_num_text(&extra_unary(op, -0.5)?), "+-0");
            assert_eq!(
                &*math_num_text(&extra_unary(op, 0.49999999999999994)?),
                "+0"
            );
            assert!(as_f64(&extra_unary(op, 1.5)?) == 2.0);
            assert!(as_f64(&extra_unary(op, 2.5)?) == 2.0);
            assert!(as_f64(&extra_unary(op, -1.5)?) == -2.0);
            assert!(as_f64(&extra_unary(op, -2.5)?) == -2.0);
            assert!(as_f64(&extra_unary(op, 4503599627370497.0)?) == 4503599627370497.0);
        }
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(nan),
                &number_of(1.0),
                &number_of(0.0)
            )?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(1.0),
                &number_of(nan),
                &number_of(0.0)
            )?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(1.0),
                &number_of(2.0),
                &number_of(nan)
            )?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(pos_inf),
                &number_of(0.0),
                &number_of(1.0)
            )?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(pos_inf),
                &number_of(1.0),
                &number_of(neg_inf)
            )?),
            "+nan"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(pos_inf),
                &number_of(1.0),
                &number_of(pos_inf)
            )?),
            "+inf"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(1.0e308),
                &number_of(2.0),
                &number_of(neg_inf)
            )?),
            "+-inf"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(neg_zero),
                &number_of(1.0),
                &number_of(neg_zero)
            )?),
            "+-0"
        );
        assert_eq!(
            &*math_num_text(&fma_value(
                &number_of(neg_zero),
                &number_of(1.0),
                &number_of(0.0)
            )?),
            "+0"
        );
        assert!(
            as_f64(&fma_value(
                &number_of(0.1),
                &number_of(10.0),
                &number_of(-1.0)
            )?) == 5.551115123125783e-17
        );
        assert!(
            as_f64(&fma_value(
                &number_of(1.0e308),
                &number_of(2.0),
                &number_of(-1.0e308)
            )?) == 1.0e308
        );
        Ok(())
    });
}

pub(crate) fn test_regex_cache_slot(pat: &str) -> Result<Vec<RegexCacheEntry>, Fault> {
    let plan: RegexPlan = regex_plan(
        Builtin::Test,
        &Value::Str(Str::new()),
        &Value::Str(rt::owned(&pat)),
        &Value::Null,
    )?;
    Ok(vec![RegexCacheEntry {
        pattern: rt::owned(&pat),
        flags: Str::new(),
        plan,
    }])
}

#[test]
fn regex_cache_evicts_least_recently_used_entry_and_preserves_recency_order() {
    rt::testing::check(|| {
        let mut cache: Vec<Vec<RegexCacheEntry>> = Vec::new();
        for i in 0..32u64 {
            regex_cache_put(&mut cache, test_regex_cache_slot(&rt::text(&[&"p", &i]))?);
        }
        assert_eq!(cache.len() as u64, 32);
        // Promote LRU (p0) and a middle entry (p15); remaining slots must stay in recency order.
        let Some(s0) = regex_cache_take(&mut cache, "p0", "") else {
            assert!(false);
            return Ok(());
        };
        regex_cache_put(&mut cache, s0);
        let Some(s15) = regex_cache_take(&mut cache, "p15", "") else {
            assert!(false);
            return Ok(());
        };
        regex_cache_put(&mut cache, s15);
        assert_eq!(&*cache[0][0].pattern, "p1");
        assert_eq!(&*cache[30][0].pattern, "p0");
        assert_eq!(&*cache[31][0].pattern, "p15");
        // Two misses evict p1 then p2 — never p32 (the previous MRU entry).
        regex_cache_put(&mut cache, test_regex_cache_slot("p32")?);
        assert_eq!(cache.len() as u64, 32);
        assert_eq!(&*cache[0][0].pattern, "p2");
        assert_eq!(&*cache[31][0].pattern, "p32");
        regex_cache_put(&mut cache, test_regex_cache_slot("p33")?);
        assert_eq!(cache.len() as u64, 32);
        assert_eq!(&*cache[0][0].pattern, "p3");
        assert_eq!(&*cache[30][0].pattern, "p32");
        assert_eq!(&*cache[31][0].pattern, "p33");
        assert!(matches!(regex_cache_take(&mut cache, "p1", ""), None));
        assert!(matches!(regex_cache_take(&mut cache, "p2", ""), None));
        // Filling 32 fresh patterns evicts every older entry (no pinned middle slots).
        for i in 0..32u64 {
            regex_cache_put(&mut cache, test_regex_cache_slot(&rt::text(&[&"q", &i]))?);
        }
        assert_eq!(cache.len() as u64, 32);
        assert_eq!(&*cache[0][0].pattern, "q0");
        assert_eq!(&*cache[31][0].pattern, "q31");
        assert!(matches!(regex_cache_take(&mut cache, "p3", ""), None));
        assert!(matches!(regex_cache_take(&mut cache, "p31", ""), None));
        Ok(())
    });
}

#[test]
fn w33bjq_regex_normalize_handles_duplicate_capture_names_colliding_with_generated_gn_and_reverse_backrefs()
 {
    rt::testing::check(|| {
        let f1 = re_form("(?<a>)(?<a>)(?<g0>)\\k<a>", "")?;
        assert!(!f1.pattern.contains("(?<g0>)(?<g0>)"));
        assert!(f1.pattern.contains("(?<g1>)"));
        assert!(f1.pattern.ends_with("(?:\\k<g1>|\\k<a>)"));
        assert!(f1.renamed.get_cloned(&Str::lit("g1")) == Some(Str::lit("a")));
        assert!(matches!(f1.renamed.get_cloned(&Str::lit("a")), None));
        let _ = re_form("\\g<fwd>(?<fwd>x)", "")?;
        assert!(matches!(re_form("\\g<nope>", ""), Err(_)));
        // W1470: generated gN names must avoid (?P<g0>...) and verbatim backref syntaxes like \k'g0'.
        let f2 = re_form("(?<a>y)(?<a>z)(?P<g0>x)", "")?;
        assert!(!f2.pattern.contains("(?<g0>") && f2.pattern.contains("(?<g1>z)"));
        assert!(f2.renamed.get_cloned(&Str::lit("g1")) == Some(Str::lit("a")));
        let f3 = re_form("(?<a>x)(?<a>y)\\k'g0'", "")?;
        assert!(!f3.pattern.contains("(?<g0>") && f3.pattern.contains("(?<g1>y)"));
        let f4 = re_form("(?<a>y)(?|(?P<g0>x)|(?<a>z))", "")?;
        assert!(!f4.pattern.contains("(?<g0>") && f4.pattern.contains("(?<g1>z)"));
        assert!(matches!(f4.renamed.get_cloned(&Str::lit("g0")), None));
        Ok(())
    });
}

#[test]
fn regex_builtins_keep_oniguruma_literal_braces_after_b() {
    rt::testing::check(|| {
        check_eval(&[
            (
                Str::from(r#"test("\\b{start}foo")"#),
                Str::from(r#""foo""#),
                Str::lit("false"),
            ),
            (
                Str::from(r#"match("\\b{start}").string"#),
                Str::from(r#""a{start}""#),
                Str::from(r#""{start}""#),
            ),
            (
                Str::from(r#"match("\\b{end}").string"#),
                Str::from(r#""a{end}""#),
                Str::from(r#""{end}""#),
            ),
            (
                Str::from(r#"match("\\b{start-half}").string"#),
                Str::from(r#""a{start-half}""#),
                Str::from(r#""{start-half}""#),
            ),
            (
                Str::from(r#"match("\\b{end-half}").string"#),
                Str::from(r#""a{end-half}""#),
                Str::from(r#""{end-half}""#),
            ),
            (
                Str::from(r#"test("[a[]\\b{start}")"#),
                Str::from(r#""a{start}""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("\\b{start}[a[]")"#),
                Str::from(r#""a{start}a""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("\\\\b{start}")"#),
                Str::from(r#""\\b{start}""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("\\Q\\b{start}\\E")"#),
                Str::from(r#""\\b{start}""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("(?x)\\b{start}foo")"#),
                Str::from(r#""foo""#),
                Str::lit("false"),
            ),
            (
                Str::from(r#"match("(?x)\\b{start}").string"#),
                Str::from(r#""a{start}""#),
                Str::from(r#""{start}""#),
            ),
            (
                Str::from(r#"test("\\b{start-ha\\lf}foo")"#),
                Str::from(r#""foo""#),
                Str::lit("false"),
            ),
            (
                Str::from(r#"match("\\b{start-ha\\lf}").string"#),
                Str::from(r#""a{start-half}""#),
                Str::from(r#""{start-half}""#),
            ),
            (
                Str::from(r#"test("(?#\\)[)\\b{start}")"#),
                Str::from(r#""a{start}""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("[a[:b]]foo\\b{start}")"#),
                Str::from(r#""a]foo{start}""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("[a[:b]]\\b{start}foo")"#),
                Str::from(r#"":foo""#),
                Str::lit("false"),
            ),
            (
                Str::from(r#"test("(?x)[[a]#]\\b{start}")"#),
                Str::from(r#""a""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("(?x)[[a]#]\\b{start}foo")"#),
                Str::lit("\"#foo\""),
                Str::lit("false"),
            ),
            (
                Str::from(r#"test("(?#\\b{start})foo")"#),
                Str::from(r#""foo""#),
                Str::lit("true"),
            ),
            (
                Str::from(r#"test("(?x)a # \\b{start}")"#),
                Str::from(r#""a""#),
                Str::lit("true"),
            ),
        ])?;
        Ok(())
    });
}

#[test]
fn map_values_takes_the_first_output_of_its_filter_and_never_evaluates_past_it() {
    rt::testing::check(|| {
        check_eval(&[
            (
                Str::lit("{a:1, b:2} | map_values(range(1000000000))"),
                Str::lit("null"),
                Str::lit("{\"a\":0,\"b\":0}"),
            ),
            (
                Str::lit("map_values(empty)"),
                Str::lit("{\"a\":1,\"b\":2}"),
                Str::lit("{}"),
            ),
            (
                Str::lit("map_values(empty)"),
                Str::lit("[1,2]"),
                Str::lit("[]"),
            ),
            (
                Str::lit("map_values(1, 2)"),
                Str::lit("{\"a\":0,\"b\":0}"),
                Str::lit("{\"a\":1,\"b\":1}"),
            ),
            (
                Str::lit("map_values(., error(\"x\"))"),
                Str::lit("[1,2]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("map_values(if . == 1 then empty else ., error(\"x\") end)"),
                Str::lit("{\"a\":1,\"b\":2,\"c\":3}"),
                Str::lit("{\"b\":2,\"c\":3}"),
            ),
            (
                Str::lit("map_values(first(repeat(.)))"),
                Str::lit("[1,2]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("map_values(repeat(range(1; infinite)))"),
                Str::lit("[1,2]"),
                Str::lit("[1,1]"),
            ),
            (
                Str::lit("map_values(repeat(range(1; infinite)))"),
                Str::lit("{\"a\":1,\"b\":2}"),
                Str::lit("{\"a\":1,\"b\":1}"),
            ),
            (
                Str::lit("map_values(select(. > 1))"),
                Str::lit("{\"a\":1,\"b\":2}"),
                Str::lit("{\"b\":2}"),
            ),
            (
                Str::lit("walk(if type == \"number\" then ., error(\"x\") else . end)"),
                Str::lit("{\"a\":1}"),
                Str::lit("{\"a\":1}"),
            ),
            (
                Str::lit("walk(if type == \"number\" then ., . + 10 else . end)"),
                Str::lit("[[1,2],[3]]"),
                Str::lit("[[1,11,2,12],[3,13]]"),
            ),
            (
                Str::lit("walk(if type == \"array\" then ., . else . end)"),
                Str::lit("{\"a\":[[1,2]]}"),
                Str::lit("{\"a\":[[1,2],[1,2]]}"),
            ),
            (
                Str::lit(
                    "reduce range(100) as $_ ([1,2]; [.]) | walk(if type == \"number\" then ., . + 10 else . end) | getpath([range(100) | 0])",
                ),
                Str::lit("null"),
                Str::lit("[1,11,2,12]"),
            ),
            (
                Str::lit(
                    "reduce range(100) as $_ (1; {a: .}) | walk(if type == \"number\" then ., error(\"x\") else . end) | getpath([range(100) | \"a\"])",
                ),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("try map_values(error(\"x\"), 1) catch ."),
                Str::lit("[1]"),
                Str::lit("\"x\""),
            ),
        ])?;
        {
            let _layer_38 = rt::sys::MemFs::provide();
            let _layer_39 = rt::sys::stdio::Capture::provide();
            let _layer_40 = StdioTestHost::provide();

            let (rc, out, err) = cli_stdio_text(
                "7\n8\n9\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[[1,2]|map_values(repeat(.,input)),[inputs]]"),
                ],
            )?;
            assert!(rc == 0 && out == "[[1,2],[7,8,9]]\n" && err == "");
            let (prc, pout, perr) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit(
                        "[first({a:1,b:2} as {(\"a\",\"b\"):$x,(input):$y} | [$x,$y]),[inputs]]",
                    ),
                ],
            )?;
            assert!(prc == 0 && pout == "[[1,1],[\"b\"]]\n" && perr == "");
            let (krc, kout, kerr) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[first({a:1,b:2} as {(input,input):$x} | $x),[inputs]]"),
                ],
            )?;
            assert!(krc == 0 && kout == "[1,[\"b\"]]\n" && kerr == "");
            let (frc, fout, ferr) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit(
                        "[first(foreach {a:1,b:2} as {(\"a\",\"b\"):$x,(input):$y} (null; [$x,$y])),[inputs]]",
                    ),
                ],
            )?;
            assert!(frc == 0 && fout == "[[1,1],[\"b\"]]\n" && ferr == "");
            let (path_rc, path_out, path_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[first(path(. as {(\"a\",\"b\"):$x,(input):$y} | .) | 1),[inputs]]"),
                ],
            )?;
            assert!(path_rc == 0 && path_out == "[1,[\"b\"]]\n" && path_err == "");
            let (fu_rc, fu_out, fu_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[first(foreach {a:1,b:2} as {(input):$x} (0; ($x,input))),[inputs]]"),
                ],
            )?;
            assert!(fu_rc == 0 && fu_out == "[1,[\"b\"]]\n" && fu_err == "");
            let (fe_rc, fe_out, fe_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit(
                        "[foreach {a:1,b:2} as {(input):$x} ?// {b:$x} (0; if $x==1 then (1,input) else .+$x end; if $x==1 then error(\"e\") else . end),[inputs]]",
                    ),
                ],
            )?;
            assert!(fe_rc == 0 && fe_out == "[3,[\"b\"]]\n" && fe_err == "");
            let (fi_rc, fi_out, fi_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[first(foreach {a:1,b:2} as {(input):$x} ((0,input); $x)),[inputs]]"),
                ],
            )?;
            assert!(fi_rc == 0 && fi_out == "[1,[\"b\"]]\n" && fi_err == "");
            let (ri_rc, ri_out, ri_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[first(reduce {a:1,b:2} as {(input):$x} ((0,1); $x)),[inputs]]"),
                ],
            )?;
            assert!(ri_rc == 0 && ri_out == "[1,[\"b\"]]\n" && ri_err == "");
            let (ro_rc, ro_out, ro_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n\"c\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[reduce 1 as $x ((0, input); [., input])]"),
                ],
            )?;
            assert!(ro_rc == 0 && ro_out == "[[0,\"a\"],[\"b\",\"c\"]]\n" && ro_err == "");
            let (re_rc, re_out, re_err) = cli_stdio_text(
                "\"a\"\n\"b\"\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("[try (reduce 1 as $x ((0, input); error(\"e\"))) catch ., [inputs]]"),
                ],
            )?;
            assert!(re_rc == 0 && re_out == "[\"e\",[\"a\",\"b\"]]\n" && re_err == "");
            Ok(())
        }
    });
}
