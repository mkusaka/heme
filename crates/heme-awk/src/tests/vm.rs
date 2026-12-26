//! Port of `vm_tests.blood`: whole programs, and what the interpreter is left with.

use super::*;
use crate::parser;
use crate::tests::*;

/// Runs a program and hands the finished interpreter to `look`.
fn run_then<T>(
    src: &[u8],
    utf8: bool,
    posix: bool,
    safe: bool,
    look: impl FnOnce(&Vm) -> T,
) -> Result<(Result<u8, String>, T), String> {
    let (ast, lits) = parser::parse(src, posix, utf8, safe).map_err(|e| e.msg)?;
    let prog = crate::compile(&ast, utf8, posix).map_err(|e| e.msg)?;
    let mut vm = Vm::new(&prog, &lits, Options { posix, utf8, safe });
    vm.set_args(b"bawk2", vec![]);
    let r = vm.run().map_err(|e| e.msg);
    vm.unwind();
    assert!(vm.iters.is_empty(), "iterators not unwound");
    assert!(vm.frames.is_empty(), "call frames not unwound");
    let seen = look(&vm);
    Ok((r, seen))
}

/// The part of `vt_run_balanced` that needs the interpreter.
pub fn run_source(src: &[u8], utf8: bool, posix: bool, safe: bool) -> Result<u8, String> {
    run_then(src, utf8, posix, safe, |_| ())?.0
}

fn vt_bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn count_ops(p: &Program, f: impl Fn(&Op) -> bool) -> usize {
    p.code.iter().filter(|op| f(op)).count()
}

/// Capacities after a run. Blood substitutes in chunks into its working buffer; here the
/// result goes straight to the output buffer.
struct MemChunkCaps {
    scratch: usize,
    out: usize,
    /// The largest string left in variables, registers and arrays.
    max_live: usize,
}

/// Runs a program on input that is already in the reader's buffer.
fn run_mem_chunk_caps(
    src: impl AsRef<[u8]>,
    input: impl AsRef<[u8]>,
) -> (u8, Vec<u8>, MemChunkCaps, Option<String>) {
    let live = crate::bstr::live();
    let fs = MemFs::new();
    let (code, caps, err) = {
        let (ast, lits) = parser::parse(src.as_ref(), false, SINGLE, false).expect("program");
        let prog = crate::compile(&ast, SINGLE, false).expect("program");
        let opt = Options {
            posix: false,
            utf8: SINGLE,
            safe: false,
        };
        let mut vm = Vm::new(&prog, &lits, opt);
        vm.c.rdr.preload(input.as_ref());
        let r = vm.run();
        assert!(vm.iters.is_empty() && vm.frames.is_empty());
        let vars = vm.c.v.iter().chain(&vm.c.globals);
        let elems = vm.arrs.iter().flat_map(Array::values);
        let cap = |v: &Value| match v {
            Value::Str(s) | Value::Input(s) => s.cap(),
            _ => 0,
        };
        let caps = MemChunkCaps {
            scratch: vm.scratch.capacity(),
            out: vm.streams.out.capacity(),
            max_live: vars.chain(elems).map(cap).max().unwrap_or(0),
        };
        match r {
            Ok(code) => (code, caps, None),
            Err(e) => (2, caps, Some(e.msg)),
        }
    };
    assert_eq!(crate::bstr::live(), live, "strings still alive");
    (code, fs.stdout(), caps, err)
}

fn vt_run_mem_chunk(
    src: impl AsRef<[u8]>,
    input: impl AsRef<[u8]>,
) -> (u8, Vec<u8>, MemChunkCaps, Option<String>) {
    run_mem_chunk_caps(src, input)
}

fn run_mem_pool_caps(
    src: impl AsRef<[u8]>,
    input: impl AsRef<[u8]>,
) -> (u8, String, MemChunkCaps, Option<String>) {
    let (c, out, caps, err) = run_mem_chunk_caps(src, input);
    (c, lossy(out), caps, err)
}

fn vt_mem_str(prog: impl AsRef<[u8]>, input: impl AsRef<[u8]>) -> String {
    let (c, out, _, err) = vt_run_mem_chunk(prog, input);
    assert!(c == 0u8 && err.is_none());
    lossy(out)
}

fn vt_gsub_prog(pat: &str, repl_len: usize, fill: u8) -> Vec<u8> {
    let mut b = vec![];
    b.push_str("{gsub(/");
    b.push_str(pat);
    b.push_str("/, \"");
    b.resize(b.len() + repl_len, fill);
    b.push_str("\"); print}");
    b
}

fn vt_all_eq(xs: &[u8], want: u8) -> bool {
    xs.iter().all(|b| *b == want)
}

/// `want_mode` is 1 for a literal and 3 for a byte set.
fn vt_check_chunk_cap(pat: &str, repl_len: usize, want_mode: u8, want_cap: usize) {
    let src = vt_gsub_prog(pat, repl_len, b'X');
    let (ast, lits) = parser::parse(&src, false, SINGLE, false).expect("program");
    let prog = crate::compile(&ast, SINGLE, false).expect("program");
    let opt = Options {
        posix: false,
        utf8: SINGLE,
        safe: false,
    };
    let _fs = MemFs::new();
    let vm = Vm::new(&prog, &lits, opt);
    let shape = vm.shape();
    let mode = match shape {
        Shape::GsubLiteral(..) => 1,
        Shape::GsubSet(..) => 3,
        _ => 0,
    };
    assert!(mode == want_mode && vm.max_chunk(&shape) == want_cap);
}

/// 259 functions `c0 -> c1 -> ... -> c258`, interleaved so that spreading argument kinds
/// for 64 rounds stops before those of `c0` (a scalar) and `c258` (an array) meet. The
/// kind of `b` in `c0` is then open until the program runs.
fn vt_zigzag_unresolved_prog(c0_body: &str, f_body: &str, tail: &str) -> String {
    let m = 258;
    let n = m + 1;
    let mut order = vec![0; n];
    let (mut lo, mut hi) = (0, m);
    for u in 0..n {
        if u % 2 == 0 {
            order[lo] = u;
            lo += 1;
        } else {
            order[hi] = u;
            hi -= 1;
        }
    }
    let mut buf = String::new();
    for u in order {
        let body = match u {
            0 => c0_body.to_string(),
            _ if u == m => "b[1]=1".to_string(),
            _ => format!("c{}(b)", u + 1),
        };
        buf += &format!("function c{u}(b){{{body}}}\n");
    }
    buf + &format!("function f(a){{{f_body}}}\n") + tail
}

fn vt_zigzag_unresolved_awk(use_b: &str) -> String {
    vt_zigzag_unresolved_prog(&format!("c1(b);{use_b}"), "c0(a)", "BEGIN{f()}\n")
}

fn vt_cli_sandboxed(
    prog: impl AsRef<[u8]>,
    raw: &[Vec<u8>],
    stdin: &str,
    secret_env: bool,
) -> (u8, Vec<u8>, String) {
    let fs = MemFs::new();
    fs.write("/prog.awk", "{ print \"P:\" $0 }\n");
    fs.write("/evil.awk", "BEGIN { system(\"echo no\") }\n");
    fs.write("/data.txt", "ok\n");
    fs.write("/secret.txt", "nope\n");
    if secret_env {
        sys::with(|w| w.env.push(("SECRET".into(), "1".into())));
    }
    fs.feed(stdin);
    let code = crate::run_in(prog.as_ref().to_vec(), raw.to_vec(), true);
    (code, fs.stdout(), lossy(fs.stderr()))
}

/// Compares two values as the interpreter does.
pub fn eval_rel(op: RelOp, a: &Value, b: &Value) -> bool {
    let mut c = Ctx {
        v: vec![],
        vb: 0,
        f: vec![],
        fb: 0,
        globals: vec![a.clone(), b.clone()],
        consts: vec![],
        rec: Record::new(UTF8, 0, None),
        rdr: Reader::new(Source::Closed),
        ofs: b" ".to_vec(),
        convfmt: b"%.6g".to_vec(),
        utf8: UTF8,
    };
    c.compare(op, Opd::new(Tag::Global, 0), Opd::new(Tag::Global, 1))
}

/// The integer that a number is kept as in an integer loop.
pub fn exact_int(x: f64) -> Option<i64> {
    num_loop::exact(x)
}

/// `a % b` as the interpreter evaluates it; `None` for the error on zero.
pub fn modulo(a: f64, b: f64) -> Option<f64> {
    arith(ArithOp::Mod, a, b).ok()
}

/// `v += x` as on an element; returns the new number.
pub fn add_num_to(v: &mut Value, x: f64) -> f64 {
    let r = arith(ArithOp::Add, v.num(), x).expect("no division");
    put_num(v, r);
    r
}

/// Adds to a counter if it stays exact.
pub fn add_count_to(v: &mut Value, n: usize) -> bool {
    stream::add_count(v, n)
}

/// Runs a program and returns how many arrays its functions needed at once, and the length,
/// open iterations and number of clears of those that are free again.
pub fn frame_arrays(src: &str, want: &str) -> (usize, Vec<(usize, u32, u64)>) {
    let fs = MemFs::new();
    let (r, seen) = run_then(src.as_bytes(), UTF8, false, false, |vm| {
        let made = vm.arrs.len() - vm.prog.globals.len() - 2;
        let free = vm.free_arrs.iter().map(|i| vm.arrs[*i as usize].state());
        (made, free.collect())
    })
    .expect("program");
    assert!(r == Ok(0) && lossy(fs.stdout()) == want);
    seen
}

/// Substitutes into `out`, which stays as it is if nothing matches.
pub fn subst_into(
    re: &Regex,
    global: bool,
    posix: bool,
    repl: &[u8],
    src: &[u8],
    out: &mut Vec<u8>,
    max: usize,
) -> Result<usize, String> {
    let mut new = vec![];
    let n = subst(re, global, posix, repl, src, &mut new, max).map_err(|e| e.msg)?;
    if n > 0 {
        *out = new;
    } else {
        assert!(new.is_empty());
    }
    Ok(n)
}

/// `gsub` on many lines at once. Returns the length of the result, or `None`, leaving
/// `out` alone, if nothing matches.
pub fn chunk_gsub(
    re: &Regex,
    repl: impl AsRef<[u8]>,
    src: impl AsRef<[u8]>,
    out: &mut Vec<u8>,
) -> Option<usize> {
    let (repl, src) = (repl.as_ref(), src.as_ref());
    if !re.is_match(src) {
        return None;
    }
    out.clear();
    if let Some(f) = re.as_literal() {
        stream::gsub_literal(f, repl, src, out);
    } else {
        let (set, plus) = re.as_set().expect("a literal or a set");
        stream::gsub_set(set, plus, repl, src, out);
    }
    Some(out.len())
}

/// Whether a replacement is copied without looking for `&` and backslashes.
pub fn is_plain(repl: &str) -> bool {
    is_plain_replacement(repl.as_bytes())
}

#[test]
fn vm_arithmetic_rhs_assignment_out_of_range_fields_and_0_0() {
    let (c1, o1, e1) = vt_run_balanced("BEGIN { print 1 + 2 * 3, \"hi\" }", "", false, false);
    assert!(c1 == 0u8 && o1 == "7 hi\n" && e1.is_none());

    let (c2, o2, _) = vt_run_balanced("BEGIN { a == b = 1; print a, b }", "", false, false);
    assert!(c2 == 0u8 && o2 == " 1\n");

    let (c3, o3, _) = vt_run_balanced("{ print ($9 == 0), ($9 == \"\") }", "a b\n", false, false);
    assert!(c3 == 0u8 && o3 == "1 1\n");

    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { print 2 ^ 10, -0.0 + 0, 7 % 3, int(-2.9) }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "1024 0 1 -2\n");
}

#[test]
fn vm_numloopplan_i64_fast_path_exact_0_0_overflow_deopt_and_f64_division_loop() {
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { s = 0; for (i = 1; i <= 1000; i++) s += i * (-3); print s }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "-1501500\n");

    // Deopt on 0 * (-3) -> -0.0
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { s = 0; for (i = 0; i <= 10; i++) { x = i * (-3); if (i == 0) printf \"%.1f \", x; s += x } print s }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "-0.0 -165\n");

    // Deopt on i53 overflow: IEEE-754 2^53 + 1 rounds to even (2^53), while + 2 advances cleanly.
    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 1; printf \"%.0f\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "9007199254740992\n");
    let (c3b, o3b, _) = vt_run_balanced(
        "BEGIN { s = 9007199254740990; for (i = 1; i <= 4; i++) s += 2; printf \"%.0f\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c3b == 0u8 && o3b == "9007199254740998\n");

    // f64 mode loop with division
    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { s = 0; for (i = 1; i <= 4; i++) s += 1 / i; printf \"%.4f\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "2.0833\n");
}

#[test]
fn vm_fields_nf_mutations_regex_fs_range_rules_and_0_rebuild() {
    let (c1, o1, _) = vt_run_balanced(
        "{ $2 = \"X\"; print $0 \"|\" NF }",
        "a   b   c\n",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "a X c|3\n");

    let (c2, o2, _) = vt_run_balanced(
        "{ NF = 2; print $0; NF = 4; $4 = \"z\"; print $0 }",
        "a b c d\n",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "a b\na b  z\n");

    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { FS = \"[,;]+\"; OFS = \"-\" } { $2 = \"MID\"; print $0, NF }",
        "a,,b;c\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "a-MID-c-3\n");

    let (c4, o4, _) = vt_run_balanced(
        "/start/,/end/ { print NR \":\" $0 }",
        "0\nstart\n1\nend\n2\nstart end\n3\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "2:start\n3:1\n4:end\n6:start end\n");

    // Negative NF triggers RuntimeError with balanced pool
    let (c5, _, e5) = vt_run_balanced("{ NF = -1 }", "a b\n", false, false);
    assert!(c5 == 2u8 && e5.is_some());
}

#[test]
fn vm_begin_end_exit_next_nextfile_inside_functions_and_end_only_input_drain() {
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { print \"B\"; exit 7 } { print \"M\" } END { print \"E\", NF, \"[\" $0 \"]\" }",
        "hi\n",
        false,
        false,
    );
    assert!(c1 == 7u8 && o1 == "B\nE 0 []\n");

    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { exit 4 } END { print \"E\"; exit; print \"NO\" }",
        "",
        false,
        false,
    );
    assert!(c2 == 4u8 && o2 == "E\n");

    let (c3, o3, _) = vt_run_balanced("END { print NR }", "a\nb\nc\n", false, false);
    assert!(c3 == 0u8 && o3 == "3\n");

    let (c4, o4, _) = vt_run_balanced(
        "function skip(x) { if (x == 2) next } { skip(NR); print NR }",
        "a\nb\nc\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "1\n3\n");

    let (c5, _, e5) = vt_run_balanced("function f() { next } BEGIN { f() }", "", false, false);
    assert!(c5 == 2u8 && e5.is_some());
}

#[test]
fn vm_functions_recursion_lazy_scalar_array_resolution_and_for_in_cleanup() {
    let (c1, o1, _) = vt_run_balanced(
        "function fact(n) { return n <= 1 ? 1 : n * fact(n - 1) } BEGIN { print fact(10) }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "3628800\n");

    // Uncommitted local array passed to callee + length(u) without committing kind
    let (c2, o2, _) = vt_run_balanced(
        "function fill(a) { a[\"k\"] = 42 } function g(x) { fill(x); return x[\"k\"] } BEGIN { print length(u), g(); u[1] = 9; print length(u) }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "0 42\n1\n");

    // An array created in a callee reaches the caller's untyped local, directly, through
    // intermediate calls, through recursion, and afresh for each activation.
    for (src, want) in [
        (
            "function f(a) { a[1] = 1 } function g(  b) { f(b); return length(b) } BEGIN { print g() }",
            "1\n",
        ),
        (
            "function f(a) { a[1] = 1 } function h(a) { f(a) } function g(  b) { h(b); return (1 in b) b[1] } BEGIN { print g() }",
            "11\n",
        ),
        (
            "function f(a) { split(\"x y z\", a) } function g(  b) { f(b); return length(b) } BEGIN { print g() }",
            "3\n",
        ),
        (
            "function f(a, n) { if (n) f(a, n - 1); else a[1] = 1 } function g(  b) { f(b, 5); return length(b) } BEGIN { print g() }",
            "1\n",
        ),
        (
            "function f(a) { a[length(a)] = 1 } function g(  b) { f(b); f(b); return length(b) } BEGIN { print g(), g() }",
            "2 2\n",
        ),
    ] {
        let (c, o, e) = vt_run_balanced(src, "", false, false);
        assert!(c == 0 && o == want && e.is_none());
    }

    // for-in with delete during iteration, break, and return
    let (c3, o3, _) = vt_run_balanced(
        "function pick(a,   k) { for (k in a) return k } BEGIN { split(\"x y z\", a); delete a[2]; s = 0; for (k in a) { s++; delete a[k] } print s, length(a) }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "2 0\n");

    // RuntimeError inside for-in inside recursion unwinds all iterators cleanly
    let (c4, _, e4) = vt_run_balanced(
        "function boom(a,   k) { for (k in a) { x = 1 / 0 } } BEGIN { a[1] = \"s\" \"t\"; a[2] = \"u\" \"v\"; boom(a) }",
        "",
        false,
        false,
    );
    assert!(c4 == 2u8 && e4.is_some());
}

#[test]
fn vm_builtins_string_concat_cow_split_sub_gsub_match_sprintf_and_utf_8() {
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { s = \"\"; for (i = 0; i < 1000; i++) s = s \"a\"; t = s; s = s \"b\"; print length(t), length(s) }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "1000 1001\n");

    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { n = split(\"65,beta,\", a, \",\"); printf \"%d:%c:%s:[%s]\\n\", n, a[1], a[2], a[3] }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "3:A:beta:[]\n");

    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { s = \"foo bar foo\"; c = gsub(/foo/, \"[&]\", s); print c, s }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "2 [foo] bar [foo]\n");

    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { r = match(\"abc123def\", /[0-9]+/); print r, RSTART, RLENGTH, index(\"hello\", \"ll\"), substr(\"abcdef\", 0, 2), tolower(\"Hi\"), toupper(\"Hi\") }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "4 4 3 3 ab hi HI\n");

    let (c5, o5, _) = vt_run_balanced(
        "BEGIN { srand(42); a = rand(); srand(42); b = rand(); print (a == b), (a >= 0 && a < 1) }",
        "",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1 1\n");
}

#[test]
fn vm_prefilter_chunk_skipping_preserves_nr_fnr_and_disables_on_rs_in_needle() {
    let (c1, o1, _) = vt_run_balanced(
        "/needle/ { print NR, $0 }",
        "one\ntwo\nneedle here\nfour\nanother needle\nsix\n",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "3 needle here\n5 another needle\n");

    let (c2, o2, _) = vt_run_balanced("/foo/ || /bar/", "a\nbar\nc\nfoo\nd\n", false, false);
    assert!(c2 == 0u8 && o2 == "bar\nfoo\n");

    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { RS = \":\" } /a:b/ { print NR }",
        "x:a:b:y",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3.is_empty());
}

#[test]
fn vm_cli_flags_f_v_e_argv_assignments_and_safe() {
    let (c1, o1, _) = vt_cli(
        [
            "-F:",
            "-vx=10",
            "-v",
            "y=\\t",
            "BEGIN { print x, length(y) } { print $2 }",
        ],
        "a:b:c\n",
    );
    assert!(c1 == 0u8 && o1 == "10 1\nb\n");

    let (c2, o2, _) = vt_cli(["-e", "BEGIN { a = 3 }", "-e", "BEGIN { print a * 7 }"], "");
    assert!(c2 == 0u8 && o2 == "21\n");

    let (c3, o3, _) = vt_cli(["-safe", "BEGIN { print (int(system(\"id\"))) }"], "");
    assert!(c3 == 2u8 && o3.is_empty());

    let (c4, o4, _) = vt_cli(["--", "BEGIN { print 99 }"], "");
    assert!(c4 == 0u8 && o4 == "99\n");
}

#[test]
fn vm_file_redirection_and_getline_via_memfs() {
    {
        let fs = MemFs::new();
        fs.write("/in.txt", "r1\nr2\n");
        let raw = vec![
            vt_bytes(
                "BEGIN { print \"hi\" > \"/o.txt\"; print \"lo\" >> \"/o.txt\"; close(\"/o.txt\"); while ((getline line < \"/o.txt\") > 0) print \"G:\" line; close(\"/o.txt\") } { print FILENAME \":\" FNR \":\" $0 }",
            ),
            vt_bytes("x=5"),
            vt_bytes("/in.txt"),
        ];
        let code = fs.exec(&raw);
        let out_v = fs.stdout();
        let out_s = lossy(&out_v[..]);
        assert!(code == 0u8);
        assert!(out_s == "G:hi\nG:lo\n/in.txt:1:r1\n/in.txt:2:r2\n");
    }
}

#[test]
fn vm_recursion_cap_for_in_delete_all_modified_str_field_compare_and_fake_process_pipes() {
    let (c1, _, e1) = vt_run_balanced(
        "function inf(n) { return inf(n + 1) } BEGIN { inf(0) }",
        "",
        false,
        false,
    );
    assert!(c1 == 2 && e1.as_deref() == Some("function call nesting too deep"));
    let (c1b, o1b, e1b) = vt_run_balanced(
        "function f(n) { return n == 0 ? 0 : 1 + f(n - 1) } BEGIN { print f(50000) }",
        "",
        false,
        false,
    );
    assert!(c1b == 0 && o1b == "50000\n" && e1b.is_none());

    // Blood also checks the arithmetic of its 32-bit stack bases. They are `usize` here.

    // delete whole array mid-iteration terminates cleanly via clear_epoch
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { a[1]=1; a[2]=2; a[3]=3; c=0; for (k in a) { c++; delete a } print c, length(a) }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "1 0\n");

    // Modified field assigned a pure string compares as string, not numeric
    let (c3, o3, _) = vt_run_balanced(
        "{ $1 = \"10\"; print ($1 > 2), ($1 == 10) }",
        "10\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "0 1\n");

    // sub on $0, $2, array element, and special variable
    let (c4, o4, _) = vt_run_balanced(
        "{ sub(/a/, \"A\"); sub(/b/, \"B\", $2); print $0 }",
        "ax by\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "Ax By\n");

    // Under Process.Test (no native spawn token), output pipe fails cleanly and input pipe yields -1.
    let (c5, _, e5) = vt_run_balanced("BEGIN { print \"x\" | \"cat\" }", "", false, false);
    assert!(c5 == 2u8 && e5.is_some());
    let (c6, o6, e6) = vt_run_balanced(
        "BEGIN { print (\"echo hi\" | getline x) }",
        "",
        false,
        false,
    );
    assert!(c6 == 0u8 && e6.is_none() && o6 == "-1\n");

    // getline EOF preserves $0, missing file yields -1
    let (c7, o7, _) = vt_run_balanced(
        "BEGIN { r1 = (getline x < \"/no-such-file\"); print r1 } { r2 = getline; print r2, $0 }",
        "only\n",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "-1\n0 only\n");

    // nextfile across two MemFs files
    {
        let fs = MemFs::new();
        fs.write("/f1", "1a\n1b\n");
        fs.write("/f2", "2a\n2b\n");
        let raw = vec![
            vt_bytes("function jump() { nextfile } { print $0; jump() }"),
            vt_bytes("/f1"),
            vt_bytes(""),
            vt_bytes("/f2"),
        ];
        let code = fs.exec(&raw);
        let ov = fs.stdout();
        assert!(code == 0u8 && lossy(&ov[..]) == "1a\n2a\n");
    }
}

#[test]
fn vm_semantic_fixes_f_v_order_nf_nf_pow_split_getline_overflow_errmsg() {
    // 1. p1_10_fs_flag_order: -F and -v apply in command-line order
    let (c1, o1, _) = vt_cli(["-v", "FS=:", "-F,", "{ print NF }"], "a,b,c:d\n");
    assert!(c1 == 0u8 && o1 == "3\n");
    let (c1b, o1b, _) = vt_cli(["-F,", "-v", "FS=:", "{ print NF }"], "a,b,c:d\n");
    assert!(c1b == 0u8 && o1b == "2\n");

    // 2. t.NF: assigning NF = NF still rebuilds $0 with OFS
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { OFS = \"|\" } { NF = 2; print }",
        "a\tb\n",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "a|b\n");

    // 3. t.addops: exact integer powers via ^, **, ^=, **=
    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { n = 25; a = n ^ 2; b = n ** 2; m = n; m ^= 2; k = n; k **= 2; print (a == 625), (b == 625), (m == 625), (k == 625), 0 ^ 0, (-2) ^ 3 }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "1 1 1 1 1 -8\n");

    // 4. T.gawk splitwht: regex / / splits single space, string " " collapses whitespace
    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { s = \"a   b\\t\\tc d\"; print split(s, a, \" \"), split(s, b, / /), split(\"a  b\", c, / /), split(\"a  b\", d, \" \") }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "4 5 3 2\n");
    // Preserved across function inlining
    let (c4b, o4b, _) = vt_run_balanced(
        "function sp(s, a) { return split(s, a, / /) } BEGIN { print sp(\"a  b\", x) }",
        "",
        false,
        false,
    );
    assert!(c4b == 0u8 && o4b == "3\n");

    // 5. T.getline: getline < "-" reads from stdin and close("-") returns 0 then -1
    let (c5, o5, _) = vt_run_balanced(
        "BEGIN { while ((getline line < \"-\") > 0) print line; print close(\"-\"), close(\"-\") }",
        "r1\nr2\n",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "r1\nr2\n0 -1\n");
    let (c5b, o5b, _) = vt_run_balanced(
        "BEGIN { while (getline < \"-\") print; exit }",
        "x\ny\n",
        false,
        false,
    );
    assert!(c5b == 0u8 && o5b == "x\ny\n");

    // 6. T.overflow wording + -safe wording + %z weird printf conversion + duplicate argument
    let (c6, _, e6) = vt_run_balanced("{ print $40000000000000 }", "x\n", false, false);
    assert!(c6 == 2u8);
    let m = e6.expect("error");
    assert!(m.contains("out of range field"));

    let (cs, _, es) = vt_cli(["-safe", "BEGIN { system(\"true\") }"], "");
    assert!(cs == 2u8 && es.contains("is unsafe"));

    let (cz, _, ez) = vt_run_balanced("BEGIN { printf(\"%z\", \"foo\") }", "", false, false);
    assert!(cz == 2u8);
    let m = ez.expect("error");
    assert!(m.contains("weird printf conversion"));

    let (cd, _, ed) = vt_run_balanced("function f(a, a) { return a }", "", false, false);
    assert!(cd == 2u8);
    let m = ed.expect("error");
    assert!(m.contains("duplicate argument"));

    let (cu, _, eu) = vt_run_balanced("BEGIN { nope(1) }", "", false, false);
    assert!(cu == 2u8);
    let m = eu.expect("error");
    assert!(m.contains("nope"));
}

#[test]
fn vm_numloopplan_tier_down_0_0_preservation_mandelbrot_and_multi_loop() {
    // Observable -0.0 from MulI preserved via in-place i64 -> f64 tier-down
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { for (i = 0; i < 1; i++) s = i * (-3); printf \"%g\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "-0\n");

    // -0.0 entry preserved: -0.0 + (-0.0) == -0.0
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { s = -0.0; for (i = 0; i < 1; i++) s += i * (-3); printf \"%g\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "-0\n");

    // Unobservable -0.0 stays exact (+0.0 + (-0.0) == +0.0) in i64 mode
    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { s = 0; for (i = 0; i < 10; i++) s += i * (-3); print s }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "-135\n");

    // i53 overflow on AddI and MulI tiers down cleanly in place
    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { s = 9007199254740990; for (i = 0; i < 5; i++) s += 2; printf \"%.0f\\n\", s }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "9007199254741000\n");
    let (c5, o5, _) = vt_run_balanced(
        "BEGIN { p = 1000000; for (i = 0; i < 4; i++) p = p * 10000; printf \"%.0f\\n\", p }",
        "",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "10000000000000000000000\n");

    // Mandelbrot-style && loop executes cleanly and matches expected iteration counts + qualifies for NumLoopPlan
    let mandel = "BEGIN { sum = 0; for (k = 0; k < 4; k++) { cr = -0.5 + k * 0.6; ci = 0.0; zr = 0.0; zi = 0.0; it = 0; while (it < 50 && zr * zr + zi * zi <= 4.0) { t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; it++ } sum += it } print sum }";
    let (cm, om, _) = vt_run_balanced(mandel, "", false, false);
    assert!(cm == 0u8 && om == "105\n");
    let prog_m = compile_src(mandel, UTF8, false).unwrap();
    assert!(prog_m.loops.len() == 1);

    // Multiple innermost numeric loops in one function are both extracted
    let two_loops = "BEGIN { a = 0; for (i = 0; i < 10; i++) a += i; b = 0; for (j = 0; j < 10; j++) b += j * 2; print a, b }";
    let (ct, ot, _) = vt_run_balanced(two_loops, "", false, false);
    assert!(ct == 0u8 && ot == "45 90\n");
    let prog_t = compile_src(two_loops, UTF8, false).unwrap();
    assert!(prog_t.loops.len() == 2);
}

#[test]
fn vm_split_reuse_equal_grow_shrink_alias_self_array_ops_and_end_multi_chunk() {
    // split reuse across grow, equal, shrink, empty, alias preservation, self-split, and delete invalidation
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { n1 = split(\"a,b\", arr, \",\"); keep = arr[1]; n2 = split(\"10,20,30,40\", arr, \",\"); n3 = split(\"x,y\", arr, \",\"); n4 = split(\"\", arr, \",\"); n5 = split(\"p:q,r\", arr, \",\"); n6 = split(arr[1], arr, \":\"); print n1, n2, n3, n4, n5, n6, keep, arr[1], arr[2], length(arr), (\"01\" in arr), (\"1\" in arr), (\"3\" in arr) }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "2 4 2 0 2 2 a p q 2 0 1 0\n");

    // delete invalidates split_keys cleanly before next split
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { split(\"u v w\", a); delete a[2]; print (\"2\" in a), length(a); split(\"1 2 3\", a); print (a[2] == 2), (a[2] == \"02\"), length(a) }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "0 2\n1 0 3\n");

    // a[k]++ / a[k]-- match a[k] += 1 / -= 1, self-keyed string value a["5"] = "5"; a["5"]++, and a[k] = k; delete a[k]
    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { a[\"x\"]++; a[\"x\"]++; b[\"x\"] += 2; a[\"x\"]--; b[\"x\"] -= 1; k = \"5\"; k = k \"\"; a[k] = k; a[k]++; d[k] = k; delete d[k]; print a[\"x\"], b[\"x\"], a[k], length(d) }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "1 1 6 0\n");

    // Verify a[k]++ emits Op.ArrAdd (not ArrLd + ArrSt)
    let prog_inc = compile_src("{ for (i = 1; i <= NF; i++) w[$i]++ }", UTF8, false).unwrap();
    let add_cnt = count_ops(&prog_inc, |op| {
        matches!(op, Op::IncrElem { .. } | Op::AugElem { .. })
    });
    assert!(add_cnt == 1);

    // Multi-chunk (> 64 KiB) input with END { print $0, $1, NF } verifies deferred detach_rec0 on refill/EOF
    let mut big = Vec::<u8>::with_capacity(80_000);
    for i in 0..4_000 {
        big.push_str("row_");
        big.push_u64(i);
        big.push_str(" val_");
        big.push_u64(i * 3);
        big.push(b'\n');
    }
    let big_s = lossy(&big[..]);
    let (c4, o4, _) = vt_run_balanced("{ s += 1 } END { print s, NF, $0 }", &big_s, false, false);
    assert!(c4 == 0u8 && o4 == "4000 2 row_3999 val_11997\n");
    let (c5, o5, _) = vt_run_balanced("{ s += $1 } END { print s }", "10\n20\n30\n", false, false);
    assert!(c5 == 0u8 && o5 == "60\n");
}

#[test]
fn vm_g_f_unboxing_uninit_empty_input_v_argv_exclusion_and_field_fusion() {
    // Unboxed global counter/sum: empty input still prints blank line (g_f_init == 0).
    let prog_s = compile_src("{ s += $1 } END { print s }", UTF8, false).unwrap();
    // The global stays a tagged value here; Blood keeps it in a bank of plain numbers.
    let has_fld_num = count_ops(
        &prog_s,
        |op| matches!(op, Op::Aug { b, .. } if b.tag() == Tag::Field),
    ) > 0;
    assert!(has_fld_num);

    let (ce, oe, _) = vt_run_balanced("{ s += $1 } END { print s }", "", false, false);
    assert!(ce == 0u8 && oe == "\n");
    let (cb, ob, _) = vt_run_balanced(
        "BEGIN { s = 0 } { s += $1 } END { print s }",
        "",
        false,
        false,
    );
    assert!(cb == 0u8 && ob == "0\n");

    // -v and ARGV mutation exclude globals from g_f unboxing safely.
    let (cv, ov, _) = vt_cli(["-v", "s=hello", "END { print s }"], "");
    assert!(cv == 0u8 && ov == "hello\n");
    let (cv2, ov2, _) = vt_cli(["-v", "s=42", "{ s += $1 } END { print s }"], "8\n");
    assert!(cv2 == 0u8 && ov2 == "50\n");
    let (ca, oa, _) = vt_cli(
        ["BEGIN { ARGV[1] = \"s=99\"; ARGC = 2 } { s += 0 } END { print s }"],
        "",
    );
    assert!(ca == 0u8 && oa == "99\n");

    // CmpFieldNum fusion in both operand orders ($1 < 5 and 10 > $2).
    let prog_c = compile_src(
        "{ if ($1 < 5 && 10 > $2) c += 1 } END { print c + 0 }",
        UTF8,
        false,
    )
    .unwrap();
    let is_field = |o: &Opd| o.tag() == Tag::Field;
    let cmp_cnt = count_ops(
        &prog_c,
        |op| matches!(op, Op::JCmp { a, b, .. } if is_field(a) != is_field(b)),
    );
    assert!(cmp_cnt >= 2);
    let (cc, oc, _) = vt_run_balanced(
        "{ if ($1 < 5 && 10 > $2) c += 1 } END { print c + 0 }",
        "3 8\n5 8\n4 12\n2 9\n",
        false,
        false,
    );
    assert!(cc == 0u8 && oc == "2\n");

    // Record-local promotion when unread outside main vs preserved when read in END.
    let (cr1, or1, _) = vt_run_balanced(
        "{ t = $1; u = $2; print u, t }",
        "alpha beta\ngamma delta\n",
        false,
        false,
    );
    assert!(cr1 == 0u8 && or1 == "beta alpha\ndelta gamma\n");
    let (cr2, or2, _) =
        vt_run_balanced("{ t = $1 } END { print t }", "first\nlast\n", false, false);
    assert!(cr2 == 0u8 && or2 == "last\n");
    let (cr3, or3, _) = vt_run_balanced(
        "{ s = 0; for (i = 1; i <= NF; i++) s += $i; print s }",
        "1 2 3 4\n",
        false,
        false,
    );
    assert!(cr3 == 0u8 && or3 == "10\n");
}

#[test]
fn vm_printf_recspan_c_strnum_dirty_0_sprintf_reuse_getline_sub_gsub_concat() {
    // printf %c on RecSpan Strnum vs non-Strnum, canonical int, dirty $0, UTF-8 %5s.
    let (cp, op, _) = vt_run_balanced(
        "{ printf \"%c|%c|%05d|%.0d|%5s\\n\", $1, $2, $3, $4, $5 }",
        "65 65x 007 0 café\n",
        false,
        false,
    );
    assert!(cp == 0u8 && op == "A|6|00007|| café\n");
    let (cd, od, _) = vt_run_balanced(
        "{ $2 = \"Z\"; printf \"%s|%s\\n\", $1, $0 }",
        "a b c\n",
        false,
        false,
    );
    assert!(cd == 0u8 && od == "a|a Z c\n");
    let (cs, os, _) = vt_run_balanced(
        "{ r = sprintf(\"%s=%d\", $1, $2); print r }",
        "k 123\nm -0\n",
        false,
        false,
    );
    assert!(cs == 0u8 && os == "k=123\nm=0\n");

    // getline var across > 64 KiB refill preserves $0 and $1 of triggering record & Strnum.
    let mut big = Vec::<u8>::with_capacity(80_000);
    big.push_str("HEAD_KEY HEAD_VAL\n");
    for i in 0..4_000 {
        big.push_str("line_");
        big.push_u64(i);
        big.push_str("_payload_padding\n");
    }
    big.push_str("007\n");
    let big_s = lossy(&big[..]);
    let (cg, og, _) = vt_run_balanced(
        "NR == 1 { k = 0; while ((getline x) > 0) { k++; last = x } print k, $1, $0, last, (last == 7) }",
        &big_s,
        false,
        false,
    );
    assert!(cg == 0u8 && og == "4001 HEAD_KEY HEAD_KEY HEAD_VAL 007 1\n");

    // getline x < "-" reads stdin.
    let (cg2, og2, _) = vt_run_balanced(
        "BEGIN { while ((getline x < \"-\") > 0) n += x; print n }",
        "10\n20\n",
        false,
        false,
    );
    assert!(cg2 == 0u8 && og2 == "30\n");

    // getline x < file + close(file) invalidates last_in_idx cache.
    {
        let fs = MemFs::new();
        fs.write("/gl_a.txt", "one\ntwo\n");
        let raw = vec![vt_bytes(
            "BEGIN { getline a < \"/gl_a.txt\"; getline b < \"/gl_a.txt\"; close(\"/gl_a.txt\"); getline c < \"/gl_a.txt\"; print a, b, c }",
        )];
        let rc_code = fs.exec(&raw);
        let out_v = fs.stdout();
        assert!(rc_code == 0u8 && lossy(&out_v[..]) == "one two one\n");
    }

    // sub/gsub: miss, hit on $0, refs==1 SipHash invalidation, refs==2 alias isolation.
    let (cu, ou, _) = vt_run_balanced(
        "BEGIN { s = \"a\" \"xb\"; a[s] = 1; n = gsub(/x/, \"y\", s); print n, s, (s in a), (\"ayb\" in a); t = s; gsub(/y/, \"z\", s); print s, t }",
        "",
        false,
        false,
    );
    assert!(cu == 0u8 && ou == "1 ayb 0 0\nazb ayb\n");
    let (cu2, ou2, _) = vt_run_balanced(
        "{ n = gsub(/foo/, \"bar\"); print n, $0, NF }",
        "no hit here\nfoo and foo\n",
        false,
        false,
    );
    assert!(cu2 == 0u8 && ou2 == "0 no hit here 3\n2 bar and bar 3\n");

    // ConcatAppend single-owner fast path: SipHash invalidation + Strnum clearing + alias isolation.
    let (cc1, oc1, _) = vt_run_balanced(
        "BEGIN { s = \"4\" \"2\"; a[s] = 1; s = s \"!\"; print s, (s in a); t = s; s = s \"?\"; print s, t }",
        "",
        false,
        false,
    );
    assert!(cc1 == 0u8 && oc1 == "42! 0\n42!? 42!\n");

    // CmpV zero-copy RecSpan vs Str (both orders) + modified field + regex ByteSet FS.
    let (cm, om, _) = vt_run_balanced(
        "BEGIN { FS = \"[,;]+\" } { print ($1 == \"ok\"), (\"ok\" == $1), ($0 == \"ok,no\"), ($2 == \"no\"); $2 = \"yes\"; print ($2 == \"yes\") }",
        "ok,no\nok;;no\n",
        false,
        false,
    );
    assert!(cm == 0u8 && om == "1 1 1 1\n1\n1 1 0 1\n1\n");

    // Blood also checks its copies of the opcode numbers against the enum. Instructions are
    // a Rust enum here and have no second set of numbers.
}

#[test]
fn vm_p1_regressions_prefilter_record_local_sprintf_sub_numloop_cli_vars_end_forin_sub_convfmt() {
    // Conjunction prefilters must evaluate remaining conjuncts.
    let (c1a, o1a, _) = vt_run_balanced(
        "/foo/ && NR == 1 { print }",
        "foo1\nfoo2\nbar\nfoo3\n",
        false,
        false,
    );
    assert!(c1a == 0u8 && o1a == "foo1\n");
    let (c1b, o1b, _) = vt_run_balanced("NR == 1 && /foo/ { print }", "foo1\nfoo2\n", false, false);
    assert!(c1b == 0u8 && o1b == "foo1\n");
    let (c1c, o1c, _) = vt_run_balanced(
        "/foo/ && /bar|baz/ { print }",
        "foo\nfoo bar\nfoo qux\nbaz foo\n",
        false,
        false,
    );
    assert!(c1c == 0u8 && o1c == "foo bar\nbaz foo\n");
    let (c1d, o1d, _) = vt_run_balanced(
        "/bar|baz/ && /foo/ { print }",
        "bar\nbar foo\nbaz\nfoo baz\n",
        false,
        false,
    );
    assert!(c1d == 0u8 && o1d == "bar foo\nfoo baz\n");

    // promote_record_locals_func must block globals written by other functions or ARGV getline.
    let (c2a, o2a, _) = vt_run_balanced(
        "function f(n) { if (n > 0) f(n - 1); t = 2 } { t = 1; f(0); print t }",
        "x\ny\n",
        false,
        false,
    );
    assert!(c2a == 0u8 && o2a == "2\n2\n");
    {
        let fs = MemFs::new();
        fs.write("/p2_f1.txt", "a\n");
        fs.write("/p2_f2.txt", "b\n");
        let raw = vec![
            vt_bytes("{ t = 1; getline; print t, $0 }"),
            vt_bytes("/p2_f1.txt"),
            vt_bytes("t=2"),
            vt_bytes("/p2_f2.txt"),
        ];
        let rc2 = fs.exec(&raw);
        let ov2 = fs.stdout();
        assert!(rc2 == 0u8 && lossy(&ov2[..]) == "2 b\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/p2_g1.txt", "a\n");
        fs.write("/p2_g2.txt", "b\n");
        let raw = vec![
            vt_bytes(
                "BEGIN { ARGV[2] = \"t=9\"; ARGV[3] = \"/p2_g2.txt\"; ARGC = 4 } { t = 1; getline v; print t, v }",
            ),
            vt_bytes("/p2_g1.txt"),
        ];
        let rc2b = fs.exec(&raw);
        let ov2b = fs.stdout();
        assert!(rc2b == 0u8 && lossy(&ov2b[..]) == "9 b\n");
    }

    // Step 8b must not drop StL when local is read by sub/gsub or ArrLen.
    let (c3a, o3a, _) = vt_run_balanced(
        "function f(a, n,   s) { if (n > 0) return f(a, n - 1); s = sprintf(\"%s\", a); print s; return sub(/h/, \"H\", s) } BEGIN { print f(\"hello\", 0) }",
        "",
        false,
        false,
    );
    assert!(c3a == 0u8 && o3a == "hello\n1\n");

    // NumLoopPlan preserves string locals, Uninit on 0-iter & untaken branch, and bool &&/||.
    let (c4a, o4a, _) = vt_run_balanced(
        "function f(a, n,   i, s) { if (n > 0) return f(a, n - 1); s = a; for (i = 0; i < 0; i++) s = 1; return s } BEGIN { print f(\"keep\", 0) }",
        "",
        false,
        false,
    );
    assert!(c4a == 0u8 && o4a == "keep\n");
    let (c4b, o4b, _) = vt_run_balanced(
        "BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(c4b == 0u8 && o4b == "<>\n");
    let (c4c, o4c, _) = vt_run_balanced(
        "BEGIN { n = 5; for (i = 0; i < n; i++) { if (i > 10) x = 1; if (i == 3) y = 7 } print \"<\" x \"> <\" y \">\" }",
        "",
        false,
        false,
    );
    assert!(c4c == 0u8 && o4c == "<> <7>\n");
    let (c4d, o4d, _) = vt_run_balanced(
        "BEGIN { a = 2; b = 3; for (i = 0; i < 1; i++) { z1 = (a && b); z2 = (a || b); z3 = (0 && b); z4 = (0 || 0) } print z1, z2, z3, z4 }",
        "",
        false,
        false,
    );
    assert!(c4d == 0u8 && o4d == "1 1 0 0\n");

    // -v x=foo survives 0-iteration loop assigning x = 1.
    let (c5a, o5a, _) = vt_cli(
        [
            "-v",
            "x=foo",
            "BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print x }",
        ],
        "",
    );
    assert!(c5a == 0u8 && o5a == "foo\n");
    let (c5b, o5b, _) = vt_cli(
        [
            "BEGIN { n = 0; if (ARGC > 99) n = 1; getline x; for (i = 0; i < n; i++) x = 1; print x }",
        ],
        "bar\n",
    );
    assert!(c5b == 0u8 && o5b == "bar\n");

    // END retains last record when reading fields via CmpFieldNum (const & dynamic).
    let (c6a, o6a, _) = vt_run_balanced("END { print ($1 == 42) }", "42\n", false, false);
    assert!(c6a == 0u8 && o6a == "1\n");
    let (c6b, o6b, _) = vt_run_balanced("END { k = 1; print ($k == 42) }", "42\n", false, false);
    assert!(c6b == 0u8 && o6b == "1\n");

    // for (a in a) fails cleanly at compile time.
    let (c7, _, e7) = vt_run_balanced(
        "function f(a) { for (a in a) print 1 } BEGIN { x[1] = 1; f(x) }",
        "",
        false,
        false,
    );
    assert!(c7 == 2u8 && e7.is_some());

    // sub slow path (numeric replacement) preserves CONVFMT when rebuilding dirty $0.
    let (c8a, o8a, _) = vt_run_balanced(
        "BEGIN { $1 = 1.5; $2 = \"x\"; sub(/x/, 2); print \"<\" $0 \">\" }",
        "",
        false,
        false,
    );
    assert!(c8a == 0u8 && o8a == "<1.5 2>\n");
    let (c8b, o8b, _) = vt_run_balanced(
        "BEGIN { $1 = 1.5; $2 = \"x\"; sub(/z/, 2); print \"<\" $0 \">\" }",
        "",
        false,
        false,
    );
    assert!(c8b == 0u8 && o8b == "<1.5 x>\n");
    let (c8c, o8c, _) = vt_run_balanced(
        "BEGIN { $1 = 1.5; $2 = \"x\"; k = 0; sub(/x/, 2, $k); print \"<\" $0 \">\" }",
        "",
        false,
        false,
    );
    assert!(c8c == 0u8 && o8c == "<1.5 2>\n");
}

#[test]
fn vm_r2_numloopplan_writeback_def_init_stickiness_and_uninit_copy_regressions() {
    // Writeback preserved when loop can execute more than once (FN_MAIN, outer loop, user fn).
    let (cr1a, or1a, _) = vt_run_balanced(
        "{ for (i = 0; i < 1; i++) y = ++x; print y }",
        "a\nb\n",
        false,
        false,
    );
    assert!(cr1a == 0u8 && or1a == "1\n2\n");
    let (cr1b, or1b, _) = vt_run_balanced(
        "BEGIN { for (k = 0; k < 2; k++) { for (i = 0; i < 1; i++) { if (k == 0) x = 1; else if (x == 0) i = -1 }; print k } }",
        "",
        false,
        false,
    );
    assert!(cr1b == 0u8 && or1b == "0\n1\n");
    let (cr1c, or1c, er1c) = vt_run_balanced(
        "{ for (i = 0; i < 1; i++) { x = x + 1; d = 1 / (x - 2) }; print \"ok\" }",
        "a\nb\n",
        false,
        false,
    );
    assert!(cr1c == 2u8 && or1c == "ok\n" && er1c.is_some());
    let (cr1d, or1d, _) = vt_run_balanced(
        "function bump(n) { if (n > 0) return bump(n - 1); for (i = 0; i < 1; i++) { x = x + 1; y = x + 0 }; return y } BEGIN { print bump(0), bump(0) }",
        "",
        false,
        false,
    );
    assert!(cr1d == 0u8 && or1d == "1 2\n");

    // def_init disqualified whenever any active function can store possibly-Uninit into g.
    let (cr2a, or2a, _) = vt_run_balanced(
        "BEGIN { x = 1; x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(cr2a == 0u8 && or2a == "<>\n");
    let (cr2b, or2b, _) = vt_run_balanced(
        "BEGIN { x = 1; if (ARGC > 0) x = u; for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(cr2b == 0u8 && or2b == "<>\n");
    let (cr2c, or2c, _) = vt_run_balanced(
        "BEGIN { x = 1 } { for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\"; x = u }",
        "a\nb\n",
        false,
        false,
    );
    assert!(cr2c == 0u8 && or2c == "<1>\n<>\n");
    let (cr2d, or2d, _) = vt_run_balanced(
        "function empty(n) { if (n > 0) return empty(n - 1); return } BEGIN { x = 1; x = (ARGC > 0 ? empty(0) : 1); for (i = 0; i < 0; i++) x = 2; print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(cr2d == 0u8 && or2d == "<>\n");

    // StG copying possibly-Uninit vreg inside loop preserves Uninit instead of 0.
    let (cr3a, or3a, _) = vt_run_balanced(
        "BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }",
        "",
        false,
        false,
    );
    assert!(cr3a == 0u8 && or3a == "<>\n");
    let (cr3b, or3b, _) = vt_run_balanced(
        "BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }",
        "",
        false,
        false,
    );
    assert!(cr3b == 0u8 && or3b == "<>\n");
}

#[test]
fn vm_r4_exit_lbl_bypass_monotonic_pass5_movv_and_live_in_out_loop_reg_regressions() {
    // External jumps to exit_lbl do not execute stale exit writebacks.
    let (c1a, o1a, _) = vt_run_balanced(
        "BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }",
        "a\nb\n",
        false,
        false,
    );
    assert!(c1a == 0u8 && o1a == "\n8\n");
    let (c1b, o1b, _) = vt_run_balanced(
        "BEGIN { if (ARGC > 100) { x = 1; while (1) x = 2 } print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(c1b == 0u8 && o1b == "<>\n");
    let (c1c, o1c, _) = vt_run_balanced(
        "BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }",
        "",
        false,
        false,
    );
    assert!(c1c == 0u8 && o1c == "42 7\n");

    // Ternary with AWK_TY_ANY then-arm retains string/uninit type across pass5.
    let (c2a, o2a, _) = vt_run_balanced(
        "BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }",
        "",
        false,
        false,
    );
    assert!(c2a == 0u8 && o2a == "0\n");
    let (c2b, o2b, _) = vt_run_balanced(
        "BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }",
        "",
        false,
        false,
    );
    assert!(c2b == 0u8 && o2b == "0\n");
    let (c2c, o2c, _) = vt_run_balanced(
        "BEGIN { a[1] = \"abc\"; x = (ARGC ? a[1] : 1) } { for (i = 0; i < 1; i++) { y = x + 0; if (!x) x = 1 }; print y }",
        "a\nb\n",
        false,
        false,
    );
    assert!(c2c == 0u8 && o2c == "0\n0\n");
    let (c2d, o2d, _) = vt_run_balanced(
        "function none_v() { return } BEGIN { x = 1; x = (ARGC > 0 ? none_v() : 2); for (i = 0; i < 0; i++) x = 3; print \"<\" x \">\" }",
        "",
        false,
        false,
    );
    assert!(c2d == 0u8 && o2d == "<>\n");

    // Inlined scalar param live-in and live-out of loop are preserved.
    let (c3a, o3a, _) = vt_run_balanced(
        "function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }",
        "",
        false,
        false,
    );
    assert!(c3a == 0u8 && o3a == "8\n");
    let (c3b, o3b, _) = vt_run_balanced(
        "function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; g = f(q) } { for (j = 0; j < 1; j++) { y = (g == 2); g++ }; print y }",
        "a\nb\n",
        false,
        false,
    );
    assert!(c3b == 0u8 && o3b == "0\n0\n");
    let (c3c, o3c, _) = vt_run_balanced(
        "function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }",
        "",
        false,
        false,
    );
    assert!(c3c == 0u8 && o3c == "2\n");
    let (c3d, o3d, _) = vt_run_balanced(
        "function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }",
        "",
        false,
        false,
    );
    assert!(c3d == 0u8 && o3d == "7\n");
}

#[test]
fn vm_invariants_concat_aliasing_gsub_escapes_zero_len_getline_rs_eof_split_alias_array_rebuild_delete_cmpv_utf8()
 {
    // 1. Concat aliasing, self-concat, Strnum clearing on fused ConcatAppend + StG, and empty LHS.
    let (c1, o1, _) = vt_run_balanced(
        "BEGIN { s = \"\"; s = s \"ab\"; t = s; s = s \"cd\"; u = s s; print s, t, u }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "abcd ab abcdabcd\n");
    let (c1s, o1s, _) = vt_run_balanced(
        "{ n = $1; was = (n == 1); n = n \"2\"; print was, n, (n == 12), (n == \"012\") }",
        "01\n",
        false,
        false,
    );
    assert!(c1s == 0u8 && o1s == "1 012 0 1\n");
    let (c1b, o1b, _) = vt_run_balanced(
        "{ x = $1; y = x; x = x \":\" $2; print x, y, $1 }",
        "01 2\n",
        false,
        false,
    );
    assert!(c1b == 0u8 && o1b == "01:2 01 01\n");

    // 2. gsub &, \\&, \\\\, \\\\&, and zero-length matches (default and POSIX).
    let (c2a, o2a, _) = vt_run_balanced(
        "BEGIN { s = \"a1b2\"; n1 = gsub(/[0-9]/, \"[&]\", s); t = \"x\"; n2 = gsub(/x/, \"\\\\&\", t); u = \"ab\"; n3 = gsub(//, \"-\", u); v = \"aba\"; n4 = gsub(/a*/, \"X\", v); print n1, s, n2, t, n3, u, n4, v }",
        "",
        false,
        false,
    );
    assert!(c2a == 0u8 && o2a == "2 a[1]b[2] 1 & 3 -a-b- 2 XbX\n");
    let (c2b, o2b, _) = vt_run_balanced(
        "BEGIN { w = \"bb\"; n5 = gsub(/a*/, \"X\", w); print n5, w }",
        "",
        false,
        false,
    );
    assert!(c2b == 0u8 && o2b == "3 XbXbX\n");
    let (c2p, o2p, _) = vt_run_balanced(
        "BEGIN { s = \"x\"; gsub(/x/, \"\\\\\\\\\", s); t = \"x\"; gsub(/x/, \"\\\\&\", t); print s, t }",
        "",
        true,
        false,
    );
    assert!(c2p == 0u8 && o2p == "\\ &\n");

    // 3. getline EOF (including missing trailing newline), custom single-byte RS, alias preservation across last-use drop.
    let (c3, o3, _) = vt_run_balanced(
        "BEGIN { RS = \";\"; saved = \"\"; while ((r = (getline line)) > 0) { if (saved == \"\") saved = line; out = out \"[\" line \"]\" } print r, saved, out }",
        "alpha;beta;gamma",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "0 alpha [alpha][beta][gamma]\n");
    let (c3b, o3b, _) = vt_run_balanced(
        "{ a = $0; r1 = (getline b); r2 = (getline c); print r1, r2, a, b, c }",
        "L1\nL2\n",
        false,
        false,
    );
    assert!(c3b == 0u8 && o3b == "1 0 L1 L2 \n");
    // Stale v_reg reuse vs live alias inside loop with getline < file.
    {
        let fs = MemFs::new();
        fs.write("/w3c_gl.txt", "first\nsecond\nthird");
        let raw = vec![vt_bytes(
            "BEGIN { f = \"/w3c_gl.txt\"; while ((getline ln < f) > 0) { tot += length(ln); if (tot == 5) keep = ln } r = (getline ln < f); close(f); print tot, keep, r }",
        )];
        let rc = fs.exec(&raw);
        let ov = fs.stdout();
        assert!(rc == 0u8 && lossy(&ov[..]) == "16 first 0\n");
    }

    // 4. split self-alias (`split(a[1], a, "/")`) and length-change reuse safety.
    let (c4, o4, _) = vt_run_balanced(
        "BEGIN { n1 = split(\"p/q/r/s\", a, \"/\"); n2 = split(\"x/y/z\", a, \"/\"); a[1] = \"u/v/w\"; n3 = split(a[1], a, \"/\"); print n1, n2, n3, a[1], a[2], a[3] }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "4 3 3 u v w\n");

    // 5. AwkArray rebuild_table + hash_lo_pages + for-in delete across >100 entries + field hash cache invalidation.
    let (c5, o5, _) = vt_run_balanced(
        "BEGIN { for (i = 0; i < 150; i++) a[\"k\" i] = i; s = 0; for (k in a) { s += a[k]; delete a[k] } n = 0; for (k in a) n++; print s, n }",
        "",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "11175 0\n");
    let (c5b, o5b, _) = vt_run_balanced(
        "{ a[$1]++; $1 = \"mut\"; b[$1]++; print a[\"orig\"], b[\"mut\"], (\"mut\" in a) }",
        "orig\n",
        false,
        false,
    );
    assert!(c5b == 0u8 && o5b == "1 1 0\n");

    // 6. pass8d CmpV unboxing with uninit numeric globals.
    let (c6, o6, _) = vt_run_balanced(
        "BEGIN { print (u == 0), (u == \"\"), (u < 1), (u == v); u = 5; v = 5; print (u == v), (u != 0), (u < 3) }",
        "",
        false,
        false,
    );
    assert!(c6 == 0u8 && o6 == "1 1 1 1\n1 1 0\n");

    // 7. PrefilterPlan + NR/FNR + Guard-equivalent + UTF-8 tolower/toupper/index.
    let (c7, o7, _) = vt_run_balanced(
        "/alpha|beta/ { n++; last = NR } END { print n, last }",
        "zero\nalpha\nnope\nbeta\ntail\n",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "2 4\n");
    let (c8, o8, _) = vt_run_balanced(
        "{ s = tolower($0); t = toupper(\"cafe\"); print s, t, index(s, \"cafe\"), index(s, \"zzz\") }",
        "HELLO Cafe WORLD\n",
        false,
        false,
    );
    assert!(c8 == 0u8 && o8 == "hello cafe world CAFE 7 0\n");
    let mut tl = Vec::<u8>::new();
    utf_tolower_into("HELLO Café WORLD", UTF8, &mut tl);
    assert!(eq(&tl[..], "hello café world"));
    let mut tu = Vec::<u8>::new();
    utf_toupper_into("café", UTF8, &mut tu);
    assert!(eq(&tu[..], "CAFÉ"));
    assert!(utf_index("hello café world", "café", UTF8) == 7);
    assert!(utf_index("hello café world", "zzz", UTF8) == 0);
}

#[test]
fn vm_sub_gsub_on_nr_and_fnr_under_active_prefilter_main_end_helper_memfs() {
    let (c1, o1, _) = vt_run_balanced(
        "/hit/ { print sub(/^3$/, \"9\", NR) }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "1\n");
    let (c1b, o1b, _) = vt_run_balanced(
        "/hit/ { print sub(/^3$/, \"9\", NR), NR }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c1b == 0u8 && o1b == "1 9\n");
    let (c2, o2, _) = vt_run_balanced(
        "/match/ { print sub(/5/, \"5\", NR) }",
        "a\nb\nc\nd\nmatch\n",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "1\n");
    let (c3, o3, _) = vt_run_balanced(
        "/hit/ { print gsub(/^3$/, \"9\", FNR) }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "1\n");
    let (c3b, o3b, _) = vt_run_balanced(
        "/hit/ { print gsub(/^3$/, \"9\", FNR), FNR }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c3b == 0u8 && o3b == "1 9\n");
    let (c4, o4, _) = vt_run_balanced(
        "/match/ { } END { print sub(/^3$/, \"9\", NR) }",
        "match\na\nb\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "1\n");
    let (c5, o5, _) = vt_run_balanced(
        "/match/ { } END { print sub(/^3$/, \"9\", NR) }",
        "a\nb\nc\n",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1\n");
    let (c6, o6, _) = vt_run_balanced(
        "/match/ { } END { print gsub(/^3$/, \"9\", FNR) }",
        "a\nb\nc\n",
        false,
        false,
    );
    assert!(c6 == 0u8 && o6 == "1\n");
    let (c7, o7, _) = vt_run_balanced(
        "function h(n) { if (n > 0) return h(n - 1); return sub(/^3$/, \"9\", NR) } /hit/ { print h(0) }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "1\n");
    // Multi-file MemFs: FNR resets on file 2 and counts skipped leading lines.
    {
        let fs = MemFs::new();
        fs.write("/w3c_f1.txt", "x\ny\n");
        fs.write("/w3c_f2.txt", "a\nhit\n");
        let raw = vec![
            vt_bytes("/hit/ { print gsub(/^2$/, \"9\", FNR) }"),
            vt_bytes("/w3c_f1.txt"),
            vt_bytes("/w3c_f2.txt"),
        ];
        let rc = fs.exec(&raw);
        let ov = fs.stdout();
        assert!(rc == 0u8 && lossy(&ov[..]) == "1\n");
    }
}

#[test]
fn vm_subop_and_getline_direct_effect_regressions_nf_fs_nr_3_array_end() {
    // sub on $3 under lazy field splitting rebuilds $0 cleanly.
    let (c1, o1, _) = vt_run_balanced(
        "{ n = sub(/a/, \"b\", $3); print n, $0 }",
        "x y cat z\n",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "1 x y cbt z\n");
    // sub on NF in main truncates $0; sub on NF in END preserves last record under active prefilter.
    let (c2, o2, _) = vt_run_balanced(
        "{ n = sub(/2/, \"1\", NF); print n, NF, $0 }",
        "alpha beta\n",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "1 1 alpha\n");
    let (c3, o3, _) = vt_run_balanced(
        "/hit/ { } END { print sub(/3/, \"9\", NF) }",
        "a b c\nd e f\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "1\n");
    let (c3b, o3b, _) = vt_run_balanced(
        "/hit/ { } END { n = sub(/3/, \"2\", NF); print n, NF, $0 }",
        "a b c\nd e f\n",
        false,
        false,
    );
    assert!(c3b == 0u8 && o3b == "1 2 d e\n");
    // sub on FS updates subsequent record splitting.
    let (c4, o4, _) = vt_run_balanced(
        "NR == 1 { sub(/ /, \",\", FS) } NR == 2 { print $1, $2 }",
        "h\np,q\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "p q\n");
    // gsub on NR under prefilter.
    let (c5, o5, _) = vt_run_balanced(
        "/hit/ { print gsub(/3/, \"9\", NR), NR }",
        "a\nb\nhit\n",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1 9\n");
    // sub on missing array element vivifies the key even when count == 0.
    let (c6, o6, _) = vt_run_balanced(
        "BEGIN { n = sub(/zzz/, \"x\", a[\"k\"]); print n, (\"k\" in a), \"<\" a[\"k\"] \">\" }",
        "",
        false,
        false,
    );
    assert!(c6 == 0u8 && o6 == "0 1 <>\n");
    // getline into $2, FS, NF, NR from MemFs file.
    {
        let fs = MemFs::new();
        fs.write("/eff_in.txt", "a b c\nx,y\n");
        fs.write("/eff_f2.txt", "NEW\n");
        let r1 = fs.exec(&[
            vt_bytes("NR == 1 { getline $2 < \"/eff_f2.txt\"; print $0 }"),
            vt_bytes("/eff_in.txt"),
        ]);
        let o1v = fs.stdout();
        assert!(r1 == 0u8 && lossy(&o1v[..]) == "a NEW c\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/eff_in.txt", "a b c\nx,y\n");
        fs.write("/eff_f2.txt", "NEW\n");
        let r1e = fs.exec(&[
            vt_bytes("/hit/ { } END { getline $2 < \"/eff_f2.txt\"; print $0 }"),
            vt_bytes("/eff_in.txt"),
        ]);
        let o1ev = fs.stdout();
        assert!(r1e == 0u8 && lossy(&o1ev[..]) == "x,y NEW\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/eff_in.txt", "a b c\nx,y\n");
        fs.write("/eff_fs.txt", ",\n");
        let r2 = fs.exec(&[
            vt_bytes("NR == 1 { getline FS < \"/eff_fs.txt\" } NR == 2 { print $1, $2 }"),
            vt_bytes("/eff_in.txt"),
        ]);
        let o2v = fs.stdout();
        assert!(r2 == 0u8 && lossy(&o2v[..]) == "x y\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/eff_in.txt", "a b c\nx,y\n");
        fs.write("/eff_nf.txt", "2\n");
        let r3 = fs.exec(&[
            vt_bytes("NR == 1 { getline NF < \"/eff_nf.txt\"; print NF, $0 }"),
            vt_bytes("/eff_in.txt"),
        ]);
        let o3v = fs.stdout();
        assert!(r3 == 0u8 && lossy(&o3v[..]) == "2 a b\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/eff_in.txt", "a b c\nx,y\n");
        fs.write("/eff_nr.txt", "42\n");
        let r4 = fs.exec(&[
            vt_bytes("NR == 1 { getline NR < \"/eff_nr.txt\"; print NR }"),
            vt_bytes("/eff_in.txt"),
        ]);
        let o4v = fs.stdout();
        assert!(r4 == 0u8 && lossy(&o4v[..]) == "42\n");
    }
    // Unredirected getline into NR/FNR advances counters and clears old overrides before target assignment.
    let (c7, o7, e7) = vt_run_balanced(
        "BEGIN { getline NR; print NR,FNR; getline FNR; print NR,FNR }",
        "23\n45\n",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "23 1\n24 45\n" && e7.is_none());
}

#[test]
fn vm_unresolvedarg_promoted_to_array_fails_in_scalar_context_and_field_sub_error_frees_strid() {
    // Short 3-function chains are rejected statically by pass2_callgraph_and_kinds.
    let (cs1, _, es1) = vt_run_balanced(
        "function g(x){x[1]=1} function h(b){g(b); b=2} function f(a){h(a)} BEGIN{f()}",
        "",
        false,
        false,
    );
    assert!(cs1 == 2u8);
    let msg = es1.expect("error");
    assert!(msg == "variable or parameter used as both scalar and array across call");
    let (cs2, _, es2) = vt_run_balanced(
        "function g(x){x[1]=1} function h(b){g(b); return b+0} function f(a){h(a)} BEGIN{f()}",
        "",
        false,
        false,
    );
    assert!(cs2 == 2u8);
    let msg = es2.expect("error");
    assert!(msg == "variable or parameter used as both scalar and array across call");
    // Past pass2's 64-iteration cap, the VM catches the promoted UnresolvedArg at runtime.
    let want = "attempt to use array in a scalar context";
    let (c1, _, e1) = vt_run_balanced(vt_zigzag_unresolved_awk("b=2"), "", false, false);
    assert!(c1 == 2u8);
    let msg = e1.expect("error");
    assert!(msg == want);
    let (c2, _, e2) = vt_run_balanced(vt_zigzag_unresolved_awk("return b+0"), "", false, false);
    assert!(c2 == 2u8);
    let msg = e2.expect("error");
    assert!(msg == want);
    let (c3, _, e3) = vt_run_balanced(
        vt_zigzag_unresolved_awk("sub(/a/, \"b\", b)"),
        "",
        false,
        false,
    );
    assert!(c3 == 2u8);
    let msg = e3.expect("error");
    assert!(msg == want);
    let (c4, _, e4) = vt_run_balanced(vt_zigzag_unresolved_awk("sub(/a/, 1, b)"), "", false, false);
    assert!(c4 == 2u8);
    let msg = e4.expect("error");
    assert!(msg == want);
    let (c5, _, e5) = vt_run_balanced(vt_zigzag_unresolved_awk("getline b"), "hi\n", false, false);
    assert!(c5 == 2u8);
    let msg = e5.expect("error");
    assert!(msg == want);
    let (c6, _, e6) = vt_run_balanced(vt_zigzag_unresolved_awk("getline b"), "hi", false, false);
    assert!(c6 == 2u8);
    let msg = e6.expect("error");
    assert!(msg == want);
    let (c6b, _, e6b) = vt_run_balanced(
        vt_zigzag_unresolved_awk("getline b < \"-\""),
        "hi\n",
        false,
        false,
    );
    assert!(c6b == 2u8);
    let msg = e6b.expect("error");
    assert!(msg == want);
    // Uncommitted UnresolvedArg remains usable as a scalar.
    let (c7, o7, e7) = vt_run_balanced(
        "function h(b){b=2; return b+1} function f(a){return h(a) + (a == \"\" ? 10 : 0)} BEGIN{print f()}",
        "",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "13\n" && e7.is_none());
    // General-path sub on $0 failing in vm_set_field (invalid FS regex) releases nval cleanly.
    let (c8, _, e8) = vt_run_balanced(
        "BEGIN{$0=\"x\"; FS=\"[a\"; sub(/x/, 1, $0)}",
        "",
        false,
        false,
    );
    assert!(c8 == 2u8);
    let msg = e8.expect("error");
    assert!(msg == "unterminated bracket expression");
}

#[test]
fn vm_unconverged_scalar_before_array_fails_as_scalar_and_preserves_disjoint_snapshots() {
    let want_scalar = "attempt to use scalar in an array context";
    let want_array = "attempt to use array in a scalar context";
    // Scalar committed before the call fails in c258 as scalar-in-array-context.
    let (s1, _, es1) = vt_run_balanced(
        vt_zigzag_unresolved_prog("b=2; c1(b)", "c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(s1 == 2u8);
    let msg = es1.expect("error");
    assert!(msg == want_scalar);
    let (s2, _, es2) = vt_run_balanced(
        vt_zigzag_unresolved_prog("t=b+0; c1(b); return t", "c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(s2 == 2u8);
    let msg = es2.expect("error");
    assert!(msg == want_scalar);
    let (s3, _, es3) = vt_run_balanced(
        vt_zigzag_unresolved_prog("c1(b); print b", "a=1; c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(s3 == 2u8);
    let msg = es3.expect("error");
    assert!(msg == want_scalar);
    let (s4, _, es4) = vt_run_balanced(
        vt_zigzag_unresolved_prog("c1(b, b=2)", "c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(s4 == 2u8);
    let msg = es4.expect("error");
    assert!(msg == want_scalar);
    // Multi-arg call with pure trailing arg still avoids eager scalar snapshotting.
    let (a1, _, ea1) = vt_run_balanced(
        vt_zigzag_unresolved_prog("c1(b, 1); b=2", "c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(a1 == 2u8);
    let msg = ea1.expect("error");
    assert!(msg == want_array);
    // Unreached scalar branch after the call does not block runtime array promotion.
    let (d1, od1, ed1) = vt_run_balanced(
        vt_zigzag_unresolved_prog("c1(b); if (0) b=2", "c0(a)", "BEGIN{f()}\n"),
        "",
        false,
        false,
    );
    assert!(d1 == 0u8 && od1.is_empty() && ed1.is_none());
    // Disjoint scalar components still snapshot in evaluation order alongside an unconverged chain.
    let (p1, op1, ep1) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; print p(x, x=2), x, h(1)}\n",
        ),
        "",
        false,
        false,
    );
    assert!(p1 == 0u8 && op1 == "1 2 2 1 2 2\n" && ep1.is_none());
}

#[test]
fn vm_unconverged_same_component_scalar_snapshots_preserve_evaluation_order() {
    // Untaken c0(x) places global x and h.z (sharing p's formal) in c258's array component.
    let (g1, og1, eg1) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return x \" \" y}\nfunction h(z){return p(z, z=2) \" \" z}\nBEGIN{x=1; if(NR) c0(x); print p(x, x=2), x, h(1)}\n",
        ),
        "",
        false,
        false,
    );
    assert!(g1 == 0u8 && og1 == "1 2 2 1 2 2\n" && eg1.is_none());
    let (g2, og2, eg2) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function bump(){x=9; return 9}\nfunction p(x, y){return x \" \" y}\nBEGIN{x=4; if(NR) c0(x); print p(x, bump()), x}\n",
        ),
        "",
        false,
        false,
    );
    assert!(g2 == 0u8 && og2 == "4 9 9\n" && eg2.is_none());
    // Local directly passed to untaken c0(z): committed scalar, uninit, dynamic string, repeated, and looped.
    let (l1, ol1, el1) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return x \" \" y}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h(1)}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l1 == 0u8 && ol1 == "1 2 2\n" && el1.is_none());
    let (l2, ol2, el2) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z){if(NR) c0(z); return p(z, z=2) \" \" z}\nBEGIN{print h()}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l2 == 0u8 && ol2 == "[][2] 2\n" && el2.is_none());
    let (l3, ol3, el3) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, s){s=sprintf(\"%s\",\"hi\"); z=s; if(NR) c0(z); return p(z, z=z \"!\") \" \" z}\nBEGIN{print h()}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l3 == 0u8 && ol3 == "[hi][hi!] hi!\n" && el3.is_none());
    let (l4, ol4, el4) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function q(a, b, c){return a \" \" b \" \" c}\nfunction h(z){if(NR) c0(z); return q(z, z=2, z) \" \" z}\nBEGIN{print h(1)}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l4 == 0u8 && ol4 == "1 2 2 2\n" && el4.is_none());
    let (l5, ol5, el5) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); b=2",
            "c0(a)",
            "function p(x, y){return \"[\" x \"][\" y \"]\"}\nfunction h(z, i, out){if(NR) c0(z); out=\"\"; for(i=0;i<2;i++){z=sprintf(\"v%d\",i); out=out p(z, z=z \"!\") \";\"} return out}\nBEGIN{print h()}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l5 == 0u8 && ol5 == "[v0][v0!];[v1][v1!];\n" && el5.is_none());
    // Local promoted to array by a later argument still binds as array alias (not scalar snapshot).
    let (l6, _, el6) = vt_run_balanced(
        vt_zigzag_unresolved_prog(
            "c1(b); if(0) b=2",
            "c0(a)",
            "function mk(z){c0(z); return 9}\nfunction p(x, y){return x}\nfunction h(z){if(0) z=1; return p(z, mk(z))}\nBEGIN{print h()}\n",
        ),
        "",
        false,
        false,
    );
    assert!(l6 == 2u8);
    let msg = el6.expect("error");
    assert!(msg == "attempt to use array in a scalar context");
    // Converged short chains still reject cross-call scalar/array conflicts at compile time.
    let (cs, _, ecs) = vt_run_balanced(
        "function c0(b){b[1]=1} function p(u, v){return u \" \" v} BEGIN{x=1; if(NR) c0(x); print p(x, x=2)}",
        "",
        false,
        false,
    );
    assert!(cs == 2u8);
    let msg = ecs.expect("error");
    assert!(msg == "variable or parameter used as both scalar and array across call");
}

#[test]
fn vm_exec_raw_args_sandboxed_enforces_safe_mode_and_preserves_raw_non_utf_8_args() {
    let blocked = [
        "BEGIN { system(\"echo no\") }",
        "BEGIN { print 1 | \"cat\" }",
        "BEGIN { printf \"%s\", \"x\" | \"cat\" }",
        "BEGIN { \"echo hi\" | getline x }",
        "BEGIN { print 1 > \"/out.txt\" }",
        "BEGIN { print 1 >> \"/out.txt\" }",
        "BEGIN { getline x < \"/data.txt\" }",
        "BEGIN { ARGV[1] = \"/secret.txt\"; ARGC = 2 } { print }",
    ];
    for src in blocked {
        let (code, out_v, err_s) = vt_cli_sandboxed("awk", &[vt_bytes(src)], "", false);
        assert!(code == 2u8);
        assert!(out_v.is_empty());
        assert!(err_s.contains("safe mode:"));
    }

    // ENVIRON stays empty in sandboxed mode even when the host env tape contains entries.
    let (ce, out_e, err_e) = vt_cli_sandboxed(
        "awk",
        &[vt_bytes("BEGIN { print (\"SECRET\" in ENVIRON) }")],
        "",
        true,
    );
    assert!(ce == 0u8 && err_e.is_empty() && eq(&out_e[..], "0\n"));

    // `-f` still reads through the caller's `Fs`, while enforcing safe mode on its source;
    // explicit `-safe` / `--sandbox` continues to reject `-f`.
    let (cf_ok, out_f, err_f) = vt_cli_sandboxed(
        "awk",
        &[vt_bytes("-f"), vt_bytes("/prog.awk"), vt_bytes("/data.txt")],
        "",
        false,
    );
    assert!(cf_ok == 0u8 && err_f.is_empty() && eq(&out_f[..], "P:ok\n"));

    let (cf_evil, _, err_evil) = vt_cli_sandboxed(
        "awk",
        &[vt_bytes("-f"), vt_bytes("/evil.awk"), vt_bytes("/data.txt")],
        "",
        false,
    );
    assert!(cf_evil == 2u8 && err_evil.contains("safe mode:"));

    let (cf_safe, _, err_safe) = vt_cli_sandboxed(
        "awk",
        &[
            vt_bytes("-safe"),
            vt_bytes("-f"),
            vt_bytes("/prog.awk"),
            vt_bytes("/data.txt"),
        ],
        "",
        false,
    );
    assert!(cf_safe == 2u8 && err_safe.contains("safe mode:"));

    let (cf_sb, _, err_sb) = vt_cli_sandboxed(
        "awk",
        &[
            vt_bytes("--sandbox"),
            vt_bytes("-f"),
            vt_bytes("/prog.awk"),
            vt_bytes("/data.txt"),
        ],
        "",
        false,
    );
    assert!(cf_sb == 2u8 && err_sb.contains("safe mode:"));

    // Raw non-UTF-8 bytes in prog_name, -v value, and ARGV operands round-trip intact.
    let raw_prog = [b'a', 0xffu8, b'k'];
    let mut raw_v = Vec::<u8>::new();
    raw_v.push_str("k=");
    raw_v.push(0xfeu8);
    raw_v.push(0x80u8);
    let raw_arg = b"x\xffy".to_vec();
    let (cr, out_r, err_r) = vt_cli_sandboxed(
        raw_prog,
        &[
            vt_bytes("-v"),
            raw_v,
            vt_bytes("BEGIN { print ARGV[0], k, ARGV[1] }"),
            raw_arg,
        ],
        "",
        false,
    );
    assert!(cr == 0u8 && err_r.is_empty());
    let want_r = [
        b'a', 0xffu8, b'k', b' ', 0xfeu8, 0x80u8, b' ', b'x', 0xffu8, b'y', b'\n',
    ];
    assert!(eq(&out_r[..], want_r));
}

#[test]
fn vm_recspan_vs_recspan_compare_and_borrowed_concat() {
    // Unmodified input fields carry Strnum provenance: 010 == 10 and 2 < 10 compare numerically.
    let (c1, o1, _) = vt_run_balanced(
        "{ print ($1 == $2), ($1 < $2), ($1 > $2) }",
        "010 10\n2 10\n10 10\n",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "1 0 0\n0 1 0\n1 0 0\n");

    // String literals stay byte-compared, and Strnum field vs Str literal is a string compare.
    let (c2, o2, _) = vt_run_balanced(
        "BEGIN { print (\"010\" == \"10\"), (\"2\" < \"10\") } { print ($1 == \"10\") }",
        "010\n",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "0 0\n0\n");

    // Borrowed RecSpan concat ($1 $2), self-concat ($1 $1), and original field bytes.
    let (c3, o3, _) = vt_run_balanced(
        "{ print ($1 $2), ($1 $1), $0 }",
        "foo bar\n010 10\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "foobar foofoo foo bar\n01010 010010 010 10\n");

    // Mutated field: modified Str compares as Str against Strnum field and concatenates.
    let (c4, o4, _) = vt_run_balanced(
        "{ $1 = \"10\"; print ($1 == $2), ($0 == \"10 010\"), ($1 $2) }",
        "x 010\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "0 1 10010\n");

    // Mutated field invalidates $0: rebuilt $0 compares as plain Str, RecSpan vs modified falls back.
    let (c5, o5, _) = vt_run_balanced(
        "{ $2 = \"20\"; print ($0 == $0), ($0 == \"10 20\"), ($1 == $2), ($1 < $2), ($1 $2) }",
        "10 30\n",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1 1 0 1 1020\n");

    // Past-NF $2 is uninitialized (not an empty string constant): $2 == $1 compares numerically.
    let (c6, o6, _) = vt_run_balanced("{ print ($2 == $1), ($2 == \"\") }", "0\n", false, false);
    assert!(c6 == 0u8 && o6 == "1 1\n");

    // Rebuilt $0 after modifying $2 compares correctly against $1 (RecSpan-vs-RecSpan).
    let (c7, o7, _) = vt_run_balanced(
        "BEGIN { OFS = \"\" } { $2 = \"\"; print ($0 == $1), ($0 == \"0\") }",
        "0 x\n",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "11\n");

    // Leading-space and length-changing rebuilds keep unmodified field slices accurate.
    let (c8, o8, _) = vt_run_balanced(
        "{ $2 = \"c\"; print ($0 $1), ($1 == $0) }",
        "  a b\n",
        false,
        false,
    );
    assert!(c8 == 0u8 && o8 == "a ca 0\n");
    let (c9, o9, _) = vt_run_balanced(
        "BEGIN { OFS = \"--\" } { $1 = \"xxy\"; print $0, $2, ($0 $2), ($2 == \"b\") }",
        "a b\n",
        false,
        false,
    );
    assert!(c9 == 0u8 && o9 == "xxy--b--b--xxy--bb--1\n");
}

#[test]
fn vm_reject_scalar_cli_and_between_file_assignments_to_array_names() {
    // -v (separate and attached) fails on a global array name before BEGIN runs.
    let (c1, o1, e1) = vt_cli(["-v", "a=1", "BEGIN { a[1] = 2; print a[1] }"], "");
    assert!(c1 == 2u8 && o1.is_empty() && e1.contains("can't assign to a; it's an array name"));

    let (c1b, o1b, e1b) = vt_cli(["-va=hello", "BEGIN { a[1] = 2; print a[1] }"], "");
    assert!(c1b == 2u8 && o1b.is_empty() && e1b.contains("can't assign to a; it's an array name"));

    // Global array inferred through a callee parameter is also rejected.
    let (c2, o2, e2) = vt_cli(
        [
            "-v",
            "a=1",
            "function f(x) { x[1] = 2 } BEGIN { f(a); print \"ok\" }",
        ],
        "",
    );
    assert!(c2 == 2u8 && o2.is_empty() && e2.contains("can't assign to a; it's an array name"));

    // Scalar control and uncommitted length() variable remain assignable via -v.
    let (cs1, os1, es1) = vt_cli(["-v", "s=7", "BEGIN { a[1] = 2; print s, a[1] }"], "");
    assert!(cs1 == 0u8 && os1 == "7 2\n" && es1.is_empty());

    let (cu, ou, eu) = vt_cli(["-v", "u=abc", "BEGIN { print length(u) }"], "");
    assert!(cu == 0u8 && ou == "3\n" && eu.is_empty());

    // Between-file ARGV assignment to an array name stops before the second file and END.
    {
        let fs = MemFs::new();
        fs.write("/arr_f1.txt", "one\n");
        fs.write("/arr_f2.txt", "two\n");
        let raw = vec![
            vt_bytes("BEGIN { a[1] = 2 } { print $0 } END { print a[1] }"),
            vt_bytes("/arr_f1.txt"),
            vt_bytes("a=hello"),
            vt_bytes("/arr_f2.txt"),
        ];
        let code = fs.exec(&raw);
        let ov = fs.stdout();
        let ev = fs.stderr();
        let out_s = lossy(&ov[..]);
        let err_s = lossy(&ev[..]);
        assert!(code == 2u8);
        assert!(out_s == "one\n");
        assert!(err_s.contains("can't assign to a; it's an array name"));
    }

    // Between-file scalar control succeeds alongside an array.
    {
        let fs = MemFs::new();
        fs.write("/scl_f1.txt", "one\n");
        fs.write("/scl_f2.txt", "two\n");
        let raw = vec![
            vt_bytes("-v"),
            vt_bytes("s=first"),
            vt_bytes("BEGIN { a[1] = 2 } { print s, $0 } END { print s, a[1] }"),
            vt_bytes("/scl_f1.txt"),
            vt_bytes("s=second"),
            vt_bytes("/scl_f2.txt"),
        ];
        let code = fs.exec(&raw);
        let ov = fs.stdout();
        let ev = fs.stderr();
        let out_s = lossy(&ov[..]);
        let err_s = lossy(&ev[..]);
        assert!(code == 0u8);
        assert!(out_s == "first one\nsecond two\nsecond 2\n");
        assert!(err_s.is_empty());
    }

    // CompiledProg preserves global_arr_slot, and rejected assign_named_var leaves g_v uninit and StrPool balanced.
    let prog = compile_src("BEGIN { a[1] = 2; s = 0 }", UTF8, false).unwrap();
    assert!(prog.globals.iter().filter(|g| g.1).count() == 1);
    assert!(prog.globals.contains(&("a".into(), true)));
    assert!(prog.globals.contains(&("s".into(), false)));

    let live = crate::bstr::live();
    {
        let _fs = MemFs::new();
        let opt = Options {
            posix: false,
            utf8: UTF8,
            safe: false,
        };
        let mut vm = Vm::new(&prog, &[], opt);
        let err_opt = vm.assign_arg(b"a", b"heap_value").err().map(|e| e.msg);
        let a = prog.globals.iter().position(|g| g.0 == "a").unwrap();
        let g_uninit = matches!(vm.c.globals[a], Value::Uninit);
        let m = err_opt.expect("error");
        assert!(m == "can't assign to a; it's an array name");
        assert!(g_uninit);
    }
    assert_eq!(crate::bstr::live(), live, "strings still alive");
}
#[test]
fn vm_counted_for_reduction_bailouts_aliasing_and_64b_case_conversion() {
    // >64B field under tolower/toupper alongside exact 64B field under Encoding.Single.
    let mut f64_u = Vec::<u8>::with_capacity(64);
    for _ in 0..64 {
        f64_u.push(b'A')
    }
    let mut f65_u = Vec::<u8>::with_capacity(65);
    for _ in 0..65 {
        f65_u.push(b'B')
    }
    let mut line = Vec::<u8>::new();
    line.push_str("Hi ");
    line.push_bytes(&f64_u[..]);
    line.push(b' ');
    line.push_bytes(&f65_u[..]);
    line.push(b' ');
    line.push_bytes(&f65_u[..]);
    line.push_str(" hi\n");
    let (cl, ol, el) = vt_run_balanced_enc(
        "{ for (i = 1; i <= NF; i++) c[tolower($i)]++ } END { print length(c), c[\"hi\"], c[tolower($2)], c[tolower($3)], i }",
        &line[..],
        SINGLE,
        false,
        false,
    );
    assert!(cl == 0u8 && ol == "3 2 1 2 6\n" && el.is_none());
    let (cu, ou, eu) = vt_run_balanced_enc(
        "{ for (i = 1; i <= NF; i++) c[toupper($i)]++ } END { print c[$3], c[$2], c[\"HI\"], length(c), i }",
        &line[..],
        SINGLE,
        false,
        false,
    );
    assert!(cu == 0u8 && ou == "2 1 2 3 6\n" && eu.is_none());

    // NaN start via sqrt(-1) and "+nan"+0, plus 0/0 division-by-zero, plus float start.
    let (cn1, on1, en1) = vt_run_balanced_enc(
        "{ for (i = sqrt(-1); i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }",
        "a b c\n",
        SINGLE,
        false,
        false,
    );
    assert!(cn1 == 0u8 && on1 == "0 1\n" && en1.is_none());
    let (cn2, on2, en2) = vt_run_balanced_enc(
        "{ for (i = \"+nan\" + 0; i <= NF; i++) c[$i]++ } END { print length(c), (i != i) }",
        "a b c\n",
        SINGLE,
        false,
        false,
    );
    assert!(cn2 == 0u8 && on2 == "0 1\n" && en2.is_none());
    let (cn3, _, en3) = vt_run_balanced_enc(
        "{ for (i = 0/0; i <= NF; i++) c[$i]++ }",
        "a b\n",
        SINGLE,
        false,
        false,
    );
    let cn3_ok = match en3 {
        Some(m) => m.contains("division by zero"),
        None => false,
    };
    assert!(cn3 == 2u8 && cn3_ok);
    let (cf, of, ef) = vt_run_balanced_enc(
        "{ for (i = 1.5; i <= NF; i++) c[$i]++ } END { print c[\"a\"], c[\"b\"], c[\"c\"], length(c), i }",
        "a b c\n",
        SINGLE,
        false,
        false,
    );
    assert!(cf == 0u8 && of == "1 1  3 3.5\n" && ef.is_none());

    // Non-string/float bailout mid-loop for kind 4 (c[a[i]]++) and kind 5 (c[i] += length(a[i])).
    let (cb1, ob1, eb1) = vt_run_balanced_enc(
        "BEGIN { n = split(\"x y z\", a); a[2] = 3.5; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"x\"], c[\"3.5\"], c[\"z\"], length(c) }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(cb1 == 0u8 && ob1 == "1 1 1 3\n" && eb1.is_none());
    let (cb2, ob2, eb2) = vt_run_balanced_enc(
        "BEGIN { n = split(\"a bb ccc\", a); split(\"10 20 30\", c); a[2] = 1.5; c[3] = 0.5; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(cb2 == 0u8 && ob2 == "11 23 3.5\n" && eb2.is_none());

    // c == a aliasing for kind 4 and kind 5.
    let (ca1, oa1, ea1) = vt_run_balanced_enc(
        "BEGIN { n = split(\"x y z\", a); for (i = 1; i <= n; i++) a[a[i]]++; print a[\"x\"], a[\"y\"], a[\"z\"], a[1], length(a) }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ca1 == 0u8 && oa1 == "1 1 1 x 6\n" && ea1.is_none());
    let (ca2, oa2, ea2) = vt_run_balanced_enc(
        "BEGIN { n = split(\"1 22 333\", a); for (i = 1; i <= n; i++) a[i] += length(a[i]); print a[1], a[2], a[3] }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ca2 == 0u8 && oa2 == "2 24 336\n" && ea2.is_none());

    // split_keys array with delete hole.
    let (ch1, oh1, eh1) = vt_run_balanced_enc(
        "BEGIN { n = split(\"aa bb cc\", a); delete a[2]; for (i = 1; i <= n; i++) c[a[i]]++; print c[\"aa\"], c[\"\"], c[\"cc\"], length(c), (\"2\" in a) }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ch1 == 0u8 && oh1 == "1 1 1 3 1\n" && eh1.is_none());
    let (ch2, oh2, eh2) = vt_run_balanced_enc(
        "BEGIN { n = split(\"aa bb cc\", a); split(\"1 2 3\", c); delete a[2]; for (i = 1; i <= n; i++) c[i] += length(a[i]); print c[1], c[2], c[3] }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ch2 == 0u8 && oh2 == "3 2 5\n" && eh2.is_none());
}

#[test]
fn vm_counted_for_max_field_index_boundary() {
    let mut commas = vec![b','; MAX_FIELD];
    commas.push(b'\n');
    let cv = &commas[..];
    let at_lim = &cv[1..cv.len()];
    let (c_ok, o_ok, e_ok) = vt_run_balanced_enc(
        "BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ } END { print NF, c[\"\"], i }",
        at_lim,
        SINGLE,
        false,
        false,
    );
    assert!(c_ok == 0u8 && o_ok == "1048576 1048576 1048577\n" && e_ok.is_none());

    let (c_hi, _, e_hi) = vt_run_balanced_enc(
        "BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[$i]++ }",
        cv,
        SINGLE,
        false,
        false,
    );
    let hi_ok = match e_hi {
        Some(m) => m.contains("out of range field"),
        None => false,
    };
    assert!(c_hi == 2u8 && hi_ok);

    let (c_lo, _, e_lo) = vt_run_balanced_enc(
        "BEGIN { FS = \",\" } { for (i = 1; i <= NF; i++) c[tolower($i)]++ }",
        cv,
        SINGLE,
        false,
        false,
    );
    let lo_ok = match e_lo {
        Some(m) => m.contains("out of range field"),
        None => false,
    };
    assert!(c_lo == 2u8 && lo_ok);
}

#[test]
fn vm_concattake_rhs_lhs_alias_self_concat_tolower_dyn_and_split_fill_reuse() {
    // Live alias on LHS, live alias on RHS (bit 2u8), self-concat x = x x, and dyn + $0.
    let (c1, o1, e1) = vt_run_balanced_enc(
        "{ x = \"A\" $1; y = x; x = x \"B\"; r = \"C\" $2; z = x r; w = tolower($1); u = z w; print x, y, r, z, w, u }",
        "p q\n",
        SINGLE,
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "ApB Ap Cq ApBCq p ApBCqp\n" && e1.is_none());

    let (c2, o2, e2) = vt_run_balanced_enc(
        "{ x = \"k\" $1; y = x; x = x x; s = \"z\" $2; s = s s; print x, y, s }",
        "1 2\n",
        SINGLE,
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "k1k1 k1 z2z2\n" && e2.is_none());

    // tolower(x) in-place on unique dyn vs aliased dyn, and x = tolower(x) y.
    let (c3, o3, e3) = vt_run_balanced_enc(
        "{ x = \"AB\" $1; y = \"cd\" $2; x = tolower(x) y; a = \"XY\" $1; keep = a; a = tolower(a) \"!\"; print x, a, keep }",
        "Z W\n",
        SINGLE,
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "abzcdW xyz! XYZ\n" && e3.is_none());

    let (c4, o4, e4) = vt_run_balanced_enc(
        "{ p = tolower($1) \":\" toupper($2) \":\" substr($3, 1, 4); q = p; p = p \"|\" $0; print q, p }",
        "Ab cd efghij\n",
        SINGLE,
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "ab:CD:efgh ab:CD:efgh|Ab cd efghij\n" && e4.is_none());

    // vm_split_fill_same_count: grow, shrink (stale tail keys gone from `in` and `for-in`), empty, self-split.
    let (cs, os, es) = vt_run_balanced_enc(
        "BEGIN { n1 = split(\"a,b\", a, \",\"); n2 = split(\"10,20,30,40,50\", a, \",\"); keep = a[4]; n3 = split(\"p,q\", a, \",\"); cnt = 0; sum = 0; for (k in a) { cnt++; sum += k }; print n1, n2, n3, keep, length(a), cnt, sum, (\"3\" in a), (\"4\" in a), (\"5\" in a) }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(cs == 0u8 && os == "2 5 2 40 2 2 3 0 0 0\n" && es.is_none());

    let (ce, oe, ee) = vt_run_balanced_enc(
        "BEGIN { split(\"a,b,c\", a, \",\"); n0 = split(\"\", a, \",\"); l0 = length(a); h1 = (\"1\" in a); cnt = 0; for (k in a) cnt++; nr = split(\"x,y,z\", a, \",\"); print n0, l0, h1, cnt, nr, length(a), a[1], a[3] }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ce == 0u8 && oe == "0 0 0 0 3 3 x z\n" && ee.is_none());

    let (ca, oa, ea) = vt_run_balanced_enc(
        "BEGIN { split(\"m:n,o,p\", a, \",\"); n1 = split(a[1], a, \":\"); h3 = (\"3\" in a); c1 = 0; for (k in a) c1++; split(\"1:2:3:4,b\", a, \",\"); n2 = split(a[1], a, \":\"); print n1, h3, c1, a[1], a[2], a[4], (\"3\" in a), n2, length(a) }",
        "",
        SINGLE,
        false,
        false,
    );
    assert!(ca == 0u8 && oa == "2 0 2 1 2 4 1 4 4\n" && ea.is_none());
}

#[test]
fn vm_chunk_streaming_counted_for_field_sum_only_field_fusion_printf_canonical_fix_and_prefixset() {
    // Chunk gsub single-byte (same/diff/no-match), ByteSet single-range & multi, sub per-line & trailing partial.
    let (c1, o1, e1) = vt_run_balanced_enc(
        "{gsub(/,/, \";\"); print}",
        "a,b,c\nxyz\np,q",
        SINGLE,
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "a;b;c\nxyz\np;q\n" && e1.is_none());
    let (c2, o2, e2) =
        vt_run_balanced_enc("{gsub(/,/, \",\"); print}", "a,b\nc", SINGLE, false, false);
    assert!(c2 == 0u8 && o2 == "a,b\nc\n" && e2.is_none());
    let (c3, o3, e3) = vt_run_balanced_enc(
        "{gsub(/[0-9]+/, \"#\"); print}",
        "x12y345\nno\n9",
        SINGLE,
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "x#y#\nno\n#\n" && e3.is_none());
    let (c4, o4, e4) = vt_run_balanced_enc(
        "{gsub(/[aeiou]+/, \"*\"); print}",
        "queue\nbcd\na",
        SINGLE,
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "q*\nbcd\n*\n" && e4.is_none());
    let (c5, o5, e5) = vt_run_balanced_enc(
        "{sub(/aa/, \"XYZ\"); print}",
        "aaaa\nno\naa",
        SINGLE,
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "XYZaa\nno\nXYZ\n" && e5.is_none());
    // Chunk print/case/sum_len/inc/inc_nonempty (including fractional init fallback, RS=":", RS="\n\n", FS=",").
    let (c6, o6, e6) =
        vt_run_balanced_enc("{print tolower($0)}", "AbC\n123\nXy", SINGLE, false, false);
    assert!(c6 == 0u8 && o6 == "abc\n123\nxy\n" && e6.is_none());
    let (c7, o7, e7) = vt_run_balanced_enc(
        "BEGIN {s=1.5} {s += length($0)} END {print s, NR}",
        "ab\ncde\nf",
        SINGLE,
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "7.5 3\n" && e7.is_none());
    let (c8, o8, e8) = vt_run_balanced_enc(
        "BEGIN {RS=\":\"} {c++} END {print c, NR}",
        "a:b::c:",
        SINGLE,
        false,
        false,
    );
    assert!(c8 == 0u8 && o8 == "4 4\n" && e8.is_none());
    let (c9, o9, e9) = vt_run_balanced_enc(
        "BEGIN {RS=\"\\n\\n\"} {c++} END {print c, NR}",
        "a\n\nb\n\n\n\nc",
        SINGLE,
        false,
        false,
    );
    assert!(c9 == 0u8 && o9 == "4 4\n" && e9.is_none());
    let (c10, o10, e10) = vt_run_balanced_enc(
        "NF > 0 {c++} END {print c, NR}",
        "\n   \t \na\n\nb c\n",
        SINGLE,
        false,
        false,
    );
    assert!(c10 == 0u8 && o10 == "2 5\n" && e10.is_none());
    let (c11, o11, e11) = vt_run_balanced_enc(
        "BEGIN {FS=\",\"} NF > 0 {c++} END {print c}",
        "\n \na,b\n",
        SINGLE,
        false,
        false,
    );
    assert!(c11 == 0u8 && o11 == "2\n" && e11.is_none());
    // Counted-for `s += $$i` (empty/negative/text/modified), only_k cmp/len/arr_add, NF SIMD count.
    let (c12, o12, e12) = vt_run_balanced_enc(
        "{for (i=1; i<=NF; i++) s += $i} END {print s}",
        "1 2.5 -0.5 abc\n\n10\n",
        SINGLE,
        false,
        false,
    );
    assert!(c12 == 0u8 && o12 == "13\n" && e12.is_none());
    let (c13, o13, e13) = vt_run_balanced_enc(
        "{s += NF; print NR, NF} END {print s}",
        "\na b c\n  x  \n",
        SINGLE,
        false,
        false,
    );
    assert!(c13 == 0u8 && o13 == "1 0\n2 3\n3 1\n4\n" && e13.is_none());
    let (c14, o14, e14) = vt_run_balanced_enc(
        "BEGIN {OFS=\",\"; ORS=\"\\r\\n\"} {print $1, $2}",
        "a b\nc\n",
        SINGLE,
        false,
        false,
    );
    assert!(c14 == 0u8 && o14 == "a,b\r\nc,\r\n" && e14.is_none());
    // printf 2-%s (including missing/modified) & canonical fixed-point (including non-canonical/neg/00.50).
    let (c15, o15, e15) = vt_run_balanced_enc(
        "{printf \"%s\\t%s\\n\", $1, $3}",
        "a b c\nx\n",
        SINGLE,
        false,
        false,
    );
    assert!(c15 == 0u8 && o15 == "a\tc\nx\t\n" && e15.is_none());
    let (c16, o16, e16) = vt_run_balanced_enc(
        "{printf \"%8.2f|\", $1}",
        "12.34\n0.00\n00.50\n-1.25\n1.239\n",
        SINGLE,
        false,
        false,
    );
    assert!(c16 == 0u8 && o16 == "   12.34|    0.00|    0.50|   -1.25|    1.24|" && e16.is_none());
    // PrefixSet `^ab[0-9]` & ensure_rec0 reuse across borrowed records.
    let (c17, o17, e17) = vt_run_balanced_enc(
        "/^ab[0-9]/ {print}",
        "ab0x\nab9\nabx\nxab0\nab\n",
        SINGLE,
        false,
        false,
    );
    assert!(c17 == 0u8 && o17 == "ab0x\nab9\n" && e17.is_none());
    let (c18, o18, e18) = vt_run_balanced_enc(
        "{$2 = $2 + 10; print}",
        "a 1 b\nc 2 d\ne 3 f\n",
        SINGLE,
        false,
        false,
    );
    assert!(c18 == 0u8 && o18 == "a 11 b\nc 12 d\ne 13 f\n" && e18.is_none());
    let (c19, o19, e19) = vt_run_balanced_enc(
        "NF > 0 {c++} END {print \"[\" c \"]\"}",
        "\n  \t\n\n",
        SINGLE,
        false,
        false,
    );
    assert!(c19 == 0u8 && o19 == "[]\n" && e19.is_none());
    // Single-field numeric cmp, field length, ConstF+ArrAdd, fused substr/toupper, 64B+ SIMD & 32-hit prefilter transition.
    let (c20, o20, e20) = vt_run_balanced_enc(
        "$2 > 5 {c++} END {print c}",
        "a 3\nb 6\nc 10\nd 5\n",
        SINGLE,
        false,
        false,
    );
    assert!(c20 == 0u8 && o20 == "2\n" && e20.is_none());
    let (c21a, o21a, e21a) = vt_run_balanced_enc(
        "{s += length($2)} END {print s}",
        "x ab\ny cde\nx f\n",
        SINGLE,
        false,
        false,
    );
    assert!(c21a == 0u8 && o21a == "6\n" && e21a.is_none());
    let (c21b, o21b, e21b) = vt_run_balanced_enc(
        "{a[$1] += 2} END {print a[\"x\"], a[\"y\"]}",
        "x ab\ny cde\nx f\n",
        SINGLE,
        false,
        false,
    );
    assert!(c21b == 0u8 && o21b == "4 2\n" && e21b.is_none());
    let (c22, o22, e22) = vt_run_balanced_enc(
        "{print substr($1, 2, 3)}",
        "abcdef\nxy\n",
        SINGLE,
        false,
        false,
    );
    assert!(c22 == 0u8 && o22 == "bcd\ny\n" && e22.is_none());
    let (c23, o23, e23) =
        vt_run_balanced_enc("{print toupper($2)}", "1 ab\n2 Cd\n", SINGLE, false, false);
    assert!(c23 == 0u8 && o23 == "AB\nCD\n" && e23.is_none());
    let mut wide = Vec::<u8>::with_capacity(200);
    wide.push_str("                                                                        ");
    wide.push_str(
        "\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA,BBBB\n",
    );
    let (c24, o24, e24) =
        vt_run_balanced_enc("{gsub(/,/, \";\"); print}", &wide[..], SINGLE, false, false);
    assert!(c24 == 0u8 && o24.len() == wide.len() && o24.find(';') == Some(145) && e24.is_none());
    let (c25, o25, e25) = vt_run_balanced_enc(
        "NF > 0 {c++} END {print c}",
        &wide[..],
        SINGLE,
        false,
        false,
    );
    assert!(c25 == 0u8 && o25 == "1\n" && e25.is_none());
    let mut many = Vec::<u8>::with_capacity(256);
    for _ in 0..40 {
        many.push_str("ab1\n")
    }
    let (c26, o26, e26) =
        vt_run_balanced_enc("/ab/ {c++} END {print c}", &many[..], SINGLE, false, false);
    assert!(c26 == 0u8 && o26 == "40\n" && e26.is_none());
    // find_bytes_from_pair equal-offset (m=2,3) and overlapping 5..16-byte needles on <256 and >=256 haystacks.
    let mut h32 = Vec::<u8>::with_capacity(32);
    for _ in 0..32 {
        h32.push(b'a')
    }
    let _h32s = &h32[..];
    assert!(find_bytes_from_pair(&h32, 0, "aa", 0, 0, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h32, 0, "ab", 0, 0, b'a', b'a').is_none());
    assert!(find_bytes_from_pair(&h32, 0, "aaa", 0, 0, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h32, 0, "aab", 0, 0, b'a', b'a').is_none());
    assert!(find_bytes_from_pair(&h32, 0, "aaaaa", 0, 1, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h32, 0, "aaaab", 0, 1, b'a', b'a').is_none());
    assert!(find_bytes_from_pair(&h32, 0, "aaaaaaaaa", 0, 1, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h32, 0, "aaaaaaaab", 0, 1, b'a', b'a').is_none());
    let mut h260 = Vec::<u8>::with_capacity(272);
    for _ in 0..260 {
        h260.push(b'a')
    }
    h260.push_str("bcdefghijk");
    let _h260s = &h260[..];
    assert!(find_bytes_from_pair(&h260, 0, "aa", 0, 0, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h260, 0, "ab", 0, 0, b'a', b'a') == Some(259));
    assert!(find_bytes_from_pair(&h260, 0, "aaa", 0, 0, b'a', b'a') == Some(0));
    assert!(find_bytes_from_pair(&h260, 0, "abcde", 0, 4, b'a', b'e') == Some(259));
    assert!(find_bytes_from_pair(&h260, 0, "abcdefghijk", 0, 10, b'a', b'k') == Some(259));
    assert!(find_bytes_from_pair(&h260, 0, "abcdefghijz", 0, 1, b'a', b'b').is_none());
}

#[test]
fn vm_chunk_gsub_bounds_scratch_allocation_and_caps_expanding_chunks_to_max_str_bytes() {
    // Chunk size cap enforces (MAX_STR_BYTES / rlen) * m using compiled literal length.
    vt_check_chunk_cap("Z", 4_096, 1u8, 262_144);
    vt_check_chunk_cap("\\.", 4_096, 1u8, 262_144);
    vt_check_chunk_cap("ZZ", 4_096, 1u8, 524_288);
    vt_check_chunk_cap("ZZZZ", 4_096, 1u8, 1_048_576);
    vt_check_chunk_cap("ZZZZZ", 4_096, 1u8, 1_048_576);
    vt_check_chunk_cap("ZZZZ", 4, 1u8, 1_048_576);
    vt_check_chunk_cap("ZZZZ", 2, 1u8, 1_048_576);
    vt_check_chunk_cap("[0-9]+", 16, 3u8, 131_072);

    // 1. Sparse 64 KiB expanding literal (m=1, rlen=4096) enters chunk mode and stays bounded.
    let p_z = vt_gsub_prog("Z", 4_096, b'X');
    let p_z_s = &p_z[..];
    let mut in1 = Vec::<u8>::new();
    in1.resize(65_536, b'a');
    {
        let sm = &mut in1[0..65_536];
        sm[0] = b'h';
        sm[1] = b'\n';
        sm[102] = b'Z';
        sm[65_535] = b'\n';
    }
    let (c1, o1, cap1, e1) = vt_run_mem_chunk(p_z_s, &in1[..]);
    assert!(c1 == 0u8 && e1.is_none() && cap1.out <= 65_536 + 262_144);
    let o1_s = &o1[..];
    assert!(o1_s.len() == 69_631);
    assert!(eq(&o1_s[0..2], "h\n"));
    assert!(vt_all_eq(&o1_s[2..102], b'a'));
    assert!(vt_all_eq(&o1_s[102..4_198], b'X'));
    assert!(vt_all_eq(&o1_s[4_198..69_630], b'a'));
    assert!(o1_s[69_630] == b'\n');

    // 2. Sparse 1 MiB expanding literal (m=4, rlen=4096, max_c=1 MiB) streams in chunk mode.
    let p_z4 = vt_gsub_prog("ZZZZ", 4_096, b'X');
    let mut in2 = Vec::<u8>::new();
    in2.resize(1_048_578, b'a');
    {
        let sm = &mut in2[0..1_048_578];
        sm[0] = b'h';
        sm[1] = b'\n';
        sm[102] = b'Z';
        sm[103] = b'Z';
        sm[104] = b'Z';
        sm[105] = b'Z';
        sm[1_048_577] = b'\n';
    }
    let (c2, o2, cap2, e2) = vt_run_mem_chunk(&p_z4[..], &in2[..]);
    assert!(c2 == 0u8 && e2.is_none() && cap2.out <= 1_048_576 + 262_144);
    let o2_s = &o2[..];
    assert!(o2_s.len() == 1_052_670);
    assert!(eq(&o2_s[0..2], "h\n"));
    assert!(vt_all_eq(&o2_s[2..102], b'a'));
    assert!(vt_all_eq(&o2_s[102..4_198], b'X'));
    assert!(vt_all_eq(&o2_s[4_198..1_052_669], b'a'));
    assert!(o2_s[1_052_669] == b'\n');

    // 3. Buffered span exceeding max_c (300,000 > 262,144) falls through to per-record path cleanly.
    let mut in3 = Vec::<u8>::new();
    in3.resize(300_002, b'a');
    {
        let sm = &mut in3[0..300_002];
        sm[0] = b'h';
        sm[1] = b'\n';
        sm[12] = b'Z';
        sm[150_001] = b'\n';
        sm[150_012] = b'Z';
        sm[300_001] = b'\n';
    }
    let (c3, o3, cap3, e3) = vt_run_mem_chunk(p_z_s, &in3[..]);
    assert!(c3 == 0u8 && e3.is_none() && cap3.scratch <= 150_000 + 262_144);
    let o3_s = &o3[..];
    assert!(o3_s.len() == 308_192);
    assert!(eq(&o3_s[0..2], "h\n"));
    assert!(vt_all_eq(&o3_s[2..12], b'a'));
    assert!(vt_all_eq(&o3_s[12..4_108], b'X'));
    assert!(vt_all_eq(&o3_s[4_108..154_096], b'a'));
    assert!(o3_s[154_096] == b'\n');
    assert!(vt_all_eq(&o3_s[154_097..154_107], b'a'));
    assert!(vt_all_eq(&o3_s[154_107..158_203], b'X'));
    assert!(vt_all_eq(&o3_s[158_203..308_191], b'a'));
    assert!(o3_s[308_191] == b'\n');

    // 4. ByteSet chunk mode (cm_mode=3, 128 KiB, rlen=16) streams sparse matches with bounded cap.
    let p_bs = vt_gsub_prog("[0-9]+", 16, b'X');
    let mut in4 = Vec::<u8>::new();
    in4.resize(131_072, b'b');
    {
        let sm = &mut in4[0..131_072];
        sm[0] = b'h';
        sm[1] = b'\n';
        sm[102] = b'1';
        sm[103] = b'2';
        sm[104] = b'3';
        sm[131_070] = b'9';
        sm[131_071] = b'\n';
    }
    let (c4, o4, cap4, e4) = vt_run_mem_chunk(&p_bs[..], &in4[..]);
    assert!(c4 == 0u8 && e4.is_none() && cap4.out <= 131_072 + 262_144);
    let o4_s = &o4[..];
    assert!(o4_s.len() == 131_100);
    assert!(eq(&o4_s[0..2], "h\n"));
    assert!(vt_all_eq(&o4_s[2..102], b'b'));
    assert!(vt_all_eq(&o4_s[102..118], b'X'));
    assert!(vt_all_eq(&o4_s[118..131_083], b'b'));
    assert!(vt_all_eq(&o4_s[131_083..131_099], b'X'));
    assert!(o4_s[131_099] == b'\n');
}

#[test]
fn field_stream_and_prefilter_count_fast_paths_edge_cases() {
    // 1. Exact sum, empty file, missing trailing newline, negatives, floats, prefix, >2^53, -0.0, OFMT.
    assert!(vt_mem_str("{ s += $6 } END { print s }", "") == "\n");
    assert!(vt_mem_str("{ s += $6 } END { print (s == \"\") }", "") == "1\n");
    assert!(vt_mem_str("{ s += $2 } END { print s }", "a 10\nb 20\nc 30") == "60\n");
    assert!(
        vt_mem_str(
            "{ s += $1 } END { print s }",
            "12abc\n-5\n2.5\n0500\n\nxyz\n"
        ) == "509.5\n"
    );
    assert!(vt_mem_str("{ s += $1 } END { printf \"%.2f\\n\", s }", "1.25\n2.5\n") == "3.75\n");
    assert!(
        vt_mem_str(
            "BEGIN { OFMT = \"%.1f\" } { s += $1 } END { print s }",
            "1.25\n2.25\n"
        ) == "3.5\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { s = -0.0 } { s += $1 } END { print s + 0 }",
            "-0\n0\n"
        ) == "0\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { s = -0.0 } { s += $1 } END { print sprintf(\"%.1f\", s) }",
            "-0\n-0\n-0\n"
        ) == "-0.0\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { s = -0.0 } { s += $1 } END { print sprintf(\"%.1f\", s) }",
            "-0\n0\n0\n"
        ) == "0.0\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { s = 9007199254740990 } { s += $1 } END { printf \"%.0f\\n\", s }",
            "1\n1\n1\n1\n10\n"
        ) == "9007199254741002\n"
    );
    assert!(vt_mem_str("{ s += $1 } END { print s }", "  \t 7 \t\n\t8\n") == "15\n");

    // 2. Line lengths crossing 16/32/63/64/65/128 bytes.
    let lens = [0, 1, 15, 16, 17, 31, 32, 33, 42, 63, 64, 65, 128];
    let mut lines_b = Vec::<u8>::new();
    for l in lens {
        if l >= 3 {
            for _ in 0..(l - 2) {
                lines_b.push(b'a')
            }
            lines_b.push_str(" 3")
        } else if l == 1 {
            lines_b.push(b'x');
        }
        lines_b.push(b'\n');
    }
    let lines_s = lossy(&lines_b[..]);
    assert!(vt_mem_str("{ s += $2 } END { print s, NR }", &lines_s) == "33 13\n");

    // 3. Comparisons: strnum vs string, leading zeros, missing field, all 6 relops, zero hits.
    let cmp_in = "0500\n500\n0000000000000000500\nabc\n\n-5\n500.0\n0\n";
    assert!(vt_mem_str("$1 == 500 { c++ } END { print c }", cmp_in) == "4\n");
    assert!(vt_mem_str("$1 != 500 { c++ } END { print c }", cmp_in) == "4\n");
    assert!(vt_mem_str("$1 < 500 { c++ } END { print c }", cmp_in) == "3\n");
    assert!(vt_mem_str("$1 <= 500 { c++ } END { print c }", cmp_in) == "7\n");
    assert!(vt_mem_str("$1 > 500 { c++ } END { print c }", cmp_in) == "1\n");
    assert!(vt_mem_str("$1 >= 500 { c++ } END { print c }", cmp_in) == "5\n");
    assert!(
        vt_mem_str(
            "BEGIN { c = 9007199254740992 } $1 == 1 { c++ } END { printf \"%.0f\\n\", c }",
            "1\n1\n"
        ) == "9007199254740992\n"
    );
    assert!(vt_mem_str("$1 == 0 { c++ } END { print c }", cmp_in) == "2\n");
    assert!(vt_mem_str("$1 == 99999 { c++ } END { print (c == \"\") }", cmp_in) == "1\n");
    assert!(vt_mem_str("$5 == 0 { c++ } END { print c }", "a b\nc d\n") == "2\n");
    assert!(vt_mem_str("$5 == 1 { c++ } END { print (c == \"\") }", "a b\nc d\n") == "1\n");
    assert!(vt_mem_str("$5 > -1 { c++ } END { print c }", "a b\nc d\n") == "2\n");

    // 4. Print 2/3, filter+print, OFS/ORS, out-of-order, dup, >32B field, $0, missing fields.
    assert!(vt_mem_str("{ print $2, $3 }", "a b c\nd e\nf\n\n") == "b c\ne \n \n \n");
    assert!(vt_mem_str("{ print $3, $1 }", "a b c\n") == "c a\n");
    assert!(vt_mem_str("{ print $2, $2 }", "a b c\n") == "b b\n");
    assert!(vt_mem_str("BEGIN { OFS = \"\\t\" } { print $2, $3 }", "a b c\n") == "b\tc\n");
    assert!(
        vt_mem_str(
            "BEGIN { OFS = \"\\t\" } { print $2, $3 }",
            "a b c\nd e f\ng h\n"
        ) == "b\tc\ne\tf\nh\t\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { OFS = \", \"; ORS = \";\" } { print $1, $2 }",
            "a b\nc d\n"
        ) == "a, b;c, d;"
    );
    assert!(
        vt_mem_str(
            "$2 > 10 { print $1, $3, $2 }",
            "x 5 y\np 20 q\nr 10 s\nt 15\n"
        ) == "p q 20\nt  15\n"
    );
    let long35 = "abcdefghijklmnopqrstuvwxyz012345678";
    let lp = format!("{long35} {long35} {long35}\n");
    let exp2 = format!("{long35} {long35}\n");
    let exp3 = format!("{long35} {long35} {long35}\n");
    assert!(vt_mem_str("{ print $1, $2 }", &lp) == exp2);
    assert!(vt_mem_str("{ print $1, $2, $3 }", &lp) == exp3);
    let (lp3, exp2_3, exp3_3) = (lp.repeat(3), exp2.repeat(3), exp3.repeat(3));
    assert!(vt_mem_str("{ print $1, $2 }", &lp3) == exp2_3);
    assert!(vt_mem_str("{ print $1, $2, $3 }", &lp3) == exp3_3);
    assert!(vt_mem_str("{ print $0, $1 }", "hi there\n") == "hi there hi\n");

    // 5. Group-by add field & const, split_keys transition, tombstones, >256 keys, missing key/val.
    assert!(
        vt_mem_str(
            "{ a[$1] += $2 } END { print length(a), a[\"x\"], a[\"y\"], a[\"\"] }",
            "x 10\ny 2.5\nx -3\n\nz\n",
        ) == "4 7 2.5 0\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { a[\"1\"] = 0; a[\"w\"] = 9; delete a[\"w\"] } { a[$1] += $2 } END { print length(a), a[\"1\"], a[\"2\"] }",
            "1 4\n2 5\n1 6\n",
        ) == "2 10 5\n"
    );
    let mut hi_b = Vec::<u8>::new();
    for i in 0..300 {
        let ks = format!("k{i}");
        hi_b.push_str(&ks);
        hi_b.push_str(" 2\n");
        hi_b.push_str(&ks);
        hi_b.push_str(" 3\n");
    }
    let hi_s = lossy(&hi_b[..]);
    assert!(
        vt_mem_str(
            "{ a[$1] += $2 } END { print length(a), a[\"k0\"], a[\"k299\"] }",
            &hi_s
        ) == "300 5 5\n"
    );
    assert!(vt_mem_str("{ c[$1]++ } END { print length(c), c[\"k10\"] }", &hi_s) == "300 2\n");
    assert!(
        vt_mem_str(
            "BEGIN { a[\"x\"] = \"10\"; a[\"y\"] = \"2.5\" } { a[$1] += $2 } END { print length(a), a[\"x\"], a[\"y\"] }",
            "x 1\nx 4\ny 1.5\ny 2\n",
        ) == "2 15 6\n"
    );
    let mut col_b = Vec::<u8>::new();
    for _ in 0..3 {
        for i in 0..100 {
            let ks = format!("k{i}");
            col_b.push_str(&ks);
            col_b.push_str(" 2\n");
        }
    }
    let col_s = lossy(&col_b[..]);
    assert!(
        vt_mem_str(
            "{ a[$1] += $2 } END { print length(a), a[\"k0\"], a[\"k63\"], a[\"k64\"], a[\"k99\"] }",
            &col_s
        ) == "100 6 6 6 6\n"
    );
    assert!(
        vt_mem_str(
            "{ c[$1]++ } END { print length(c), c[\"k0\"], c[\"k64\"], c[\"k99\"] }",
            &col_s
        ) == "100 3 3 3\n"
    );

    // 6. Prefilter-count fast path (/lit/ { c++ }): duplicate hits on same line, EOF w/o NL, NR/NF.
    assert!(
        vt_mem_str(
            "/orders/ { c++ } END { print c }",
            "orders orders\nno\norders"
        ) == "2\n"
    );
    assert!(vt_mem_str("/orders/ { c++ } END { print (c == \"\"), NR }", "a\nb\nc") == "1 3\n");
    assert!(
        vt_mem_str(
            "/orders/ { c++ } END { print c, NR, NF }",
            "x orders y\na b\n"
        ) == "1 2 2\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { c = -2 } /orders/ { c++ } END { print c, NR }",
            "orders\nno\norders\norders\n"
        ) == "1 4\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { c = 0.5 } /orders/ { c++ } END { print c, NR }",
            "orders\nno\norders\n"
        ) == "2.5 3\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { c = 9007199254740991 } /orders/ { c++ } END { printf \"%.0f %d\\n\", c, NR }",
            "no\norders\nno\norders\n"
        ) == "9007199254740992 4\n"
    );

    // 7. Non-default FS/RS, END reading NF/$0, sub/exit/getline disabling fast path.
    assert!(
        vt_mem_str(
            "BEGIN { FS = \",\" } { s += $2 } END { print s }",
            "a,10\nb,20\n"
        ) == "30\n"
    );
    assert!(
        vt_mem_str(
            "BEGIN { RS = \"\" } { s += $3 } END { print s, NR }",
            "1 2\n3\n\n4 5\n6\n"
        ) == "9 2\n"
    );
    assert!(
        vt_mem_str("{ s += $1 } END { print s, NF, $0 }", "10 20\n30 40 50\n") == "40 3 30 40 50\n"
    );
    assert!(vt_mem_str("{ sub(/1/, \"9\", $1); s += $1 } END { print s }", "1\n2\n") == "11\n");
    assert!(
        vt_mem_str(
            "{ s += $1; if (NR == 2) exit } END { print s }",
            "10\n20\n30\n"
        ) == "30\n"
    );
    assert!(vt_mem_str("{ getline x; s += $1 } END { print s }", "1\n2\n3\n4\n") == "4\n");

    // 8. Multiple files + -F, + NR/FNR via MemFs and exec_raw_args.
    {
        let fs = MemFs::new();
        fs.write("/f1.txt", "a 10\nb 20\n");
        fs.write("/f2.txt", "c 30\nd 40\ne 50\n");
        let rc1 = fs.exec(&[
            vt_bytes("{ s += $2 } END { print s, NR, FNR }"),
            vt_bytes("/f1.txt"),
            vt_bytes("/f2.txt"),
        ]);
        assert!(rc1 == 0u8);
        let o1 = fs.stdout();
        assert!(lossy(&o1[..]) == "150 5 3\n");
    }
    {
        let fs = MemFs::new();
        fs.write("/c1.csv", "a,7\nb,8\n");
        let rc2 = fs.exec(&[
            vt_bytes("-F,"),
            vt_bytes("{ s += $2 } END { print s }"),
            vt_bytes("/c1.csv"),
        ]);
        assert!(rc2 == 0u8);
        let o2 = fs.stdout();
        assert!(lossy(&o2[..]) == "15\n");
    }
}

#[test]
fn vm_assigning_a_number_strnum_or_uninit_to_0_preserves_type_and_full_precision() {
    // 1. Numeric comparisons on $0 after numeric assignment (not lexicographic string order).
    let (c1, o1, _) = vt_run_balanced("{$0=$1*$2} $0>9{print}", "5 2\n", false, false);
    assert!(c1 == 0u8 && o1 == "10\n");
    let (c2, o2, _) = vt_run_balanced("{$0=$1*$2} $0<9{print}", "5 2\n", false, false);
    assert!(c2 == 0u8 && o2.is_empty());

    // 2. Numeric zero assigned to $0 is falsy, whereas explicit string "0" stays truthy.
    let (c3, o3, _) = vt_run_balanced(
        "{$0=$2+0; if ($0) print \"nonzero\"; else print \"zero\"}",
        "a 0\n",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "zero\n");
    let (c3s, o3s, _) = vt_run_balanced(
        "{$0=\"0\"; if ($0) print \"nonzero\"; else print \"zero\"}",
        "a 0\n",
        false,
        false,
    );
    assert!(c3s == 0u8 && o3s == "nonzero\n");

    // 3. Strnum and uninitialized assignments preserve provenance.
    let (c3n, o3n, _) = vt_run_balanced(
        "{$0=$2; if ($0) print \"nonzero\"; else print \"zero\"}",
        "a 0\n",
        false,
        false,
    );
    assert!(c3n == 0u8 && o3n == "zero\n");
    let (c3u, o3u, _) = vt_run_balanced(
        "{$0=u; print ($0==0), ($0==\"\"), ($0 ? 1 : 0)}",
        "5 2\n",
        false,
        false,
    );
    assert!(c3u == 0u8 && o3u == "1 1 0\n");
    let (c3e, o3e, _) = vt_run_balanced(
        "{$0=\"\"; print ($0==0), ($0==\"\")}",
        "5 2\n",
        false,
        false,
    );
    assert!(c3e == 0u8 && o3e == "0 1\n");

    // 4. Full f64 precision is preserved for $0 arithmetic and printf (not CONVFMT-rounded).
    let (c4, o4, _) = vt_run_balanced(
        "{$0=$1*$2; t+=$0} END{printf \"%.2f\\n\", t}",
        "1234567 1.5\n",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "1851850.50\n");
    let (c4p, o4p, _) = vt_run_balanced(
        "{$0=$1*$2; x=$0; printf \"%.2f %.2f %.2f\\n\", $0, x, $1}",
        "1234567 1.5\n",
        false,
        false,
    );
    assert!(c4p == 0u8 && o4p == "1851850.50 1851850.50 1851850.00\n");

    // 5. OFMT/CONVFMT formatting, %c, self-assignment, ++$0, and string/numeric comparisons.
    let (c5, o5, _) = vt_run_balanced(
        "{OFMT=\"%.2f\"; $0=$1*$2; print $0; print}",
        "1234567 1.5\n",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1851850.50\n1851850.50\n");
    let (c6, o6, _) = vt_run_balanced(
        "{$0=$1*$2; CONVFMT=\"%.1f\"; a[$0]=1; n=split($0, p, \".\"); print $0 \"\", length(), length($0), ($0==\"1851850.5\"), (\"1851850.5\" in a), index($0, \"0.5\"), n, p[1], p[2], ($0 ~ /0\\.5/), tolower($0), toupper($0)}",
        "1234567 1.5\n",
        false,
        false,
    );
    assert!(c6 == 0u8 && o6 == "1851850.5 9 9 1 1 7 2 1851850 5 1 1851850.5 1851850.5\n");
    let (c6s, o6s, _) = vt_run_balanced(
        "{$0=$1*$2; CONVFMT=\"%.1f\"; print sub(/0\\.5/, \"X\"), $0}",
        "1234567 1.5\n",
        false,
        false,
    );
    assert!(c6s == 0u8 && o6s == "1 185185X\n");
    let (c6c, o6c, _) = vt_run_balanced(
        "BEGIN{FS=\"3\"; CONVFMT=\"%.2f\"; $0=1/3; CONVFMT=\"%.8f\"; print NF}",
        "",
        false,
        false,
    );
    assert!(c6c == 0u8 && o6c == "3\n");
    let (c7, o7, _) = vt_run_balanced("{$0=65; printf \"[%c]\\n\", $0}", "x\n", false, false);
    assert!(c7 == 0u8 && o7 == "[A]\n");
    let (c8, o8, _) = vt_run_balanced(
        "{$0=9; ++$0; $0=$0; print ($0>9), ($0>\"9\"), ($0==\"10\"), ($0==$1)}",
        "x\n",
        false,
        false,
    );
    assert!(c8 == 0u8 && o8 == "1 0 1 1\n");

    // 6. Field rebuild, NF write, and matching sub clear numeric provenance; non-matching sub keeps it.
    let (c9, o9, _) = vt_run_balanced("{$0=$1*$2; $1=$1; print ($0>9)}", "5 2\n", false, false);
    assert!(c9 == 0u8 && o9 == "0\n");
    let (c10, o10, _) = vt_run_balanced("{$0=$1*$2; NF=NF; print ($0>9)}", "5 2\n", false, false);
    assert!(c10 == 0u8 && o10 == "0\n");
    let (c11, o11, _) = vt_run_balanced(
        "{$0=$1*$2; sub(/9/,\"X\"); a=($0>9); sub(/0/,\"0\"); b=($0>9); print a, b}",
        "5 2\n",
        false,
        false,
    );
    assert!(c11 == 0u8 && o11 == "1 0\n");
    let (c12, o12, _) = vt_run_balanced("{$0=10; getline; print ($0>9)}", "x\n2\n", false, false);
    assert!(c12 == 0u8 && o12 == "0\n");

    // 7. Reusing a global string slot (vm_stg_recspan_inplace) does not lose numeric type.
    let (c13, o13, _) = vt_run_balanced(
        "{x=\"abc\" \"def\"; $0=10; x=$0; print (x>9), (x==10)}",
        "5 2\n",
        false,
        false,
    );
    assert!(c13 == 0u8 && o13 == "1 1\n");
}

#[test]
fn vm_adjacent_prefix_increments_and_decrements_concatenate() {
    for (src, want) in [
        ("BEGIN { b = 1; c = 8; print ++b ++c, b, c }", "29 2 9\n"),
        ("BEGIN { b = 1; c = 8; print --b --c, b, c }", "07 0 7\n"),
        (
            "BEGIN { b = 1; c = 8; print ++b --c, b++ ++c, b, c }",
            "27 28 3 8\n",
        ),
        (
            "BEGIN { a[1] = 1; c = 8; print ++a[1] ++c, a[1], c }",
            "29 2 9\n",
        ),
        (
            "BEGIN { $0 = \"3 4 5\"; i = 1; print ++$1 ++i, $++i++, $0 }",
            "42 5 4 4 6\n",
        ),
        ("BEGIN { b = 2; print ++b^2, -++b --b }", "9 -43\n"),
    ] {
        let (c, o, e) = vt_run_balanced(src, "", true, false);
        assert!(c == 0 && o == want && e.is_none());
    }
}

#[test]
fn vm_nonexistent_field_comparisons_match_uninit_across_fast_and_slow_paths() {
    let pad64 = "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
    // Issue #2969: static-field fast path, numeric variable, dynamic index, NF, and string literals.
    for (src, inp, want) in [
        (
            "BEGIN { x = 0 } { print ($2 == 0), ($2 == x), ($(1+1) == 0), (NF > $1), ($2 == $1), ($2 == \"\"), ($2 == \"0\") }",
            "\n",
            "1 1 1 0 1 1 0\n",
        ),
        (
            "BEGIN { y = 0; k = 3 } { print ($3 == 0), ($(1+2) == 0), ($3 == y), ($k == 0), ($3 == 0.0), ($3 == -0.0), ($3 == 1-1) }",
            "a b\n",
            "1 1 1 1 1 1 1\n",
        ),
        // All 6 relational operators in both operand orders, matching a numeric variable.
        (
            "{ print ($2 == 0), ($2 != 0), ($2 < 0), ($2 <= 0), ($2 > 0), ($2 >= 0) }",
            "\n",
            "1 0 0 1 0 1\n",
        ),
        (
            "BEGIN { x = 0 } { print ($2 == x), ($2 != x), ($2 < x), ($2 <= x), ($2 > x), ($2 >= x) }",
            "\n",
            "1 0 0 1 0 1\n",
        ),
        (
            "{ print ($2 == 1), ($2 != 1), ($2 < 1), ($2 <= 1), ($2 > 1), ($2 >= 1) }",
            "\n",
            "0 1 1 1 0 0\n",
        ),
        (
            "{ print ($2 == -1), ($2 != -1), ($2 < -1), ($2 <= -1), ($2 > -1), ($2 >= -1) }",
            "\n",
            "0 1 0 0 1 1\n",
        ),
        (
            "{ print (0 == $2), (0 != $2), (0 < $2), (0 <= $2), (0 > $2), (0 >= $2), (-1 < $2), (1 > $2) }",
            "\n",
            "1 0 0 1 0 1 1 1\n",
        ),
        // Single-field `only_k` fast path on short, empty, and whitespace-only lines.
        (
            "{ print ($2 == 0) }",
            "a\n\n   \na 0\na x\n",
            "1\n1\n1\n1\n0\n",
        ),
        ("{ print ($2 > -1) }", "a\n\n   \na -2\n", "1\n1\n1\n0\n"),
        ("{ print ($2 < 0) }", "a\n\n   \na -1\n", "0\n0\n0\n1\n"),
        // `$0` is an existing empty record on a blank line and in BEGIN; past-NF fields are uninit.
        (
            "BEGIN { x = 0 } { print ($0 == 0), ($0 == x), ($0 == \"\"), ($0 == \"0\"), ($1 == 0), ($1 == x) }",
            "\n",
            "0 0 1 0 1 1\n",
        ),
        (
            "BEGIN { x = 0; print ($0 == 0), ($0 == \"\"), ($1 == 0), ($1 == x), ($2 == 0) }",
            "",
            "0 1 1 1 1\n",
        ),
        // Past-NF vs strnum field, and scalar copy of a nonexistent field.
        (
            "{ x = $2; print ($2 == $1), ($1 == $2), ($2 == 0), (x == 0), (x == \"\"), (x == \"0\") }",
            "0\n",
            "1 1 1 1 1 0\n",
        ),
        // Assigned empty string vs unset vs assigned uninit vs shrinking NF.
        (
            "BEGIN { x = 0 } { $2 = \"\"; print ($2 == 0), ($2 == x), ($2 == \"\"), ($2 == \"0\"), ($3 == 0), ($3 == x) }",
            "a b\n",
            "0 0 1 0 1 1\n",
        ),
        (
            "BEGIN { x = 0 } { $2 = u; print ($2 == 0), ($2 == x), ($2 == \"\"), ($2 == \"0\") }",
            "a b\n",
            "1 1 1 0\n",
        ),
        (
            "BEGIN { x = 0 } { NF = 1; print ($2 == 0), ($2 == x), ($2 == \"\"), ($3 == 0) }",
            "a 0 c\n",
            "1 1 1 1\n",
        ),
        // Same field before and after high-precision numeric assignment.
        (
            "BEGIN { z = 0; limit = 1000000 } { a = ($2 == 0); b = ($2 == z); $2 = 999999.70; print a, b, ($2 < 1000000), ($2 < limit) }",
            "a\n",
            "1 1 1 1\n",
        ),
        // Guarded constant array increment uses CmpFieldNum (not field-streamed: kind 4 requires !p.has_cmp).
        (
            "$3 > -1 { a[$1] += 1 } END { print a[\"p\"] + 0, a[\"q\"] + 0 }",
            "p\nq x -5\np x 0\n",
            "2 0\n",
        ),
        // Field-stream fast paths on missing fields: record 1 clears fs_dirty via vm_exec_rule,
        // record 2 is a short missing-$3 row with >= 64 bytes left (fs_scan_line fast = true),
        // and trailing missing-$3 rows cover fast = false (>= 64-byte line and < 64 bytes left).
        (
            "$3 == 0 { s += $1 } END { print s }",
            &format!("1 x 0\n2 x\n3 x 0\n4 x 1\n5 {pad64}\n8 x\n"),
            "19\n",
        ),
        (
            "$3 == 0 { c++ } END { print c }",
            &format!("w x 0\na b\nc d 1 {pad64}\ne f 0\ng h\n"),
            "4\n",
        ),
        (
            "$3 == 0 { print $1, $2 }",
            &format!("w x 0\na b\nc d 1 {pad64}\ne f 0\ng h\n"),
            "w x\na b\ne f\ng h\n",
        ),
        (
            "$3 == 0 { print $1, $2, $3 }",
            &format!("w x 0\na b\nc d 1 {pad64}\ne f 0\ng h\n"),
            "w x 0\na b \ne f 0\ng h \n",
        ),
        (
            "$3 > -1 { a[$1] += $2 } END { print a[\"p\"] + 0, a[\"q\"] + 0 }",
            &format!("p 1 0\np 7\nq 4 -5 {pad64}\np 2 0\np 5\n"),
            "15 0\n",
        ),
    ] {
        let (c, o, e) = vt_run_balanced(src, inp, false, false);
        assert!(c == 0);
        assert!(o == want);
        assert!(e.is_none());
    }

    // Real empty fields with explicit `-F` (single-byte and regex) stay plain `""` (not uninit),
    // including on the `only_k` fallback, while fields past NF compare as uninit.
    for (fs, src, inp, want) in [
        (
            ",",
            "BEGIN { x = 0 } { print ($2 == 0), ($2 == x), ($(1+1) == 0), ($2 == \"\"), ($4 == 0), ($4 == x) }",
            "a,,c\n",
            "0 0 0 1 1 1\n",
        ),
        (",", "{ print ($2 == 0) }", "a,,c\n", "0\n"),
        (",", "{ print ($1 == 0) }", ",b\n", "0\n"),
        (",", "{ print ($2 == 0) }", "a,\n", "0\n"),
        (",", "{ print ($4 == 0) }", "a,,c\n", "1\n"),
        (",", "{ print ($1 == 0) }", "\n", "1\n"),
        ("[:,]", "{ print ($2 == 0) }", "a:,c\n", "0\n"),
        ("[:,]", "{ print ($4 == 0) }", "a:,c\n", "1\n"),
    ] {
        let (c, o, e) = vt_cli(["-F", fs, src], inp);
        assert!(c == 0);
        assert!(o == want);
        assert!(e.is_empty());
    }
}

#[test]
fn constant_field_sub_gsub_and_modified_field_print_preserve_semantics_and_bound_buffers() {
    for (src, inp, want) in [
        (
            "BEGIN { FS = \",\"; OFS = \":\" } { n = gsub(/z/, \"Q\", $2); print n, $0, NF }",
            "a,b,c\n",
            "0:a,b,c:3\n",
        ),
        (
            "{ n = gsub(/9/, \"8\", $1); print n, ($1 == 42) }",
            "042\n",
            "0 1\n",
        ),
        (
            "{ n = gsub(/z/, \"Q\", $6); print n, NF, $0 }",
            "a b c\n",
            "0 3 a b c\n",
        ),
        (
            "{ n = sub(/foo/, \"qux\", $2); print n, $0 }",
            "a foo b\n",
            "1 a qux b\n",
        ),
        (
            "{ n = gsub(/foo/, \"qux\", $2); print n, $0 }",
            "x foo_foo_foo y\n",
            "3 x qux_qux_qux y\n",
        ),
        (
            "{ n = sub(/oooo/, \"o\", $2); print n, $2 }",
            "a zoooo b\n",
            "1 zo\n",
        ),
        (
            "{ n = gsub(/a/, \"bb\", $2); print n, $0 }",
            "x aaa y\n",
            "3 x bbbbbb y\n",
        ),
        (
            "{ n = gsub(/a/, \"\", $2); print n, \"[\" $2 \"]\", $0 }",
            "p qaqa r\n",
            "2 [qq] p qq r\n",
        ),
        (
            "{ n = gsub(/foo/, u, $2); print n, \"[\" $2 \"]\" }",
            "a foobar b\n",
            "1 [bar]\n",
        ),
        (
            "{ n = gsub(/foo/, \"[&]\", $2); print n, $2 }",
            "a foofoo b\n",
            "2 [foo][foo]\n",
        ),
        (
            "{ n = gsub(/foo/, \"\\\\&\", $2); print n, $2 }",
            "a foofoo b\n",
            "2 &&\n",
        ),
        (
            "{ r = \"q\" $1; n = gsub(/foo/, r, $2); print n, $2 }",
            "ux foo b\n",
            "1 qux\n",
        ),
        (
            "{ r = sprintf(\"%c%c\", 92, 92); n = gsub(/foo/, r, $2); print n, length($2) }",
            "a foo b\n",
            "1 2\n",
        ),
        (
            "{ n = gsub(/x/, \"\", $2); print n, \"[\" $2 \"]\", $0 }",
            "a x b\nm miss z\nq xx r\ne x f\n",
            "1 [] a  b\n0 [miss] m miss z\n2 [] q  r\n1 [] e  f\n",
        ),
        (
            "{ n = gsub(/x/, \"longer\", $2); print n, $2 }",
            "a x b\nc miss d\ne xx f\ng x h\n",
            "1 longer\n0 miss\n2 longerlonger\n1 longer\n",
        ),
        (
            "{ gsub(/a/, \"A\", $2); gsub(/A/, \"AA\", $2); print $2 }",
            "p aaa q\n",
            "AAAAAA\n",
        ),
        (
            "{ gsub(/a/, \"A\", $2); n = gsub(/A/, \"\", $2); print n, \"[\" $2 \"]\" }",
            "p aaa q\n",
            "3 []\n",
        ),
        (
            "{ $2 = $1 \"z\"; x = $2; gsub(/a/, \"A\", $2); print x, $2 }",
            "ma b\n",
            "maz mAz\n",
        ),
        (
            "{ n = gsub(/foo/, $2, $2); print n, $2 }",
            "a foo_1 b\n",
            "1 foo_1_1\n",
        ),
        (
            "{ $2 = \"foo_1\"; n = gsub(/foo/, $2, $2); print n, $2 }",
            "a b c\n",
            "1 foo_1_1\n",
        ),
        (
            "{ $2 = $1 \"_1\"; n = gsub(/foo/, $2, $2); print n, $2 }",
            "foo b c\n",
            "1 foo_1_1\n",
        ),
        (
            "BEGIN { CONVFMT = \"%.2f\" } { $2 = 1.5; gsub(/0/, \"9\", $2); print $2 }",
            "a b c\n",
            "1.59\n",
        ),
        (
            "{ $2 = $1; n = gsub(/0/, \"0\", $2); print n, ($2 == 42), $2; $2 = $1; m = gsub(/9/, \"8\", $2); print m, ($2 == 42), $2 }",
            "042 x\n",
            "1 0 042\n0 1 042\n",
        ),
        (
            "{ $2 = u; n = gsub(/^$/, \"X\", $2); print n, $2; $2 = u; m = gsub(/z/, \"X\", $2); print m, \"[\" $2 \"]\" }",
            "a b c\n",
            "1 X\n0 []\n",
        ),
        (
            "BEGIN { FS = \",\"; OFS = \"|\" } { n = gsub(/^$/, \"X\", $5); printf \"%d %d [%s]\\n\", n, NF, $0 }",
            "a,b\n",
            "1 5 [a|b|||X]\n",
        ),
        (
            "BEGIN { FS = \"[:,]\"; OFS = \"|\" } { n = gsub(/b/, \"B\", $2); printf \"%d %s [%s]\\n\", n, $4, $0 }",
            "a:b,c:d\n",
            "1 d [a|B|c|d]\n",
        ),
        (
            "{ print $2, gsub(/foo/, \"qux\", $2), $2 }",
            "a foo_1 b\n",
            "foo_1 1 qux_1\n",
        ),
        (
            "{ print $0, gsub(/foo/, \"qux\", $2), $0 }",
            "a foo_1 b\n",
            "a foo_1 b 1 a qux_1 b\n",
        ),
        (
            "{ print; gsub(/foo/, \"qux\", $2); print $2 }",
            "x foo y\np fooq r\n",
            "x foo y\nqux\np fooq r\nquxq\n",
        ),
        (
            "BEGIN { OFS = \":\" } { NF = 2; gsub(/foo/, \"qux\", $1); printf \"%d %s\\n\", NF, $0 }",
            "foo bar baz\n",
            "2 qux:bar\n",
        ),
        (
            "BEGIN { OFS = \":\" } { NF = \"02\"; before = NF; gsub(/foo/, \"qux\", $1); printf \"%s %s %s\\n\", before, NF, $0 }",
            "foo bar baz\n",
            "02 2 qux:bar\n",
        ),
        (
            "BEGIN { $0 = 123; n = gsub(/2/, \"9\", $1); print n, $1, $0 }",
            "",
            "1 193 193\n",
        ),
        ("{ $2 = \"abc\"; print $2 }", "x y z\n", "abc\n"),
        ("{ $2 = \"\"; print $2 }", "x y z\n", "\n"),
        (
            "BEGIN { OFMT = \"%.3f\" } { $2 = 1.5; print $2 }",
            "x y z\n",
            "1.500\n",
        ),
        (
            "BEGIN { ORS = \"!\\n\" } { $2 = \"abc\"; print $2 }",
            "x y z\n",
            "abc!\n",
        ),
        ("{ $2 = $1; print $2 }", "007 x\n", "007\n"),
    ] {
        let (c, o, e) = vt_run_balanced(src, inp, false, false);
        assert!(c == 0);
        assert!(o == want);
        assert!(e.is_none());
    }

    let s32 = "abcdefghijklmnopqrstuvwxyz012345";
    let s40 = "0123456789abcdefghijklmnopqrstuvwxyzABCD";
    assert!(s32.len() == 32);
    assert!(s40.len() == 40);
    let (c32, o32, e32) = vt_run_balanced(
        format!("{{ $2 = \"{s32}\"; print $2 }}"),
        "x y z\n",
        false,
        false,
    );
    assert!(c32 == 0);
    assert!(o32 == format!("{s32}\n"));
    assert!(e32.is_none());
    let (c40, o40, e40) = vt_run_balanced(
        format!("{{ $2 = \"{s40}\"; print $2 }}"),
        "x y z\n",
        false,
        false,
    );
    assert!(c40 == 0);
    assert!(o40 == format!("{s40}\n"));
    assert!(e40.is_none());

    let mut big = Vec::<u8>::new();
    big.resize(70_000, b'a');
    let mut inp_a = Vec::<u8>::new();
    for _ in 0..3 {
        inp_a.push_str("x ");
        inp_a.push_bytes(&big[..]);
        inp_a.push_str(" y\n");
    }
    let prog_a = vt_bytes("{ sub(/a/, \"b\", $2); print length($2) }");
    let (ca, oa, capsa, ea) = run_mem_pool_caps(&prog_a[..], &inp_a[..]);
    assert!(ca == 0);
    assert!(ea.is_none());
    assert!(capsa.scratch <= 65_536);
    assert!(oa == "70000\n70000\n70000\n");

    let mut inp_b = Vec::<u8>::new();
    inp_b.push_str("x ");
    inp_b.push_bytes(&big[..]);
    inp_b.push_str(" y\n");
    let prog_b = vt_bytes("{ sub(/a/, \"b\", $2); n = sub(/.+/, \"Z\", $2); print n, $2 }");
    let (cb, ob, capsb, eb) = run_mem_pool_caps(&prog_b[..], &inp_b[..]);
    assert!(cb == 0);
    assert!(eb.is_none());
    assert!(capsb.scratch <= 65_536);
    assert!(capsb.max_live <= 64);
    assert!(ob == "1 Z\n");

    let prog_c = vt_bytes("{ sub(/a/, \"b\", $2); sub(/.+/, \"\", $2); print \"[\" $2 \"]\" }");
    let (cc, oc, capsc, ec) = run_mem_pool_caps(&prog_c[..], &inp_b[..]);
    assert!(cc == 0);
    assert!(ec.is_none());
    assert!(capsc.scratch <= 65_536);
    assert!(capsc.max_live <= 64);
    assert!(oc == "[]\n");

    let shrink_sizes = [60_000, 65_536, 70_000];
    for sz in shrink_sizes {
        let mut sz_buf = Vec::<u8>::new();
        sz_buf.resize(sz, b'a');
        let mut inp_s1 = Vec::<u8>::new();
        for _ in 0..2 {
            inp_s1.push_str("x ");
            inp_s1.push_bytes(&sz_buf[..]);
            inp_s1.push_str(" y\n");
        }
        let prog_s1 = vt_bytes(
            "{ sub(/a/, \"b\", $2); sub(/.+/, \"Z\", $2); keep[NR] = $2 } END { print length(keep), keep[1], keep[2] }",
        );
        let (cs1, os1, caps1, es1) = run_mem_pool_caps(&prog_s1[..], &inp_s1[..]);
        assert!(cs1 == 0);
        assert!(es1.is_none());
        assert!(os1 == "2 Z Z\n");
        assert!(caps1.scratch <= 65_536);
        assert!(caps1.max_live <= 64);

        let mut krow = Vec::<u8>::new();
        krow.push_str("x k:");
        krow.resize(sz + 2, b'a');
        krow.push_str(" y\n");
        let mut inp_s2 = Vec::<u8>::new();
        for _ in 0..3 {
            inp_s2.push_bytes(&krow[..]);
        }
        let prog_s2 = vt_bytes(
            "{ t = $1 \"x\"; sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep), keep[1], keep[2], keep[3], t }",
        );
        let (cs2, os2, caps2, es2) = run_mem_pool_caps(&prog_s2[..], &inp_s2[..]);
        assert!(cs2 == 0);
        assert!(es2.is_none());
        assert!(os2 == "3 k k k xx\n");
        assert!(caps2.scratch <= 65_536);
        assert!(caps2.max_live <= 64);
    }

    let mut big_b = Vec::<u8>::new();
    big_b.resize(130_000, b'b');
    let mut inp_s3 = Vec::<u8>::new();
    for _ in 0..2 {
        inp_s3.push_str("x ");
        inp_s3.push_bytes(&big[..]);
        inp_s3.push_str(":");
        inp_s3.push_bytes(&big_b[..]);
        inp_s3.push_str(" y\n");
    }
    let prog_s3 = vt_bytes(
        "{ t = $1 \"x\"; sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep[1]), length(keep[2]), t }",
    );
    let (cs3, os3, caps3, es3) = run_mem_pool_caps(&prog_s3[..], &inp_s3[..]);
    assert!(cs3 == 0);
    assert!(es3.is_none());
    assert!(os3 == "70000 70000 xx\n");
    assert!(caps3.scratch <= 65_536);
    assert!(caps3.max_live < 150_000);

    let prog_s4 = vt_bytes(
        "{ sub(/a/, \"c\", $2); sub(/:.*/, \"\", $2); keep[NR] = $2 } END { print length(keep[1]), length(keep[2]) }",
    );
    let (cs4, os4, caps4, es4) = run_mem_pool_caps(&prog_s4[..], &inp_s3[..]);
    assert!(cs4 == 0);
    assert!(es4.is_none());
    assert!(os4 == "70000 70000\n");
    assert!(caps4.scratch <= 65_536);
    assert!(caps4.max_live < 150_000);
}
