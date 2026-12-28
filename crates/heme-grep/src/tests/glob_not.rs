//! `apps/bgrep/glob_not_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

#[test]
fn parse_argv_supports_g_gpat_glob_not_and_glob_not() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-G"), Str::lit("*.tmp"), Str::lit("-G*.log"), Str::lit("--glob-not"), Str::lit("target/**"), Str::lit("--glob-not=!keep.tmp"), Str::lit("needle"), Str::lit("dir")])?;
assert_eq!(o.globs.len() as u64, 4);
assert!(o.globs[0].pattern == "*.tmp" && o.globs[0].negated);
assert!(o.globs[1].pattern == "*.log" && o.globs[1].negated);
assert!(o.globs[2].pattern == "target/**" && o.globs[2].negated);
assert!(o.globs[3].pattern == "keep.tmp" && !o.globs[3].negated);
assert_eq!(&*o.query, "needle");
assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
let dbl: Options = argv_opts(&[Str::lit("-G"), Str::lit("!*.txt"), Str::lit("pat"), Str::lit("d")])?;
assert!(dbl.globs.len() == 1 && dbl.globs[0].pattern == "*.txt" && !dbl.globs[0].negated);
let trp: Options = argv_opts(&[Str::lit("-G"), Str::lit("!!*.txt"), Str::lit("pat"), Str::lit("d")])?;
assert!(trp.globs.len() == 1 && trp.globs[0].pattern == "*.txt" && trp.globs[0].negated);
let dash: Options = argv_opts(&[Str::lit("-G"), Str::lit("-dash.txt"), Str::lit("pat")])?;
assert!(dash.globs.len() == 1 && dash.globs[0].pattern == "-dash.txt" && dash.globs[0].negated);
assert_eq!(&*dash.query, "pat");
assert!(parse_fails(&vec![Str::lit("-G")]));
assert!(parse_fails(&vec![Str::lit("--glob-not")]));
assert!(parse_fails(&vec![Str::lit("-G"), Str::lit("[unclosed")]));
let msg_ok: bool = match 'try_1: {
let _o: Options = match argv_opts(&[Str::lit("-G"), Str::lit("[unclosed"), Str::lit("pat")]) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.contains("![unclosed"), Err(other) => return Err(other.into()), };
assert!(msg_ok);
assert!(HELP_TEXT.contains("-G, --glob-not GLOB         Exclude paths matching GLOB (same as -g '!GLOB'; -G '!GLOB' includes)"));
let spec: heme_cli::Spec = cli_spec();
assert!(long_flag_takes_value(&spec, b"--glob-not"));
assert!(short_flag_takes_value(&spec, b'G'));
assert!(long_flag_is_raw_or_glob("--glob-not"));
assert!(short_flag_is_raw_or_glob(b'G'));
let v: Options = argv_opts(&[Str::lit("--glob-not"), Str::lit("--files"), Str::lit("pat"), Str::lit("file")])?;
assert!(v.globs.len() == 1 && v.globs[0].pattern == "--files" && v.globs[0].negated);
assert!(!matches!(v.mode, Mode::Files) && matches!(v.mode, Mode::Lines));
assert_eq!(&*v.query, "pat");
assert!(v.roots.len() == 1 && root_is(&v, 0, "file"));
Ok(())
});
}

pub(crate) fn glob_not_names(root: &str, out: &str) -> Str {
let names: [Str; 4] = [Str::lit("!bang.txt"), Str::lit("a.txt"), Str::lit("b.TXT"), Str::lit("c.md")];
let mut hits: Str = Str::new();
for n in names.iter() {
if out.contains(&*t_host_join(root, n)) {
hits.push_str(n);
hits.push_str(" ");
}
}
hits
}

#[test]
fn g_glob_not_matches_ripgrep_16_filtering_double_negation_empty_globs_order_and_glob_case_insensitive() {
rt::testing::check(|| {
{
let _layer_5 = rt::tasks::deterministic();
let _layer_6 = rt::sys::SystemFs::provide();
let _layer_7 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_glob_not")?;
let end_3__ = 'defer_3: {
match rt::sys::fs::make_dir_all(&root) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
let names: [Str; 4] = [Str::lit("a.txt"), Str::lit("b.TXT"), Str::lit("c.md"), Str::lit("!bang.txt")];
for name in names.iter() {
match rt::sys::fs::write(&t_host_join(&root, name), &"hello\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
}
let (_, _, _, o_plain) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_plain), "b.TXT c.md ");
let (_, _, _, o_bang) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("!*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_bang), "!bang.txt a.txt ");
let (_, _, _, o_dbl) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("!!*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_dbl), "b.TXT c.md ");
let (_, _, _, o_ci) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("*.txt"), Str::lit("--glob-case-insensitive"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_ci), "c.md ");
let (_, _, _, o_ci_pre) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("--glob-case-insensitive"), Str::lit("-G"), Str::lit("*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_ci_pre), "c.md ");
let (_, _, _, o_eq) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("--glob-not=*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_eq), "b.TXT c.md ");
let (_, _, _, o_att) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G*.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_att), "b.TXT c.md ");
let (_, _, _, o_g_bang) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-g"), Str::lit("*.txt"), Str::lit("-G"), Str::lit("a.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_g_bang), "!bang.txt ");
let (_, _, _, o_bang_g) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("*.txt"), Str::lit("-g"), Str::lit("a.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_bang_g), "a.txt ");
let (_, _, _, o_empty) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::new(), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_empty), "!bang.txt a.txt b.TXT c.md ");
let (_, _, _, o_bare_bang) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("!"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_bare_bang), "!bang.txt a.txt b.TXT c.md ");
let (_, _, _, o_escaped) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-l"), Str::lit("-G"), Str::lit("\\!bang.txt"), Str::lit("hello")]) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_3 Err(e.into()) };
assert_eq!(&*glob_not_names(&root, &o_escaped), "a.txt b.TXT c.md ");
Ok(())
};
t_cleanup(&root);
end_3__
}
});
}
