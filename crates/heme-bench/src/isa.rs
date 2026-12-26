//! `--check-isa` / `--forbid-avx512`: counts instructions touching `%zmm` / `%ymm` registers in
//! `objdump` output, for the benchmarked binaries and (on Linux) their shared libraries.
use crate::binary::{MAX_INSPECT, Target, basename, on_path, os_text, resolve, resolve_exec};
use crate::fmt::exit_code;
use crate::ldd;
use crate::shell::{is_dispatcher, is_shell_call};
use crate::suite::Command;
use crate::types::{BinaryMeta, Failure, broken, gate};
use std::io::{BufRead, BufReader};
use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, Stdio};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// Advisory: anything that cannot be verified becomes a note.
    Check,
    /// Fail closed.
    Forbid,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Counts {
    pub zmm: u64,
    pub ymm: u64,
    pub lines: u64,
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'%'
}

/// Whether `s` starts with `%<c>mm0..31` followed by a non-identifier byte.
fn register(s: &[u8], c: u8) -> bool {
    let named = s.len() > 4
        && s[0] == b'%'
        && s[1].eq_ignore_ascii_case(&c)
        && s[2..4].eq_ignore_ascii_case(b"mm");
    if !named {
        return false;
    }
    let digits = s[4..].iter().take_while(|b| b.is_ascii_digit()).count();
    let end = 4 + digits;
    let index = std::str::from_utf8(&s[4..end])
        .ok()
        .and_then(|d| d.parse::<u32>().ok());
    index.is_some_and(|i| i < 32) && s.get(end).is_none_or(|b| !is_ident(*b))
}

impl Counts {
    /// Adds one AT&T-syntax line, `  addr:<tab>insn`. Comments and `<symbol+off>` are ignored.
    fn line(&mut self, line: &[u8]) {
        let addr = line.trim_ascii_start();
        let hex = addr.iter().take_while(|b| b.is_ascii_hexdigit()).count();
        let body = match addr[hex..] {
            [b':', b' ' | b'\t', ref rest @ ..] if hex > 0 => rest,
            _ => return,
        };
        let (mut insn, mut zmm, mut ymm, mut depth, mut prev) = (false, false, false, 0u32, false);
        for (i, &b) in body.iter().enumerate() {
            match b {
                // Ends the line even inside a symbol annotation, as upstream does.
                b'#' => break,
                b'<' => {
                    depth += 1;
                    insn = true;
                    prev = false;
                }
                b'>' if depth > 0 => {
                    depth -= 1;
                    prev = false;
                }
                _ if depth > 0 => {}
                _ => {
                    insn |= !b.is_ascii_whitespace();
                    if b == b'%' && !prev {
                        zmm |= register(&body[i..], b'z');
                        ymm |= register(&body[i..], b'y');
                    }
                    prev = is_ident(b);
                }
            }
        }
        self.lines += u64::from(insn);
        self.zmm += u64::from(insn && zmm);
        self.ymm += u64::from(insn && ymm);
    }
}

/// Exit code, or the negated signal number.
pub fn status_code(s: ExitStatus) -> i32 {
    s.code().unwrap_or_else(|| -s.signal().unwrap_or(1))
}

/// objdump reads `-x` as an option and `@x` as a response file, even after `--`.
pub fn safe_operand(path: &str) -> String {
    if path.starts_with(['-', '@']) {
        format!("./{path}")
    } else {
        path.into()
    }
}

struct Objdump {
    path: String,
    llvm: bool,
}

impl Objdump {
    fn find(path_env: &str) -> Option<Objdump> {
        [("llvm-objdump", true), ("objdump", false)]
            .into_iter()
            .find_map(|(n, llvm)| on_path(n, path_env).map(|path| Objdump { path, llvm }))
    }
    fn name(&self) -> &'static str {
        if self.llvm { "llvm-objdump" } else { "objdump" }
    }
    fn scan(&self, bin: &str) -> Result<Counts, String> {
        let tool = basename(&self.path);
        let mut cmd = std::process::Command::new(&self.path);
        cmd.args(["-d", "--no-show-raw-insn"]);
        if self.llvm {
            cmd.arg("--x86-asm-syntax=att");
        } else {
            cmd.args(["-M", "att"]);
        }
        cmd.arg(safe_operand(bin))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "--check-isa: failed to run {tool} on '{bin}': {}",
                os_text(&e)
            )
        })?;
        let mut out = BufReader::with_capacity(1 << 16, child.stdout.take().unwrap());
        let mut counts = Counts::default();
        let mut buf = vec![];
        let read = loop {
            buf.clear();
            match out.read_until(b'\n', &mut buf) {
                Ok(0) => break Ok(()),
                Ok(_) => counts.line(&buf),
                Err(e) => break Err(e),
            }
        };
        if let Err(e) = read {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "--check-isa: failed reading {tool} output for '{bin}': {}",
                os_text(&e)
            ));
        }
        let st = child.wait().map_err(|e| {
            format!(
                "--check-isa: failed waiting for {tool} on '{bin}': {}",
                os_text(&e)
            )
        })?;
        match status_code(st) {
            0 => Ok(counts),
            c => Err(format!(
                "--check-isa: {tool} exited with {} on '{bin}'",
                exit_code(c)
            )),
        }
    }
}

fn check_identity(shown: &str, t: &Target, when: &str) -> Result<(), Failure> {
    match t.unchanged() {
        Some(true) => Ok(()),
        Some(false) => Err(gate(format!("--check-isa: '{shown}' changed {when}"))),
        None => Err(gate(format!(
            "--check-isa: '{shown}' could not be stat'd {when}"
        ))),
    }
}

/// Scans each distinct file once.
struct Scanner {
    tool: Objdump,
    cache: Vec<(Target, Counts)>,
}

impl Scanner {
    fn scan(&mut self, shown: &str, t: &Target) -> Result<Counts, Failure> {
        if let Some((_, c)) = self.cache.iter().find(|(k, _)| k == t) {
            return Ok(*c);
        }
        let c = self.tool.scan(&t.path).map_err(gate)?;
        check_identity(shown, t, "during disassembly")?;
        self.cache.push((t.clone(), c));
        Ok(c)
    }
}

pub struct Env<'a> {
    pub path: &'a str,
    pub cwd: Option<&'a str>,
    /// The child's environment, when `--env` changed it.
    pub child: Option<&'a [String]>,
}

/// Fills the ISA fields of every binary, returning notes; `Forbid` refuses whatever is unverified.
pub fn apply(
    bins: &mut [Option<BinaryMeta>],
    targets: &[Option<Target>],
    mode: Mode,
    deps: bool,
    env: &Env,
) -> Result<Vec<String>, Failure> {
    let mut notes = vec![];
    if mode == Mode::Off {
        return Ok(notes);
    }
    let forbid = mode == Mode::Forbid;
    let mut need_tool = false;
    for (i, slot) in bins.iter_mut().enumerate() {
        let n = i + 1;
        let Some(m) = slot else {
            if forbid {
                return Err(gate(format!(
                    "--forbid-avx512: command #{n} has no resolved binary to scan (pass --bin <PATH>)"
                )));
            }
            notes.push(format!(
                "--check-isa: command #{n} skipped (unresolved binary; unverified)"
            ));
            continue;
        };
        let p = m.path.clone();
        let (refusal, note, mark) = match m.format.as_str() {
            "script" => (
                format!("cannot verify script '{p}' (pass --bin <PATH> for its native binary)"),
                format!("skipped script '{p}' (unverified)"),
                "unverified: script",
            ),
            "large-file" => (
                format!("cannot verify '{p}' (exceeds 256 MiB inspection limit)"),
                format!("skipped '{p}' (exceeds 256 MiB inspection limit; unverified)"),
                "unverified: > 256 MiB",
            ),
            f if !is_native(m) => (
                format!(
                    "cannot verify '{p}' (unrecognized format '{f}', arch '{}')",
                    m.arch
                ),
                format!(
                    "skipped '{p}' (unrecognized format '{f}', arch '{}'; unverified)",
                    m.arch
                ),
                "unverified: unknown format/arch",
            ),
            _ => {
                need_tool |= m.arch == "x86_64";
                continue;
            }
        };
        if forbid {
            return Err(gate(format!("--forbid-avx512: {refusal}")));
        }
        notes.push(format!("--check-isa: {note}"));
        m.isa_note = Some(mark.into());
    }
    let mut scanner = None;
    if need_tool {
        let tool = Objdump::find(env.path).ok_or_else(|| {
            gate("--check-isa: neither llvm-objdump nor objdump was found on PATH")
        })?;
        scanner = Some(Scanner {
            tool,
            cache: vec![],
        });
    }
    for (m, t) in bins.iter_mut().zip(targets) {
        let (Some(m), Some(t)) = (m, t) else { continue };
        if !is_native(m) {
            continue;
        }
        if m.arch != "x86_64" {
            m.isa_note = Some("not x86-64".into());
            continue;
        }
        let sc = scanner
            .as_mut()
            .expect("an x86-64 binary requires the tool");
        let tool = sc.tool.name();
        check_identity(&m.path, t, "before disassembly")?;
        let c = sc.scan(&m.path, t)?;
        m.isa_tool = Some(tool.into());
        if c.lines == 0 {
            if forbid {
                return Err(gate(format!(
                    "--forbid-avx512: '{}' produced no disassembled instructions (scanned with {tool})",
                    m.path
                )));
            }
            notes.push(format!(
                "--check-isa: '{}' produced no disassembled instructions via {tool} (unverified)",
                m.path
            ));
            m.isa_note = Some("unverified: no instructions disassembled".into());
            continue;
        }
        if forbid && c.zmm > 0 {
            return Err(broken(format!(
                "--forbid-avx512: '{}' contains {} %zmm instruction(s) (scanned with {tool})",
                m.path, c.zmm
            )));
        }
        let dynamic = m.linkage == "dynamic" || !m.needed_libs.is_empty();
        if deps && cfg!(target_os = "linux") && m.format == "ELF64" && dynamic {
            scan_deps(m, t, forbid, sc, env, &mut notes)?;
        }
        (m.zmm_insns, m.ymm_insns, m.disasm_lines) = (Some(c.zmm), Some(c.ymm), Some(c.lines));
    }
    Ok(notes)
}

fn is_native(m: &BinaryMeta) -> bool {
    matches!(m.format.as_str(), "ELF64" | "Mach-O 64" | "PE32+")
        && !matches!(m.arch.as_str(), "unknown" | "noarch" | "")
}

/// Scans the resolved `DT_NEEDED` closure of a Linux binary.
fn scan_deps(
    m: &mut BinaryMeta,
    t: &Target,
    forbid: bool,
    sc: &mut Scanner,
    env: &Env,
    notes: &mut Vec<String>,
) -> Result<(), Failure> {
    let bin = m.path.clone();
    let tool = sc.tool.name();
    let libs = match ldd::resolve_deps(&t.path, &m.needed_libs, env) {
        Ok(d) => d,
        Err(why) if forbid => {
            return Err(gate(format!(
                "--forbid-avx512: failed resolving DT_NEEDED libraries for '{bin}': {why} (pass --no-isa-deps to skip)"
            )));
        }
        Err(why) => {
            notes.push(format!(
                "--check-isa: '{bin}' skipped DT_NEEDED scan ({why}; unverified)"
            ));
            return Ok(());
        }
    };
    // Each problem has a finding, a refusal under --forbid-avx512, and an advisory note.
    let mut report = |finding: String, refusal: String, note: String| {
        m.dep_isa_findings.push(finding);
        if forbid {
            return Err(gate(format!("--forbid-avx512: {refusal}")));
        }
        notes.push(format!("--check-isa: '{bin}' {note}"));
        Ok(())
    };
    let mut scanned = 0;
    for p in &libs.paths {
        let base = basename(p);
        let meta = std::fs::metadata(p).ok().filter(|m| m.is_file());
        let Some(meta) = meta else {
            report(
                format!("{base}: unverified (unreadable)"),
                format!("cannot stat DT_NEEDED library '{p}' for '{bin}'"),
                format!("dependency '{base}' unreadable (unverified)"),
            )?;
            continue;
        };
        if meta.len() > MAX_INSPECT {
            report(
                format!("{base}: unverified (> 256 MiB)"),
                format!(
                    "DT_NEEDED library '{base}' for '{bin}' exceeds 256 MiB limit (pass --no-isa-deps to skip)"
                ),
                format!("dependency '{base}' exceeds 256 MiB limit (unverified)"),
            )?;
            continue;
        }
        let c = sc.scan(base, &Target::new(p, &meta))?;
        scanned += 1;
        if c.lines == 0 {
            report(
                format!("{base}: unverified (no instructions disassembled)"),
                format!(
                    "DT_NEEDED library '{base}' for '{bin}' produced no disassembled instructions"
                ),
                format!("dependency '{base}' produced no disassembled instructions (unverified)"),
            )?;
        } else if c.zmm > 0 {
            let z = c.zmm;
            if forbid {
                return Err(broken(format!(
                    "--forbid-avx512: '{bin}' dependency '{base}' contains {z} %zmm instruction(s) (scanned with {tool}; may include IFUNC/CPUID runtime dispatch; pass --no-isa-deps to skip)"
                )));
            }
            report(
                format!("{base}: {z} %zmm (may include IFUNC/CPUID runtime dispatch)"),
                String::new(),
                format!(
                    "dependency '{base}' contains {z} %zmm instruction(s) (may include IFUNC/CPUID runtime dispatch)"
                ),
            )?;
        }
    }
    for miss in &libs.unresolved {
        report(
            format!("{miss}: unverified (not found)"),
            format!(
                "unresolved DT_NEEDED library '{miss}' for '{bin}' (pass --no-isa-deps to skip)"
            ),
            format!("dependency '{miss}' not found (unverified)"),
        )?;
    }
    if libs.truncated {
        let max = ldd::MAX_DEPS;
        report(
            format!("truncated at {max} unique DT_NEEDED libraries"),
            format!(
                "'{bin}' exceeds {max} unique DT_NEEDED libraries (pass --no-isa-deps to skip)"
            ),
            format!("DT_NEEDED scan truncated at {max} libraries (unverified)"),
        )?;
    }
    m.dep_isa_scanned = Some(scanned);
    Ok(())
}

/// Confirms right before a launch that `cmd` still resolves to the scanned, unmodified file.
pub fn recheck(
    cmd: &Command,
    t: &Target,
    shown: &str,
    exec: Option<&str>,
    cwd: Option<&str>,
    path_env: &str,
) -> Result<(), Failure> {
    let fail = |why: String| Err(gate(format!("--check-isa: '{shown}' {why}")));
    if let (None, Some(orig)) = (&cmd.bin, exec) {
        match resolve_exec(&cmd.argv[0], path_env) {
            Ok(p) if p == orig => {}
            Ok(p) => {
                return fail(format!(
                    "resolved to '{p}' before execution (expected '{orig}')"
                ));
            }
            Err(e) => return fail(format!("failed resolution before execution: {e}")),
        }
    }
    match resolve(cmd, exec, cwd, path_env) {
        Ok(Some((_, p))) => {
            let shell = cmd.bin.is_none() && exec.is_none() && is_shell_call(&cmd.argv);
            if shell && is_dispatcher(&p) {
                return fail(format!(
                    "resolved to disallowed shell target '{p}' before execution"
                ));
            }
            if p != t.path {
                return fail(format!(
                    "resolved to '{p}' before execution (expected '{}')",
                    t.path
                ));
            }
        }
        Ok(None) => return fail("could not be resolved before execution".into()),
        Err(e) => return fail(format!("failed resolution before execution: {e}")),
    }
    check_identity(shown, t, "before execution")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(text: &str) -> Counts {
        let mut c = Counts::default();
        text.lines().for_each(|l| c.line(l.as_bytes()));
        c
    }

    #[test]
    fn counts_instructions_by_widest_register_family() {
        let c = count(
            "a.out:     file format elf64-x86-64\n\n0000000000001000 <main>:\n\
             \x20 1000:\tvaddps %zmm1, %zmm2, %zmm3\n\
             \x20 1006:\tvaddps %YMM1,%ymm2,%ymm31\n\
             \x20 100a:\tvextractf64x4 $1,%zmm0,%ymm0\n\
             \x20 1010:\tcallq 2000 <f_%zmm1>\n\
             \x20 1015:\tnop # %zmm4\n\
             \x20 1016:\tfoo %zmm32,%zmmx,x%zmm1,%zmm1a\n\
             \x20 1017:\t\n\
             \x20 zz: %zmm1\n",
        );
        assert_eq!(
            c,
            Counts {
                zmm: 2,
                ymm: 2,
                lines: 6
            }
        );
    }

    #[test]
    fn operands_cannot_be_mistaken_for_options() {
        assert_eq!(safe_operand("-x"), "./-x");
        assert_eq!(safe_operand("@x"), "./@x");
        assert_eq!(safe_operand("/x"), "/x");
    }
}
