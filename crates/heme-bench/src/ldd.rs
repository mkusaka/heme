//! Shared-library closure of a Linux ELF binary, from `ldd` under the child's loader environment,
//! or from `DT_NEEDED` names probed in the standard directories when `ldd` is unusable.
use crate::binary::{basename, canonical, is_file, join_cwd, on_path, os_text};
use crate::fmt::exit_code;
use crate::isa::{Env, safe_operand, status_code};
use std::io::Read;
use std::process::{Command, Stdio};

pub const MAX_DEPS: usize = 64;
const MAX_OUTPUT: u64 = 1 << 20;
/// `ldd` output is attributed to these; anything else in the environment is passed through.
const LOADER_KEYS: [&str; 7] = [
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "LD_AUDIT",
    "LD_DYNAMIC_WEAK",
    "LD_HWCAP_MASK",
    "LD_ORIGIN_PATH",
    "GLIBC_TUNABLES",
];

#[derive(Default, Debug, PartialEq)]
pub struct Deps {
    pub paths: Vec<String>,
    pub unresolved: Vec<String>,
    pub truncated: bool,
}

fn push_unique(v: &mut Vec<String>, s: &str) {
    if !s.is_empty() && !v.iter().any(|x| x == s) {
        v.push(s.into());
    }
}

/// Removes the trailing ` (0x...)` load address.
fn strip_addr(raw: &str) -> &str {
    let t = raw.trim_ascii();
    if !t.ends_with(')') {
        return t;
    }
    if t.starts_with("(0x") {
        return "";
    }
    t.rfind(" (0x").map_or(t, |i| t[..i].trim_ascii())
}

/// The kernel's virtual library and the loader itself are not dependencies to scan.
fn is_virtual(name: &str) -> bool {
    let b = basename(name);
    ["linux-vdso", "linux-gate", "ld-linux", "ld-musl"]
        .iter()
        .any(|p| b.starts_with(p))
        || name == "statically linked"
}

#[derive(Default, Debug)]
pub struct Parsed {
    paths: Vec<String>,
    /// `(name, relative path)`.
    relative: Vec<(String, String)>,
    matched: Vec<String>,
    pub unresolved: Vec<String>,
}

pub fn parse(text: &str) -> Parsed {
    let mut o = Parsed::default();
    for t in text.lines().map(str::trim) {
        if t.is_empty()
            || t == "statically linked"
            || t.starts_with("statically linked ")
            || t == "not a dynamic executable"
        {
            continue;
        }
        if let Some((l, r)) = t.split_once(" => ") {
            let (name, path) = (l.trim_ascii(), strip_addr(r));
            if name.is_empty() || is_virtual(name) {
            } else if path == "not found" || path.starts_with("not found ") || !path.contains('/') {
                push_unique(&mut o.unresolved, name);
            } else if is_virtual(path) {
                push_unique(&mut o.matched, name);
            } else if path.starts_with('/') {
                o.paths.push(path.into());
                push_unique(&mut o.matched, name);
            } else {
                o.relative.push((name.into(), path.into()));
            }
            continue;
        }
        let p = strip_addr(t);
        if p.is_empty() || is_virtual(p) {
            continue;
        }
        if p.starts_with('/') {
            push_unique(&mut o.matched, p);
            o.paths.push(p.into());
        } else if p.starts_with("./")
            || p.starts_with("../")
            || (p.len() < t.len() && p.contains('/'))
        {
            o.relative.push((p.into(), p.into()));
        }
    }
    o
}

/// Resolves relative paths against `cwd` and reports every expected library `ldd` left out.
pub fn reconcile(text: &str, cwd: Option<&str>, expected: &[String]) -> Deps {
    let mut p = parse(text);
    for (name, rel) in std::mem::take(&mut p.relative) {
        let abs = cwd.and_then(|d| canonical(&join_cwd(Some(d), &rel)));
        match abs.filter(|a| is_file(a)) {
            Some(a) => {
                push_unique(&mut p.matched, &name);
                p.paths.push(a);
            }
            None => push_unique(&mut p.unresolved, &name),
        }
    }
    for n in expected {
        let found = is_virtual(n)
            || p.matched.contains(n)
            || p.paths
                .iter()
                .any(|x| x == n || (!n.contains('/') && basename(x) == n));
        if !found {
            push_unique(&mut p.unresolved, n);
        }
    }
    Deps {
        paths: p.paths,
        unresolved: p.unresolved,
        truncated: false,
    }
}

fn dedup(raw: Vec<String>, unresolved: Vec<String>) -> Deps {
    let mut d = Deps {
        unresolved,
        ..Default::default()
    };
    for p in raw {
        let c = canonical(&p).unwrap_or(p);
        if d.paths.contains(&c) {
            continue;
        }
        if d.paths.len() == MAX_DEPS {
            d.truncated = true;
            break;
        }
        d.paths.push(c);
    }
    d
}

/// The last value of `key`, or an empty string.
pub fn value<'a>(env: &'a [String], key: &str) -> &'a str {
    env.iter()
        .rev()
        .find_map(|e| e.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or("")
}

/// Whether anything steers the loader away from its defaults.
pub fn has_loader_env(child: &[String]) -> bool {
    LOADER_KEYS.iter().any(|k| !value(child, k).is_empty())
}

/// Splits a loader list, where `LD_PRELOAD` also separates on blanks.
fn list(raw: &str, blanks: bool) -> impl Iterator<Item = &str> {
    raw.split(move |c| c == ':' || (blanks && (c == ' ' || c == '\t')))
        .filter(|s| !s.is_empty())
}

/// Our own environment with the child's loader variables. `ldd` ignores audit modules, so
/// `LD_AUDIT` is dropped here and reported as unresolved by the caller.
pub fn ldd_env(inherited: &[String], child: &[String]) -> Vec<String> {
    let key = |e: &String| e.split('=').next().unwrap().to_string();
    let mut out: Vec<String> = inherited
        .iter()
        .filter(|e| !LOADER_KEYS.contains(&key(e).as_str()))
        .cloned()
        .collect();
    for k in LOADER_KEYS.iter().filter(|k| **k != "LD_AUDIT") {
        if child.iter().any(|e| key(e) == *k) {
            out.push(format!("{k}={}", value(child, k)));
        }
    }
    out
}

fn run(cmd: &mut Command) -> Result<(i32, String), String> {
    let text = |e: std::io::Error| os_text(&e);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(text)?;
    let mut out = vec![];
    let mut pipe = child.stdout.take().unwrap().take(MAX_OUTPUT + 1);
    let read = pipe.read_to_end(&mut out);
    let too_long = out.len() as u64 > MAX_OUTPUT;
    if too_long || read.is_err() {
        let _ = child.kill();
    }
    let st = child.wait().map_err(text)?;
    read.map_err(text)?;
    if too_long {
        return Err(format!("output exceeded {MAX_OUTPUT} B limit"));
    }
    Ok((status_code(st), String::from_utf8_lossy(&out).into_owned()))
}

pub fn parse_readelf(text: &str) -> Vec<String> {
    let mut out = vec![];
    for l in text.lines().filter(|l| l.contains("(NEEDED)")) {
        let name = l
            .split_once('[')
            .and_then(|(_, r)| Some(r.split_once(']')?.0));
        push_unique(&mut out, name.unwrap_or("").trim_ascii());
    }
    out
}

fn readelf_needed(bin: &str, path_env: &str) -> Result<Vec<String>, String> {
    let tool = on_path("readelf", path_env).ok_or("ldd and readelf unavailable")?;
    match run(Command::new(tool).args(["-d", "--", bin])) {
        Ok((0, out)) => Ok(parse_readelf(&out)),
        Ok((c, _)) => Err(format!("readelf exited with {}", exit_code(c))),
        Err(e) => Err(format!("readelf failed: {e}")),
    }
}

fn in_standard_dirs(name: &str) -> Option<String> {
    if name.starts_with('/') {
        return is_file(name).then(|| name.into());
    }
    [
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/lib",
        "/usr/lib",
    ]
    .iter()
    .map(|d| format!("{d}/{name}"))
    .find(|p| is_file(p))
}

pub fn resolve_deps(path: &str, needed: &[String], env: &Env) -> Result<Deps, String> {
    let bin = safe_operand(&canonical(path).unwrap_or_else(|| path.into()));
    let inherited: Vec<String> = crate::exec::inherited_env()
        .iter()
        .map(|e| String::from_utf8_lossy(e).into_owned())
        .collect();
    let child = env.child.unwrap_or(&inherited);
    let mut names = needed.to_vec();
    let mut ldd_error = None;
    if let Some(tool) = on_path("ldd", env.path) {
        let mut cmd = Command::new(tool);
        cmd.args(["--", &bin]).env_clear();
        cmd.envs(
            ldd_env(&inherited, child)
                .iter()
                .filter_map(|e| e.split_once('=')),
        );
        if let Some(d) = env.cwd {
            cmd.current_dir(d);
        }
        match run(&mut cmd) {
            Ok((0, out)) => {
                if names.is_empty() {
                    names = readelf_needed(&bin, env.path)?;
                }
                for p in list(value(child, "LD_PRELOAD"), true) {
                    push_unique(&mut names, p);
                }
                let base = env.cwd.map(Into::into).or_else(|| canonical("."));
                let mut d = reconcile(&out, base.as_deref(), &names);
                for a in list(value(child, "LD_AUDIT"), false) {
                    push_unique(&mut d.unresolved, &format!("LD_AUDIT:{a}"));
                }
                return Ok(dedup(d.paths, d.unresolved));
            }
            Ok((c, _)) => ldd_error = Some(format!("exited with {}", exit_code(c))),
            Err(e) => ldd_error = Some(e),
        }
    }
    // Guessing at library locations would be wrong when the loader was told to look elsewhere.
    if has_loader_env(child) {
        return Err(format!(
            "ldd unavailable or failed with active loader environment ({})",
            LOADER_KEYS.join("/")
        ));
    }
    if let (Some(_), Some(e)) = (env.cwd, ldd_error) {
        return Err(format!("ldd failed under working directory: {e}"));
    }
    if names.is_empty() {
        names = readelf_needed(&bin, env.path)?;
    }
    let (mut raw, mut unresolved) = (vec![], vec![]);
    for n in names.iter().filter(|n| !is_virtual(n)) {
        match in_standard_dirs(n) {
            Some(p) => raw.push(p),
            None => push_unique(&mut unresolved, n),
        }
    }
    Ok(dedup(raw, unresolved))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: &str = "\tlinux-vdso.so.1 (0x00007ffd)\n\
        \tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f1)\n\
        \tlibgone.so => not found\n\
        \tlibempty.so => (0x00007f2)\n\
        \tlibrel.so => ./sub/librel.so (0x00007f3)\n\
        \t/opt/with space/libx.so (0x00007f4)\n\
        \t/lib64/ld-linux-x86-64.so.2 (0x00007f5)\n";

    #[test]
    fn ldd_lines_are_classified() {
        let d = reconcile(OUT, None, &["libc.so.6".into(), "libother.so".into()]);
        assert_eq!(
            d.paths,
            ["/lib/x86_64-linux-gnu/libc.so.6", "/opt/with space/libx.so"]
        );
        assert_eq!(
            d.unresolved,
            ["libgone.so", "libempty.so", "librel.so", "libother.so"]
        );
    }

    #[test]
    fn static_binaries_have_no_dependencies() {
        for t in ["\tstatically linked\n", "\tnot a dynamic executable\n", ""] {
            assert_eq!(reconcile(t, None, &[]), Deps::default());
        }
    }

    #[test]
    fn relative_paths_resolve_against_the_child_directory() {
        let t = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(t.path()).unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/librel.so"), "").unwrap();
        let d = reconcile(OUT, root.to_str(), &[]);
        assert!(
            d.paths
                .contains(&root.join("sub/librel.so").to_str().unwrap().into())
        );
        assert!(!d.unresolved.contains(&"librel.so".to_string()));
    }

    #[test]
    fn dependency_list_is_capped() {
        let raw = (0..=MAX_DEPS)
            .map(|i| format!("/nonexistent/{i}"))
            .collect();
        let d = dedup(raw, vec![]);
        assert!(d.truncated && d.paths.len() == MAX_DEPS);
    }

    #[test]
    fn loader_variables_come_from_the_child() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let env = ldd_env(
            &s(&["A=1", "LD_PRELOAD=old", "LD_LIBRARY_PATH=/p"]),
            &s(&["A=2", "LD_PRELOAD=x y", "LD_AUDIT=a.so"]),
        );
        assert_eq!(env, ["A=1", "LD_PRELOAD=x y"]);
        assert_eq!(list("a b:c", true).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(list("a b::c", false).collect::<Vec<_>>(), ["a b", "c"]);
    }

    #[test]
    fn readelf_names() {
        let t = " 0x01 (NEEDED)  Shared library: [libm.so.6]\n 0x0e (SONAME) [x]\n (NEEDED) []\n";
        assert_eq!(parse_readelf(t), ["libm.so.6"]);
    }
}
