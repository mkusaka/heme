use crate::support::*;
use heme_jq::math;
use heme_jq::regex::{Cache, Entry, compile, re_form};

fn extra_unary(op: Op, x: f64) -> Result<Value, Fault> {
    Ok(math::unary(op, &Value::Num(x))?)
}

fn special_unary(op: Op, x: f64) -> Value {
    extra_unary(op, x).unwrap()
}

fn fma_value(a: Value, b: Value, c: Value) -> Result<Value, Fault> {
    Ok(math::fma(&a, &b, &c)?)
}

fn as_f64(v: Value) -> f64 {
    v.as_f64().unwrap()
}

/// Blood's spelling of a computed number that is not finite, or zero.
fn math_num_text(v: Value) -> String {
    let x = as_f64(v);
    if x.is_nan() {
        "+nan".into()
    } else {
        format!("+{x}")
    }
}

fn test_regex_cache_slot(pat: &str) -> Result<Entry, Fault> {
    Ok(Entry {
        pattern: pat.into(),
        flags: String::new(),
        plan: compile(pat, "")?.into(),
    })
}

#[test]
fn jq_1_7_1_trusts_all_eight_strftime_fields_and_bounds_checks_the_tables() {
    big(|| {
        assert!(
            r2_msg(r#"[1970,0,1,0,0,0] | strftime("%A %j")"#, "null")
                == "strftime/1 requires parsed datetime inputs"
        );
        assert!(
            r2_run(r#"[1970,0,1,0,0,0,4,0] | strftime("%A %j")"#, "null")? == r#""Thursday 001""#
        );
        assert!(
            r2_run(r#"[2020,13,1,0,0,0,0,0] | strftime("%F %a %b %j")"#, "null")?
                == r#""2020-14-01 Sun ? 001""#
        );
        assert!(r2_run(r#"[2020,0,1,0,0,0,9,999] | strftime("%a %j")"#, "null")? == r#""? 1000""#);
        assert!(
            r2_run(r#"[2020,0,1,25,61,61,0,0] | strftime("%F %T")"#, "null")?
                == r#""2020-01-01 25:61:61""#
        );
        assert!(
            r2_run(r#"[-1,0,1,0,0,0,0,0] | strftime("%D %y %Y")"#, "null")?
                == r#""01/01/99 99 -1""#
        );
        assert!(
            r2_run(r#"[-100,0,1,0,0,0,0,0] | strftime("%D %Y")"#, "null")? == r#""01/01/00 -100""#
        );
        assert!(r2_run(r#""bad" | strftime(empty)"#, "null")? == "");
        assert!(r2_msg(r#"0 | strftime("")"#, "null") == "strftime/1: unknown system failure");
        assert!(r2_fault("[1970,0,1,0,0,0] | strftime(1)", "null").kind == Kind::Runtime);
        assert!(
            r2_msg("[1969,11,31,23,59,59,3,364] | mktime", "null")
                == "invalid gmtime representation"
        );
        Ok(())
    })
}

#[test]
fn strftime_applies_padding_flags_and_widths_to_entire_fields() {
    big(|| {
        assert!(
            r2_run(r#"1425599621 | strftime("%-m/%-d/%Y %-I:%M %p")"#, "null")?
                == r#""3/5/2015 11:53 PM""#
        );
        assert!(
            r2_run(
                r#""3/5/2015" | strptime("%-_0^#4m/%-d/%Y") | strftime("%F")"#,
                "null"
            )? == r#""2015-03-05""#
        );
        assert!(
            r2_run(
                r#"0 | strftime("%-j|%-H:%-M:%-S|%_d|%0e|%-k|%0l|%_0d|%0_d")"#,
                "null"
            )? == r#""1|0:0:0| 1|01|0|12|01| 1""#
        );
        assert!(
            r2_run(
                r#"0 | strftime("%4d|%_4d|%-4d|%1j|%06Y|%5a|%09B|%12F|%3s")"#,
                "null"
            )? == r#""0001|   1|   1|001|001970|  Thu|00January|  1970-01-01|  0""#
        );
        assert!(
            r2_run(r#"[-1,0,1,0,0,0,0,0] | strftime("%05Y|%_5Y")"#, "null")? == r#""-0001|   -1""#
        );
        assert!(
            r2_run(
                r#"[500,0,-1,0,0,0,0,-2] | strftime("%C|%02C|%e|%j")"#,
                "null"
            )? == r#""5|05|-1|-01""#
        );
        assert!(r2_run(r#"0 | strftime("%-z|%_z|%4z")"#, "null")? == r#""+0|+   0|   +0000""#);
        Ok(())
    })
}

#[test]
fn strftime_changes_case_by_directive_and_preserves_unknown_and_incomplete_formats() {
    big(|| {
        assert!(
            r2_run(r#"0 | strftime("%^A %#b %_0^#6h %#p %^P %#Z %^c")"#, "null")?
                == r#""THURSDAY JAN 000JAN am am utc THU JAN  1 00:00:00 1970""#
        );
        assert!(
            r2_run(
                r#"[1970,0,1,2,3,4,4,0] | strflocaltime("%-I:%_M:%03S %#p")"#,
                "null"
            )? == r#""2: 3:004 am""#
        );
        assert!(
            r2_run(r#"(-1) | strftime("%05s|%^#p|%^#Z|%5λ")"#, "null")?
                == r#""000-1|pm|utc|  %5λ""#
        );
        assert!(
            r2_run(r#"0 | strftime("λ%%-m %_Q %^q %_5")"#, "null")? == r#""λ%-m %_Q %^Q   %_5""#
        );
        Ok(())
    })
}

#[test]
fn strftime_applies_flags_before_glibc_c_locale_modifiers() {
    big(|| {
        assert!(r2_run(r#"1425599621 | strftime("%Ey|%Od|%-Om")"#, "null")? == r#""15|05|3""#);
        assert!(
            r2_run(
                r#"1425599621 | strftime("%05Od|%^Ey|%^Ec|%Oe|%OZ")"#,
                "null"
            )? == r#""00005|15|THU MAR  5 23:53:41 2015| 5|UTC""#
        );
        assert!(
            r2_run(
                r#"1425599621 | strftime("%Ea|%Oa|%OY|%5Ed|%^Ed|%#Ea|%#Eb|%#Eh|%5O")"#,
                "null"
            )? == r#""%Ea|%Oa|%OY| %5Ed|%^ED|%#Ea|%#EB|%#EH|  %5O""#
        );
        Ok(())
    })
}

#[test]
fn strftime_measures_the_host_zone_name_in_bytes() {
    big(|| {
        // A zone file with one type, at offset zero, whose name is not ASCII.
        let mut zone = b"TZif".to_vec();
        zone.resize(32, 0);
        for n in [0u32, 1, 3] {
            zone.extend(n.to_be_bytes());
        }
        zone.extend([0; 6]);
        zone.extend("λ\0".bytes());
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("zone");
        std::fs::write(&path, zone)?;
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_hjq"))
            .args(["-n", r#"0 | strftime("%2Z|%5Z")"#])
            .env("TZ", path)
            .output()?;
        assert!(String::from_utf8(out.stdout).unwrap() == "\"λ|   λ\"\n");
        Ok(())
    })
}

#[test]
fn strftime_stops_scanning_and_sizing_the_format_at_the_first_nul() {
    big(|| {
        assert!(r2_run(r#"0 | strftime("a\u0000%105d")"#, "null")? == r#""a""#);
        assert!(
            r2_msg(r#"0 | strftime("%105d\u0000xyz")"#, "null")
                == "strftime/1: unknown system failure"
        );
        Ok(())
    })
}

#[test]
fn strftime_rejects_widths_that_exceed_jq_s_output_buffer() {
    big(|| {
        assert!(r2_run(r#"0 | strftime("%104d") | length"#, "null")? == "104");
        assert!(r2_msg(r#"0 | strftime("%105d")"#, "null") == "strftime/1: unknown system failure");
        assert!(
            r2_msg(r#"0 | strftime("%9999999999999999999999999d")"#, "null")
                == "strftime/1: unknown system failure"
        );
        assert!(r2_msg(r#"0 | strftime("%52z")"#, "null") == "strftime/1: unknown system failure");
        assert!(
            r2_msg(r#"0 | strftime("%60d%60m")"#, "null") == "strftime/1: unknown system failure"
        );
        Ok(())
    })
}

#[test]
fn r2_gmtime_mktime_and_strftime_refuse_seconds_with_no_32_bit_year() {
    big(|| {
        assert!(r2_run("0 | gmtime", "null")? == "[1970,0,1,0,0,0,4,0]");
        assert!(r2_run("1.9 | gmtime", "null")? == "[1970,0,1,0,0,1.9,4,0]");
        assert!(r2_run("(-1.5) | gmtime", "null")? == "[1969,11,31,23,59,59.5,3,364]");
        assert!(r2_run("253402300799 | gmtime", "null")? == "[9999,11,31,23,59,59,5,364]");
        // jq 1.7.1 reports `error converting number of seconds since epoch to datetime` here; a
        // wrapping or trapping i64 conversion is what this pins against.
        assert!(r2_fault("1e18 | gmtime", "null").kind == Kind::Runtime);
        assert!(r2_fault("1e17 | gmtime", "null").kind == Kind::Runtime);
        assert!(
            r2_msg("1e18 | gmtime", "null")
                == "error converting number of seconds since epoch to datetime"
        );
        assert!(r2_fault(r#"(1e18) | strftime("%Y")"#, "null").kind == Kind::Runtime);
        assert!(r2_fault("[-1e18,0,1,0,0,0,0,0] | mktime", "null").kind == Kind::Runtime);
        assert!(r2_fault("[1e18,0,1,0,0,0,0,0] | mktime", "null").kind == Kind::Runtime);
        assert!(r2_fault("[2020,0,1,1e18,0,0,0,0] | mktime", "null").kind == Kind::Runtime);
        assert!(r2_fault("[2020,0,1,0,0,1e18,0,0] | mktime", "null").kind == Kind::Runtime);
        assert!(r2_msg("null | mktime", "null") == "mktime requires array inputs");
        assert!(r2_run("[2023,12,1,0,0,0,0,0] | mktime", "null")? == "1704067200");
        assert!(
            r2_msg("[2020,13,1,0,0,0] | mktime", "null")
                == "mktime requires parsed datetime inputs"
        );
        assert!(r2_run("[2020,13,1,0,0,0,0,0] | mktime", "null")? == "1612137600");
        Ok(())
    })
}

#[test]
fn r2_flatten_keeps_objects_inside_arrays_and_follows_jq_s_float_depths() {
    big(|| {
        assert!(
            r2_run(r#"[[1,[2]],{"a":{"b":1}}] | flatten"#, "null")? == r#"[1,2,{"a":{"b":1}}]"#
        );
        assert!(r2_run(r#"[[{"a":1}]] | flatten"#, "null")? == r#"[{"a":1}]"#);
        assert!(r2_run(r#"{"a":{"b":1},"c":[2]} | flatten"#, "null")? == r#"[{"b":1},2]"#);
        assert!(r2_run("[[1,[2]]] | flatten(0)", "null")? == "[[1,[2]]]");
        assert!(r2_run("[[1,[2]]] | flatten(1)", "null")? == "[1,[2]]");
        assert!(r2_run("[[1,[2]]] | flatten(0.5)", "null")? == "[1,2]");
        assert!(r2_run("[[1,[[2]]]] | flatten(1.5)", "null")? == "[1,2]");
        assert!(r2_run("[[[1]]] | flatten(0.9)", "null")? == "[1]");
        assert!(r2_run("[[1,[[2]]]] | flatten(infinite)", "null")? == "[1,2]");
        assert!(r2_run("[[1,[[2]]]] | flatten(1e30)", "null")? == "[1,2]");
        // jq orders NaN below every number, so a NaN depth is the negative-depth error.
        assert!(r2_msg("[[1]] | flatten(nan)", "null") == "flatten depth must not be negative");
        assert!(r2_msg("[[1]] | flatten(-1)", "null") == "flatten depth must not be negative");
        assert!(r2_run("[[1]] | flatten(empty)", "null")? == "");
        Ok(())
    })
}

#[test]
fn r2_any_and_all_read_every_condition_output_and_stop_infinite_generators() {
    big(|| {
        // `all` needs EVERY condition output truthy: `(true, false)` is false.
        assert!(r2_run("[1] | all((true,false))", "null")? == "false");
        assert!(r2_run("[1] | all(.[]; (true,false))", "null")? == "false");
        assert!(r2_run("[1] | all(.[]; (true,true))", "null")? == "true");
        assert!(r2_run("[1] | any((true,false))", "null")? == "true");
        // jq's `isempty(gen|cond or empty)` stops the generator at the first decision, so an
        // infinite or huge generator answers instead of running out.
        assert!(r2_run("any(repeat(true); .)", "null")? == "true");
        assert!(r2_run("any(recurse(.+1); . > 3)", "0")? == "true");
        assert!(r2_run("any((true, 1/0); .)", "null")? == "true");
        assert!(r2_run("all((false, 1/0); .)", "null")? == "false");
        assert!(r2_run("2 | IN(2, 1/0)", "null")? == "true");
        assert!(r2_run("[1,2] | IN(.[]; 2)", "null")? == "true");
        assert!(r2_fault("null | IN(1/0; 1)", "null").kind == Kind::Runtime);
        // The second filter of `IN/2` runs first: an empty one never evaluates the source.
        assert!(r2_run("null | IN(1/0; empty)", "null")? == "false");
        assert!(r2_run("[1,2,3] | all(.[]; empty)", "null")? == "true");
        assert!(r2_run("[1,2,3] | any(.[]; empty)", "null")? == "false");
        Ok(())
    })
}

#[test]
fn r2_getpath_and_setpath_handle_nan_slices_the_index_cap_and_argument_order() {
    big(|| {
        assert!(r2_run("[10,20] | getpath([nan])", "null")? == "null");
        assert!(r2_run("null | getpath([nan])", "null")? == "null");
        assert!(r2_fault(r#"{"a":1} | getpath([nan])"#, "null").kind == Kind::Runtime);
        assert!(
            r2_msg("null | setpath([nan]; 1)", "null") == "Cannot set array element at NaN index"
        );
        assert!(
            r2_msg("[1,2] | setpath([nan]; 1)", "null") == "Cannot set array element at NaN index"
        );
        // jq 1.7.1 segfaults on an enormous index; bjq refuses it instead of allocating.
        assert!(r2_msg("null | setpath([1e18]; 1)", "null") == "Array index too large");
        assert!(r2_msg("null | setpath([536870912]; 1)", "null") == "Array index too large");
        // Slice elements are `{"start": .., "end": ..}` with both members required; end rounds up.
        assert!(r2_run(r#"[1,2,3,4] | getpath([{"start":1,"end":3}])"#, "null")? == "[2,3]");
        assert!(r2_run(r#"[1,2,3] | getpath([{"start":1.9,"end":2.1}])"#, "null")? == "[2,3]");
        assert!(r2_fault(r#"[1,2,3] | getpath([{"start":1}])"#, "null").kind == Kind::Runtime);
        assert!(r2_run(r#"[1,2,3] | getpath([{"start":null,"end":null}])"#, "null")? == "[1,2,3]");
        assert!(r2_run(r#"[1,2,3,4] | setpath([{"start":1,"end":3}]; [9])"#, "null")? == "[1,9,4]");
        assert!(
            r2_run(r#"[1,2,3] | setpath([{"start":1,"end":1}]; [9,8])"#, "null")? == "[1,9,8,2,3]"
        );
        assert!(r2_run(r#"[1,2,3] | setpath([{"start":3,"end":1}]; [9])"#, "null")? == "[1,2,3,9]");
        assert!(r2_run(r#"[1,2,3,4] | delpaths([[{"start":1,"end":3}]])"#, "null")? == "[1,4]");
        // Both argument filters run; only the pairs they make are written, values outer.
        assert!(r2_run("null | setpath(123; empty)", "null")? == "");
        assert!(r2_run("null | setpath([1]; 1,2)", "null")? == "[null,1]\n[null,2]");
        assert!(r2_fault("null | setpath(empty; 1/0)", "null").kind == Kind::Runtime);
        assert!(
            r2_msg("[1,2,3] | setpath([-5]; 1)", "null") == "Out of bounds negative array index"
        );
        Ok(())
    })
}

#[test]
fn r2_fmod_is_exact_and_the_math_pair_order_follows_jq() {
    big(|| {
        assert!(r2_run("fmod(1e20; 3)", "null")? == "1");
        assert!(r2_run("fmod(1e308; 1e-10)", "null")? == "8.242447678659312e-11");
        assert!(r2_run("fmod(1e-10; 1e308)", "null")? == "1e-10");
        assert!(r2_run("fmod(7;3), fmod(-7;3), fmod(7;-3)", "null")? == "1\n-1\n1");
        assert!(r2_run("fmod(1;0)", "null")? == "null");
        assert!(r2_run(r#"pow("bad"; empty)"#, "null")? == "");
        assert!(r2_run("pow(2; empty)", "null")? == "");
        assert!(r2_run("pow(empty; 2)", "null")? == "");
        assert!(r2_run("pow(2,3; 2)", "null")? == "4\n9");
        Ok(())
    })
}

#[test]
fn r2_stderr_and_halt_error_write_jq_s_exact_bytes_and_exit_codes() {
    big(|| {
        assert!(r2_diag("null | stderr", "null")? == "null");
        assert!(r2_diag(r#""a" | stderr"#, "null")? == "a");
        assert!(r2_diag("123 | stderr", "null")? == "123");
        assert!(r2_run("null | stderr", "null")? == "null");
        // halt_error: a string raw with no newline, null nothing, anything else JSON plus newline.
        assert!(r2_diag("null | halt_error", "null")? == "");
        assert!(r2_diag("123 | halt_error", "null")? == "123\n");
        assert!(r2_diag(r#"{"a":1} | halt_error"#, "null")? == "{\"a\":1}\n");
        assert!(r2_diag(r#""oops" | halt_error"#, "null")? == "oops");
        assert!(r2_diag(r#""x" | halt_error(7)"#, "null")? == "x");
        assert!(halt_status("5 | halt_error(-1)", "null") == 0);
        assert!(halt_status("5 | halt_error(nan)", "null") == 0);
        assert!(halt_status("5 | halt_error(1e18)", "null") == 0);
        assert!(halt_status("5 | halt_error(256)", "null") == 0);
        assert!(halt_status("5 | halt_error(3.7)", "null") == 3);
        assert!(halt_status(r#""x" | halt_error(7)"#, "null") == 7);
        assert!(halt_status("null | halt_error", "null") == 5);
        Ok(())
    })
}

#[test]
fn r2_raw_input_propagates_halt_and_flushes_diagnostics_at_each_boundary() {
    big(|| {
        // Raw input must let a Halt escape unwrapped: `-R 'halt'` is a clean exit 0, not a
        // per-line runtime error.
        let mut ctx = make_test_ctx("halt")?;
        let f = Fault::from(ctx.deliver(Value::from("a")).unwrap_err());
        assert!(f.kind == Kind::Halt && f.code() == 0);
        assert!(cli_text("a", ["-Rc", "halt"])? == (0, String::new(), String::new()));

        let mut ctx = make_test_ctx(r#"halt_error(7)"#)?;
        let f = Fault::from(ctx.deliver(Value::Null).unwrap_err());
        assert!(f.kind == Kind::Halt && f.code() == 7);
        // The port writes a diagnostic to stderr at once instead of queueing it.
        assert!(
            cli_text("a", ["-Rc", r#""boom" | halt_error(7)"#])?
                == (7, String::new(), "boom".into())
        );
        Ok(())
    })
}
#[test]
fn r2_raw_input_halt_and_halt_error_end_to_end() {
    big(|| {
        assert!(cli_text("a\nb\n", ["-R", "-c", "halt"])? == (0, String::new(), String::new()));
        // `halt_error` exits with its code and makes no value; its payload goes straight to
        // descriptor 2 (pinned byte-for-byte at the eval level above).
        let (rc, out, _) = cli_text("a\nb\n", ["-R", "-c", "halt_error(7)"])?;
        assert!(rc == 7 && out == "");
        // A halt on the first line stops the run even when each line would answer.
        let (rc, out, _) = cli_text(
            "a\nb\n",
            ["-R", "-c", r#"if . == "a" then halt else . end"#],
        )?;
        assert!(rc == 0 && out == "");
        Ok(())
    })
}

#[test]
fn a_generator_failure_keeps_diagnostics_queued_by_earlier_documents() {
    big(|| {
        // `debug` of the earlier document stands in for the entry the original queues by hand.
        let (rc, out, err) = cli_text(
            r#""earlier" 1"#,
            ["-c", r#"debug | if . == 1 then ., (1/0) else empty end"#],
        )?;
        assert!(rc == 5);
        // The prefix written before the fault stays, and both diagnostics are there.
        assert!(out == "1\n");
        assert!(err.starts_with("[\"DEBUG:\",\"earlier\"]\n[\"DEBUG:\",1]\njq: error"));
        Ok(())
    })
}

#[test]
fn r2_streaming_tables_keep_generators_streaming() {
    big(|| {
        {
            // skip: the dropped values are never materialized, and the rest streams.
            assert!(r2_run("[limit(2; skip(1; range(1000000000)))]", "null")? == "[1,2]");
            assert!(r2_run("[limit(3; skip(2; repeat(1)))]", "null")? == "[1,1,1]");
            assert!(r2_run("[skip(2; 1,2,3)]", "null")? == "[3]");
            // A multi-valued truthy predicate descends a node once per truthy output.
            assert!(
                r2_run(r#"{"a":1} | [recurse(.[]?; true,true)]"#, "null")? == r#"[{"a":1},1,1]"#
            );
            assert!(
                r2_run(r#"{"a":{"b":1}} | [recurse(.[]?; true,true)]"#, "null")?
                    == r#"[{"a":{"b":1}},{"b":1},1,1,{"b":1},1,1]"#
            );
            assert!(r2_run(r#"{"a":1} | [paths(true,true)]"#, "null")? == r#"[["a"],["a"]]"#);
            assert!(r2_run(r#"{"a":[1,2]} | [limit(2; paths)]"#, "null")? == r#"[["a"],["a",0]]"#);
            // JOIN's index filter runs first: an empty index makes the whole call empty.
            assert!(r2_run("5 | JOIN(empty; .id)", "null")? == "");
            assert!(r2_run("5 | [JOIN(empty; .id)]", "null")? == "[]");
            // Under -s a bare recurse/paths/skip/JOIN is a generator root, so it streams its values.
            assert!(run_slurp_stream("recurse", "[1,2]\n")? == "[[1,2]]\n[1,2]\n1\n2\n");
            assert!(run_slurp_stream("paths", "[1,2]\n")? == "[0]\n[0,0]\n[0,1]\n");
            assert!(run_slurp_stream("skip(1; .[])", "[1,2]\n")? == "");
            assert!(run_slurp_stream("[.[] | recurse]", "[1,2]\n")? == "[[1,2],1,2]\n");
        }
        Ok(())
    })
}

#[test]
fn r2_streaming_roots_keep_the_values_a_later_fault_follows() {
    big(|| {
        {
            // Bare `recurse` is a generator root: jq writes every value it makes before the
            // predicate faults on 4 (0 through 4), and bjq's buffered road used to write none.
            let (r_out, r_kind) = r2_doc_prefix("recurse(if . > 3 then 1/0 else . + 1 end)", "0")?;
            assert!(r_kind == Kind::Runtime);
            assert!(r_out == "0\n1\n2\n3\n4\n");
            // The unlisted `skip` extension streams too.
            let (s_out, s_kind) = r2_doc_prefix("skip(0; 1,2,(1/0))", "null")?;
            assert!(s_kind == Kind::Runtime);
            assert!(s_out == "1\n2\n");
        }
        Ok(())
    })
}

#[test]
fn r2_flow_planning_keeps_a_slurped_generator_s_prefix_on_a_fault() {
    big(|| {
        {
            // The plan used to call this query at-most-one, so `-s` evaluated it buffered and the
            // fault erased the values already made. jq writes them all before the error.
            let q = r#"recurse(if type == "array" then .[0] else . + 1 end | if . > 3 then 1/0 else . end)"#;
            let (out, kind) = r2_slurp_prefix(q, "0\n")?;
            assert!(kind == Kind::Runtime);
            assert!(out == "[0]\n0\n1\n2\n3\n");
        }
        Ok(())
    })
}

#[test]
fn r2_flow_planning_walks_a_deep_flat_pipeline_without_native_recursion() {
    big(|| {
        {
            // One hundred thousand `| .` steps: the old recursive readiness check ran out of native
            // stack here, and `-s` must answer with the held array moved through them.
            let deep = String::from(".") + &" | .".repeat(100_000);
            assert!(run_slurp_stream(deep, "[1]\n")? == "[[1]]\n");
        }
        Ok(())
    })
}

#[test]
fn elementary_helpers_reject_non_elementary_builtins_with_a_runtime_fault() {
    big(|| {
        let u_err = extra_unary(Op::Length, 3.0).err().unwrap();
        assert!((u_err.kind == Kind::Runtime) && u_err.msg.contains("length"));
        let b_err = Fault::from(
            math::binary(Op::Length, &Value::Num(3.0), &Value::Num(4.0))
                .err()
                .unwrap(),
        );
        assert!((b_err.kind == Kind::Runtime) && b_err.msg.contains("length"));
        {
            assert!(r2_run("acosh", "1")? == "0");
            assert!(r2_run("ldexp(3; 2)", "null")? == "12");
        }
        Ok(())
    })
}

#[test]
fn delegated_log1p_sinh_cosh_erf_and_erfc_preserve_jq_edge_contracts() {
    big(|| {
        let nan = f64::NAN;
        let pos_inf = f64::INFINITY;
        let neg_inf = f64::NEG_INFINITY;
        let neg_zero = -0.0f64;

        assert!(math_num_text(extra_unary(Op::Log1p, nan)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Log1p, -1.0)?) == "+-inf");
        assert!(math_num_text(extra_unary(Op::Log1p, -2.0)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Log1p, neg_inf)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Log1p, pos_inf)?) == "+inf");
        assert!(math_num_text(extra_unary(Op::Log1p, 0.0)?) == "+0");
        assert!(math_num_text(extra_unary(Op::Log1p, neg_zero)?) == "+-0");
        assert!(as_f64(extra_unary(Op::Log1p, 1.0e-300)?) == 1.0e-300);

        assert!(math_num_text(extra_unary(Op::Sinh, nan)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Sinh, pos_inf)?) == "+inf");
        assert!(math_num_text(extra_unary(Op::Sinh, neg_inf)?) == "+-inf");
        assert!(math_num_text(extra_unary(Op::Sinh, 0.0)?) == "+0");
        assert!(math_num_text(extra_unary(Op::Sinh, neg_zero)?) == "+-0");
        assert!(as_f64(extra_unary(Op::Sinh, 710.0)?).is_finite());
        assert!(math_num_text(extra_unary(Op::Sinh, 711.0)?) == "+inf");

        assert!(math_num_text(extra_unary(Op::Cosh, nan)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Cosh, pos_inf)?) == "+inf");
        assert!(math_num_text(extra_unary(Op::Cosh, neg_inf)?) == "+inf");
        assert!(as_f64(extra_unary(Op::Cosh, 0.0)?) == 1.0);
        assert!(as_f64(extra_unary(Op::Cosh, neg_zero)?) == 1.0);
        assert!(as_f64(extra_unary(Op::Cosh, -710.0)?).is_finite());
        assert!(math_num_text(extra_unary(Op::Cosh, -711.0)?) == "+inf");

        assert!(math_num_text(special_unary(Op::Erf, nan)) == "+nan");
        assert!(math_num_text(special_unary(Op::Erf, 0.0)) == "+0");
        assert!(math_num_text(special_unary(Op::Erf, neg_zero)) == "+-0");
        assert!(as_f64(special_unary(Op::Erf, pos_inf)) == 1.0);
        assert!(as_f64(special_unary(Op::Erf, neg_inf)) == -1.0);

        assert!(math_num_text(special_unary(Op::Erfc, nan)) == "+nan");
        assert!(as_f64(special_unary(Op::Erfc, 0.0)) == 1.0);
        assert!(as_f64(special_unary(Op::Erfc, neg_zero)) == 1.0);
        assert!(math_num_text(special_unary(Op::Erfc, pos_inf)) == "+0");
        assert!(as_f64(special_unary(Op::Erfc, neg_inf)) == 2.0);
        Ok(())
    })
}

#[test]
fn delegated_tanh_expm1_nearbyint_rint_and_fma_preserve_jq_edge_contracts() {
    big(|| {
        let nan = f64::NAN;
        let pos_inf = f64::INFINITY;
        let neg_inf = f64::NEG_INFINITY;
        let neg_zero = -0.0f64;

        assert!(math_num_text(extra_unary(Op::Tanh, nan)?) == "+nan");
        assert!(as_f64(extra_unary(Op::Tanh, pos_inf)?) == 1.0);
        assert!(as_f64(extra_unary(Op::Tanh, neg_inf)?) == -1.0);
        assert!(math_num_text(extra_unary(Op::Tanh, 0.0)?) == "+0");
        assert!(math_num_text(extra_unary(Op::Tanh, neg_zero)?) == "+-0");
        assert!(as_f64(extra_unary(Op::Tanh, 1.0e-300)?) == 1.0e-300);
        assert!(as_f64(extra_unary(Op::Tanh, -1.0e-300)?) == -1.0e-300);
        assert!(as_f64(extra_unary(Op::Tanh, 20.0)?) == 1.0);
        assert!(as_f64(extra_unary(Op::Tanh, -20.0)?) == -1.0);

        assert!(math_num_text(extra_unary(Op::Expm1, nan)?) == "+nan");
        assert!(math_num_text(extra_unary(Op::Expm1, pos_inf)?) == "+inf");
        assert!(as_f64(extra_unary(Op::Expm1, neg_inf)?) == -1.0);
        assert!(math_num_text(extra_unary(Op::Expm1, 0.0)?) == "+0");
        assert!(math_num_text(extra_unary(Op::Expm1, neg_zero)?) == "+-0");
        assert!(as_f64(extra_unary(Op::Expm1, 1.0e-300)?) == 1.0e-300);
        assert!(as_f64(extra_unary(Op::Expm1, -100.0)?) == -1.0);
        assert!(math_num_text(extra_unary(Op::Expm1, 710.0)?) == "+inf");

        for op in [Op::Nearbyint, Op::Rint] {
            assert!(math_num_text(extra_unary(op, nan)?) == "+nan");
            assert!(math_num_text(extra_unary(op, pos_inf)?) == "+inf");
            assert!(math_num_text(extra_unary(op, neg_inf)?) == "+-inf");
            assert!(math_num_text(extra_unary(op, 0.0)?) == "+0");
            assert!(math_num_text(extra_unary(op, neg_zero)?) == "+-0");
            assert!(math_num_text(extra_unary(op, 0.5)?) == "+0");
            assert!(math_num_text(extra_unary(op, -0.5)?) == "+-0");
            assert!(math_num_text(extra_unary(op, 0.49999999999999994)?) == "+0");
            assert!(as_f64(extra_unary(op, 1.5)?) == 2.0);
            assert!(as_f64(extra_unary(op, 2.5)?) == 2.0);
            assert!(as_f64(extra_unary(op, -1.5)?) == -2.0);
            assert!(as_f64(extra_unary(op, -2.5)?) == -2.0);
            assert!(as_f64(extra_unary(op, 4503599627370497.0)?) == 4503599627370497.0);
        }

        assert!(
            math_num_text(fma_value(
                Value::Num(nan),
                Value::Num(1.0),
                Value::Num(0.0)
            )?) == "+nan"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(1.0),
                Value::Num(nan),
                Value::Num(0.0)
            )?) == "+nan"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(1.0),
                Value::Num(2.0),
                Value::Num(nan)
            )?) == "+nan"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(pos_inf),
                Value::Num(0.0),
                Value::Num(1.0)
            )?) == "+nan"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(pos_inf),
                Value::Num(1.0),
                Value::Num(neg_inf)
            )?) == "+nan"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(pos_inf),
                Value::Num(1.0),
                Value::Num(pos_inf)
            )?) == "+inf"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(1.0e308),
                Value::Num(2.0),
                Value::Num(neg_inf)
            )?) == "+-inf"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(neg_zero),
                Value::Num(1.0),
                Value::Num(neg_zero)
            )?) == "+-0"
        );
        assert!(
            math_num_text(fma_value(
                Value::Num(neg_zero),
                Value::Num(1.0),
                Value::Num(0.0)
            )?) == "+0"
        );
        assert!(
            as_f64(fma_value(
                Value::Num(0.1),
                Value::Num(10.0),
                Value::Num(-1.0)
            )?) == 5.551115123125783e-17
        );
        assert!(
            as_f64(fma_value(
                Value::Num(1.0e308),
                Value::Num(2.0),
                Value::Num(-1.0e308)
            )?) == 1.0e308
        );
        Ok(())
    })
}

#[test]
fn regex_cache_evicts_least_recently_used_entry_and_preserves_recency_order() {
    big(|| {
        let mut cache = Cache::default();
        for i in 0..32 {
            cache.put(test_regex_cache_slot(&format!("p{}", i))?);
        }
        assert!(cache.0.len() == 32);

        // Promote LRU (p0) and a middle entry (p15); remaining slots must stay in recency order.
        let Some(s0) = cache.take("p0", "") else {
            unreachable!()
        };
        cache.put(s0);
        let Some(s15) = cache.take("p15", "") else {
            unreachable!()
        };
        cache.put(s15);
        assert!(cache.0[0].pattern.as_str() == "p1");
        assert!(cache.0[30].pattern.as_str() == "p0");
        assert!(cache.0[31].pattern.as_str() == "p15");

        // Two misses evict p1 then p2 — never p32 (the previous MRU entry).
        cache.put(test_regex_cache_slot("p32")?);
        assert!(cache.0.len() == 32);
        assert!(cache.0[0].pattern.as_str() == "p2");
        assert!(cache.0[31].pattern.as_str() == "p32");

        cache.put(test_regex_cache_slot("p33")?);
        assert!(cache.0.len() == 32);
        assert!(cache.0[0].pattern.as_str() == "p3");
        assert!(cache.0[30].pattern.as_str() == "p32");
        assert!(cache.0[31].pattern.as_str() == "p33");
        assert!(cache.take("p1", "").is_none());
        assert!(cache.take("p2", "").is_none());

        // Filling 32 fresh patterns evicts every older entry (no pinned middle slots).
        for i in 0..32 {
            cache.put(test_regex_cache_slot(&format!("q{}", i))?);
        }
        assert!(cache.0.len() == 32);
        assert!(cache.0[0].pattern.as_str() == "q0");
        assert!(cache.0[31].pattern.as_str() == "q31");
        assert!(cache.take("p3", "").is_none());
        assert!(cache.take("p31", "").is_none());
        Ok(())
    })
}

#[test]
fn w33bjq_regex_normalize_handles_duplicate_capture_names_colliding_with_generated_gn_and_reverse_backrefs()
 {
    big(|| {
        let f1 = re_form("(?<a>)(?<a>)(?<g0>)\\k<a>", "")?;
        assert!(!f1.pattern.contains("(?<g0>)(?<g0>)"));
        assert!(f1.pattern.contains("(?<g1>)"));
        assert!(f1.pattern.ends_with(r#"(?:\k<g1>|\k<a>)"#));
        assert!(f1.renamed.get("g1").is_some_and(|n| n == "a"));
        assert!(!f1.renamed.contains_key("a"));
        let _ = re_form("\\g<fwd>(?<fwd>x)", "")?;
        assert!(re_form("\\g<nope>", "").is_err());
        // W1470: generated gN names must avoid (?P<g0>...) and verbatim backref syntaxes like \k'g0'.
        let f2 = re_form("(?<a>y)(?<a>z)(?P<g0>x)", "")?;
        assert!(!f2.pattern.contains("(?<g0>") && f2.pattern.contains("(?<g1>z)"));
        assert!(f2.renamed.get("g1").is_some_and(|n| n == "a"));
        let f3 = re_form("(?<a>x)(?<a>y)\\k'g0'", "")?;
        assert!(!f3.pattern.contains("(?<g0>") && f3.pattern.contains("(?<g1>y)"));
        let f4 = re_form("(?<a>y)(?|(?P<g0>x)|(?<a>z))", "")?;
        assert!(!f4.pattern.contains("(?<g0>") && f4.pattern.contains("(?<g1>z)"));
        assert!(!f4.renamed.contains_key("g0"));
        Ok(())
    })
}

#[test]
fn map_values_takes_the_first_output_of_its_filter_and_never_evaluates_past_it() {
    big(|| {
        check_eval([
            (
                "{a:1, b:2} | map_values(range(1000000000))",
                "null",
                r#"{"a":0,"b":0}"#,
            ),
            ("map_values(empty)", r#"{"a":1,"b":2}"#, "{}"),
            ("map_values(empty)", "[1,2]", "[]"),
            ("map_values(1, 2)", r#"{"a":0,"b":0}"#, r#"{"a":1,"b":1}"#),
            (r#"map_values(., error("x"))"#, "[1,2]", "[1,2]"),
            (
                r#"map_values(if . == 1 then empty else ., error("x") end)"#,
                r#"{"a":1,"b":2,"c":3}"#,
                r#"{"b":2,"c":3}"#,
            ),
            ("map_values(first(repeat(.)))", "[1,2]", "[1,2]"),
            ("map_values(repeat(range(1; infinite)))", "[1,2]", "[1,1]"),
            (
                "map_values(repeat(range(1; infinite)))",
                r#"{"a":1,"b":2}"#,
                r#"{"a":1,"b":1}"#,
            ),
            (
                "map_values(select(. > 1))",
                r#"{"a":1,"b":2}"#,
                r#"{"b":2}"#,
            ),
            (
                r#"walk(if type == "number" then ., error("x") else . end)"#,
                r#"{"a":1}"#,
                r#"{"a":1}"#,
            ),
            (
                r#"walk(if type == "number" then ., . + 10 else . end)"#,
                "[[1,2],[3]]",
                "[[1,11,2,12],[3,13]]",
            ),
            (
                r#"walk(if type == "array" then ., . else . end)"#,
                r#"{"a":[[1,2]]}"#,
                r#"{"a":[[1,2],[1,2]]}"#,
            ),
            (
                r#"reduce range(100) as $_ ([1,2]; [.]) | walk(if type == "number" then ., . + 10 else . end) | getpath([range(100) | 0])"#,
                "null",
                "[1,11,2,12]",
            ),
            (
                r#"reduce range(100) as $_ (1; {a: .}) | walk(if type == "number" then ., error("x") else . end) | getpath([range(100) | "a"])"#,
                "null",
                "1",
            ),
            (r#"try map_values(error("x"), 1) catch ."#, "[1]", r#""x""#),
        ])?;
        {
            let (rc, out, err) = cli_text(
                "7\n8\n9\n",
                ["-cn", "[[1,2]|map_values(repeat(.,input)),[inputs]]"],
            )?;
            assert!(rc == 0 && out == "[[1,2],[7,8,9]]\n" && err == "");
            let (prc, pout, perr) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    r#"[first({a:1,b:2} as {("a","b"):$x,(input):$y} | [$x,$y]),[inputs]]"#,
                ],
            )?;
            assert!(prc == 0 && pout == "[[1,1],[\"b\"]]\n" && perr == "");
            let (krc, kout, kerr) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    "[first({a:1,b:2} as {(input,input):$x} | $x),[inputs]]",
                ],
            )?;
            assert!(krc == 0 && kout == "[1,[\"b\"]]\n" && kerr == "");
            let (frc, fout, ferr) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    r#"[first(foreach {a:1,b:2} as {("a","b"):$x,(input):$y} (null; [$x,$y])),[inputs]]"#,
                ],
            )?;
            assert!(frc == 0 && fout == "[[1,1],[\"b\"]]\n" && ferr == "");
            let (path_rc, path_out, path_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    r#"[first(path(. as {("a","b"):$x,(input):$y} | .) | 1),[inputs]]"#,
                ],
            )?;
            assert!(path_rc == 0 && path_out == "[1,[\"b\"]]\n" && path_err == "");
            let (fu_rc, fu_out, fu_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    "[first(foreach {a:1,b:2} as {(input):$x} (0; ($x,input))),[inputs]]",
                ],
            )?;
            assert!(fu_rc == 0 && fu_out == "[1,[\"b\"]]\n" && fu_err == "");
            let (fe_rc, fe_out, fe_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    r#"[foreach {a:1,b:2} as {(input):$x} ?// {b:$x} (0; if $x==1 then (1,input) else .+$x end; if $x==1 then error("e") else . end),[inputs]]"#,
                ],
            )?;
            assert!(fe_rc == 0 && fe_out == "[3,[\"b\"]]\n" && fe_err == "");
            let (fi_rc, fi_out, fi_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    "[first(foreach {a:1,b:2} as {(input):$x} ((0,input); $x)),[inputs]]",
                ],
            )?;
            assert!(fi_rc == 0 && fi_out == "[1,[\"b\"]]\n" && fi_err == "");
            let (ri_rc, ri_out, ri_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    "[first(reduce {a:1,b:2} as {(input):$x} ((0,1); $x)),[inputs]]",
                ],
            )?;
            assert!(ri_rc == 0 && ri_out == "[1,[\"b\"]]\n" && ri_err == "");
            let (ro_rc, ro_out, ro_err) = cli_text(
                "\"a\"\n\"b\"\n\"c\"\n",
                ["-cn", "[reduce 1 as $x ((0, input); [., input])]"],
            )?;
            assert!(ro_rc == 0 && ro_out == "[[0,\"a\"],[\"b\",\"c\"]]\n" && ro_err == "");
            let (re_rc, re_out, re_err) = cli_text(
                "\"a\"\n\"b\"\n",
                [
                    "-cn",
                    r#"[try (reduce 1 as $x ((0, input); error("e"))) catch ., [inputs]]"#,
                ],
            )?;
            assert!(re_rc == 0 && re_out == "[\"e\",[\"a\",\"b\"]]\n" && re_err == "");
        }
        Ok(())
    })
}
