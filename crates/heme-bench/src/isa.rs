//! `--check-isa` / `--forbid-avx512`: counts instructions touching `%zmm` / `%ymm` registers in
//! `objdump` output, for the benchmarked binaries and (on Linux) their shared libraries.
use crate::binary::{
    MAX_INSPECT, Target, basename, canonical, on_path, os_text, resolve, resolve_exec,
};
use crate::fmt::exit_code;
use crate::ldd;
use crate::shell::{is_dispatcher, is_shell_call};
use crate::suite::Command;
use crate::types::{BinaryMeta, Failure, Kind};
use std::io::{ErrorKind, Read};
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

/// Where the scanner is on a line of the form `  addr:<tab>insn  # comment`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    LeadWs,
    AddrHex,
    AfterColon,
    Body,
    Comment,
    /// Not an instruction line.
    Skip,
}

/// How much of a register name has been read.
#[derive(Clone, Copy)]
enum Token {
    Idle,
    Percent,
    /// `%z` or `%y` and the number of `m`s after it.
    Family {
        zmm: bool,
        ms: u8,
    },
    Index {
        zmm: bool,
        index: u8,
    },
}

/// Counts instructions in AT&T-syntax `objdump -d --no-show-raw-insn` output, in constant space
/// and from chunks cut anywhere. Comments and `<symbol+off>` annotations do not count as uses.
pub struct Scanner {
    phase: Phase,
    token: Token,
    has_mnemonic: bool,
    zmm: bool,
    ymm: bool,
    prev_ident: bool,
    angle_depth: u32,
    counts: Counts,
}

/// Appends a decimal digit, saturating above every register number.
pub fn push_digit(index: u8, digit: u8) -> u8 {
    if index < 20 && digit <= 9 {
        index * 10 + digit
    } else {
        255
    }
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'%'
}

impl Scanner {
    pub fn new() -> Scanner {
        Scanner {
            phase: Phase::LeadWs,
            token: Token::Idle,
            has_mnemonic: false,
            zmm: false,
            ymm: false,
            prev_ident: false,
            angle_depth: 0,
            counts: Counts::default(),
        }
    }

    /// The token ended on a boundary: `%zmm0` to `%zmm31` and their `%ymm` halves count.
    fn commit(&mut self) {
        if let Token::Index { zmm, index: 0..32 } = self.token {
            self.zmm |= zmm;
            self.ymm |= !zmm;
        }
        self.token = Token::Idle;
    }

    fn flush_line(&mut self) {
        self.commit();
        if self.has_mnemonic && matches!(self.phase, Phase::Body | Phase::Comment) {
            self.counts.lines += 1;
            self.counts.zmm += u64::from(self.zmm);
            self.counts.ymm += u64::from(self.ymm);
        }
        *self = Scanner {
            counts: self.counts,
            ..Scanner::new()
        };
    }

    fn body_byte(&mut self, b: u8) {
        match b {
            b'#' => {
                self.commit();
                self.phase = Phase::Comment;
                return;
            }
            b'<' => {
                if self.angle_depth == 0 {
                    self.commit();
                    self.prev_ident = false;
                    self.has_mnemonic = true;
                }
                self.angle_depth = self.angle_depth.saturating_add(1);
                return;
            }
            _ if self.angle_depth > 0 => {
                if b == b'>' {
                    self.angle_depth -= 1;
                    self.prev_ident = false;
                }
                return;
            }
            b' ' | b'\t' => {}
            _ => self.has_mnemonic = true,
        }
        let ident = is_ident(b);
        self.token = match (self.token, b.to_ascii_lowercase()) {
            (Token::Idle, b'%') if !self.prev_ident => Token::Percent,
            (Token::Percent, c @ (b'z' | b'y')) => Token::Family {
                zmm: c == b'z',
                ms: 0,
            },
            (Token::Family { zmm, ms: ms @ 0..2 }, b'm') => Token::Family { zmm, ms: ms + 1 },
            (Token::Family { zmm, ms: 2 }, b'0'..=b'9') => Token::Index {
                zmm,
                index: b - b'0',
            },
            (Token::Index { zmm, index }, b'0'..=b'9') => Token::Index {
                zmm,
                index: push_digit(index, b - b'0'),
            },
            (Token::Index { .. }, _) if !ident => {
                self.commit();
                Token::Idle
            }
            _ => Token::Idle,
        };
        self.prev_ident = ident;
    }

    pub fn feed(&mut self, chunk: &[u8]) {
        for &b in chunk {
            if b == b'\n' {
                self.flush_line();
                continue;
            }
            if b == b'\r' {
                continue;
            }
            self.phase = match (self.phase, b) {
                (Phase::Body, _) => {
                    self.body_byte(b);
                    continue;
                }
                (Phase::Comment | Phase::Skip, _) => continue,
                (Phase::LeadWs, b' ' | b'\t') => Phase::LeadWs,
                (Phase::LeadWs | Phase::AddrHex, _) if b.is_ascii_hexdigit() => Phase::AddrHex,
                (Phase::AddrHex, b':') => Phase::AfterColon,
                (Phase::AfterColon, b' ' | b'\t') => Phase::Body,
                _ => Phase::Skip,
            };
        }
    }

    /// Totals, counting a last line without a newline.
    pub fn finish(mut self) -> Counts {
        self.flush_line();
        self.counts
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

pub struct Objdump {
    path: String,
    pub llvm: bool,
}

impl Objdump {
    pub fn find(path_env: &str) -> Option<Objdump> {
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
        let mut out = child.stdout.take().expect("stdout is piped");
        let mut scanner = Scanner::new();
        let mut buf = vec![0u8; 1 << 16];
        let read = loop {
            match out.read(&mut buf) {
                Ok(0) => break Ok(()),
                Ok(n) => scanner.feed(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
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
            0 => Ok(scanner.finish()),
            c => Err(format!(
                "--check-isa: {tool} exited with {} on '{bin}'",
                exit_code(c)
            )),
        }
    }
}

pub fn check_identity(shown: &str, t: &Target, when: &str) -> Result<(), Failure> {
    match t.unchanged() {
        Some(true) => Ok(()),
        Some(false) => {
            Err(Kind::IsaScanFailed.because(format!("--check-isa: '{shown}' changed {when}")))
        }
        None => Err(Kind::IsaScanFailed
            .because(format!("--check-isa: '{shown}' could not be stat'd {when}"))),
    }
}

/// `phase` is `before` or `during`.
pub fn check_scan_target(shown: &str, t: &Target, phase: &str) -> Result<(), Failure> {
    if t.len > MAX_INSPECT {
        return Err(Kind::IsaScanFailed.because(format!(
            "--check-isa: '{shown}' exceeds 256 MiB inspection limit {phase} disassembly"
        )));
    }
    check_identity(shown, t, &format!("{phase} disassembly"))
}

/// Scans each distinct file once.
struct ScanCache {
    tool: Objdump,
    cache: Vec<(Target, Counts)>,
}

impl ScanCache {
    fn scan(&mut self, shown: &str, t: &Target) -> Result<Counts, Failure> {
        if let Some((_, c)) = self.cache.iter().find(|(k, _)| k == t) {
            return Ok(*c);
        }
        let c = self
            .tool
            .scan(&t.path)
            .map_err(|m| Kind::IsaScanFailed.because(m))?;
        check_scan_target(shown, t, "during")?;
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
                return Err(Kind::IsaScanFailed.because(format!(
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
            return Err(Kind::IsaScanFailed.because(format!("--forbid-avx512: {refusal}")));
        }
        notes.push(format!("--check-isa: {note}"));
        m.isa_note = Some(mark.into());
    }
    let mut scanner = None;
    if need_tool {
        let tool = Objdump::find(env.path).ok_or_else(|| {
            Kind::IsaScanFailed
                .because("--check-isa: neither llvm-objdump nor objdump was found on PATH")
        })?;
        scanner = Some(ScanCache {
            tool,
            cache: vec![],
        });
    }
    for (i, slot) in bins.iter_mut().enumerate() {
        let Some(m) = slot else { continue };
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
        let found;
        let t = match targets.get(i).and_then(Option::as_ref) {
            Some(t) => t,
            None => {
                let real = canonical(&m.path).unwrap_or_else(|| m.path.clone());
                let meta = std::fs::metadata(&real).map_err(|_| {
                    Kind::IsaScanFailed.because(format!(
                        "--check-isa: '{}' could not be stat'd before disassembly",
                        m.path
                    ))
                })?;
                found = Target::new(&real, &meta);
                &found
            }
        };
        check_scan_target(&m.path, t, "before")?;
        let c = sc.scan(&m.path, t)?;
        m.isa_tool = Some(tool.into());
        if c.lines == 0 {
            if forbid {
                return Err(Kind::IsaScanFailed.because(format!(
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
            return Err(Kind::IsaForbidden.because(format!(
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
    sc: &mut ScanCache,
    env: &Env,
    notes: &mut Vec<String>,
) -> Result<(), Failure> {
    let bin = m.path.clone();
    let tool = sc.tool.name();
    let libs = match ldd::resolve_deps(&t.path, &m.needed_libs, env) {
        Ok(d) => d,
        Err(why) if forbid => {
            return Err(Kind::IsaScanFailed.because(format!(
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
            return Err(Kind::IsaScanFailed.because(format!("--forbid-avx512: {refusal}")));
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
                return Err(Kind::IsaForbidden.because(format!(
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

/// The file to confirm before a launch, and the name to show for it. A binary that is already noted
/// as unverified has nothing left to protect.
pub fn recheck_target<'a>(
    mode: Mode,
    meta: Option<&'a BinaryMeta>,
    target: Option<&'a Target>,
) -> Option<(&'a Target, &'a str)> {
    let t = target.filter(|_| mode != Mode::Off)?;
    let unverified = |n: &String| n.starts_with("unverified:");
    match meta {
        Some(m) if m.isa_note.as_ref().is_some_and(unverified) => None,
        Some(m) => Some((t, &m.path)),
        None => Some((t, &t.path)),
    }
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
    let fail =
        |why: String| Err(Kind::IsaScanFailed.because(format!("--check-isa: '{shown}' {why}")));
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
        let mut s = Scanner::new();
        s.feed(text.as_bytes());
        s.finish()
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
