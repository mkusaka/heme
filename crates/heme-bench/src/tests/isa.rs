//! Program resolution, instruction set scanning, and the checks that a binary was not swapped.
use super::*;
use crate::binary::{inspect_command, is_executable, resolve, resolve_exec, resolve_exec_with};
use crate::isa::{
    Counts, Env, Mode, Objdump, Scanner, apply, check_identity, check_scan_target, push_digit,
    recheck, recheck_target, safe_operand,
};
use crate::shell::{plain_program, program_of};

const BAD_CMDS: &[&str] = &[
    "/bin/true &>/dev/null ./other",
    "mytool &>/dev/null",
    "mytool &",
    "mytool || other",
    "mytool >&2",
    "mytool <&0",
    "mytool <>out",
    "mytool >|out",
    "mytool <<EOF",
    "mytool <<<hi",
    "mytool >(other)",
    "mytool 1>>out",
    "mytool 2>>out",
    "mytool 3>out",
    "mytool >>>out",
    "mytool>",
    "mytool >",
    "mytool >   ",
    "mytool > >out",
    "mytool > 'out'",
    "mytool > \"out\"",
    "mytool \"a$b\"",
    "mytool \"a`b\"",
    "mytool \"a\\\\b\"",
    "mytool 'a\nb'",
    "mytool 'a\rb'",
    "mytool \nother",
    "mytool \rother",
    "mytool \\arg",
    "mytool $HOME",
    "mytool `other`",
    "mytool *",
    "mytool ?",
    "mytool [a]",
    "mytool ~",
    "mytool #comment",
    "mytool 'unterminated",
    "mytool \"unterminated",
    "\"mytool\" arg",
    "s'h' -c x",
    "'sh' -c ./other",
    "\"bash\" -c ./other",
    "=ls",
    "./a=b",
    "sh -c ./other",
    "/bin/sh -c ./other",
    "bash -c ./other",
    "dash -c ./other",
    "zsh -c ./other",
    "ksh -c ./other",
    "ash -c ./other",
    "fish -c ./other",
    "csh -c ./other",
    "tcsh -c ./other",
    "mksh -c ./other",
    "pdksh -c ./other",
    "yash -c ./other",
    "oksh -c ./other",
    "busybox sh",
    "toybox sh",
    "cmd.exe /c x",
    "pwsh -c x",
    "powershell.exe -c x",
    "eval ./other",
    "command ./other",
    "builtin echo hi",
    "nohup ./other",
    "nice ./other",
    "ionice ./other",
    "timeout 1 ./other",
    "stdbuf -o0 ./other",
    "taskset -c 0 ./other",
    "numactl --localalloc ./other",
    "setsid ./other",
    "strace ./other",
    "ltrace ./other",
    "xargs ./other",
    "sudo ./other",
    "su -c x",
    "doas ./other",
    "chroot / x",
    "source ./other",
    ". ./other",
    "then",
    "do",
    "typeset x=1",
    "declare x=1",
    "local x=1",
    "alias a=b",
    "unalias a",
    "pushd .",
    "popd",
    "set -e",
    "shopt -s nullglob",
    "trap x EXIT",
    "! ./other",
];

const BARE_BUILTINS: &[&str] = &[
    "echo hi",
    "printf hello",
    "true",
    "false",
    "pwd",
    "test 1",
    "[ 1 ]",
    ":",
    ": arg",
    "kill -0 1",
    "read x",
    "wait",
    "umask",
    "ulimit",
    "getopts a x",
    "hash",
    "jobs",
    "fg",
    "bg",
    "disown",
    "times",
    "type ls",
    "which ls",
    "print hi",
    "let x",
    "fc -l",
    "history",
    "help",
    "enable",
    "mapfile",
    "readarray",
    "compgen",
    "complete",
    "compopt",
    "bind",
    "caller",
    "dirs",
    "logout",
    "suspend",
    "emulate",
    "autoload",
    "unfunction",
    "rehash",
    "whence ls",
    "limit",
    "unlimit",
    "sched",
    "vared x",
    "zmodload",
    "noglob mytool",
    "nocorrect mytool",
    "repeat 1 mytool",
    "foreach x",
    "break",
    "continue",
    "exit 0",
    "return 0",
    "shift",
    "chdir .",
];

const CMD_BUILTINS: &[&str] = &[
    "cls",
    "DIR",
    "copy a b",
    "del a",
    "erase a",
    "move a b",
    "ren a b",
    "rename a b",
    "md d",
    "mkdir d",
    "rd d",
    "rmdir d",
    "ver",
    "vol",
    "PATH",
    "prompt",
    "title t",
    "color 07",
    "assoc",
    "ftype",
    "mklink a b",
    "call f",
    "goto end",
    "start x",
    "pause",
    "rem hi",
    "setlocal",
    "endlocal",
    "verify",
    "DATE",
    "TIME",
    "chdir .",
    "pushd .",
    "popd",
    "ECHO hi",
    "TYPE f",
];

/// The canonical file a single program word names.
fn program_path(word: &str, cwd: Option<&str>, path_env: &str) -> Option<String> {
    let found = resolve(&spec(word, &[word]), None, cwd, path_env).unwrap();
    found.map(|f| f.1)
}

fn scan(
    m: &mut [Option<BinaryMeta>],
    t: &[Option<Target>],
    mode: Mode,
    path: &str,
) -> Result<Vec<String>, Failure> {
    let env = Env {
        path,
        cwd: None,
        child: None,
    };
    apply(m, t, mode, true, &env)
}

fn scan_failed(r: Result<Vec<String>, Failure>) -> String {
    let e = r.unwrap_err();
    assert_eq!(e.kind, Kind::IsaScanFailed, "{}", e.message);
    e.message
}

fn image(format: &str, arch: &str) -> Vec<Option<BinaryMeta>> {
    vec![Some(BinaryMeta {
        path: "no-such-file".into(),
        format: format.into(),
        arch: arch.into(),
        file_bytes: 100,
        linkage: "static".into(),
        ..Default::default()
    })]
}

fn note(m: &[Option<BinaryMeta>]) -> &str {
    m[0].as_ref().unwrap().isa_note.as_deref().unwrap_or("")
}

#[test]
fn isa_scanner_counts_zmm_and_ymm_instructions_in_constant_space_across_1_byte_chunks() {
    let text = b"/tmp/a: file format elf64-x86-64\nDisassembly of section .text:\n0000000000001000 <foo%zmm0>:\n   1000:\tendbr64\n   1004:\tvpaddd %zmm0,%zmm1,%zmm2\n   100a:\tvmovdqu (%ZMM31){%k1},%YMM31 # comment %zmm9 %ymm8\n   1010:\tlea 0x0(%rip),%rax # 2000 <%zmm7>\n   1017:\tmov foo%zmm0,%rax\n   101e:\tvxorps %ymm0,%ymm0,%ymm0\n   1024:\tcallq 0x2000 <%zmm0>\n   1029:\tcallq 0x2000 <foo::bar<int, %zmm3>>\n   102e:\tcallq 0x2000 <foo::%ymm5>\n   1033:\tnop %zmm32,%ymm32\n   1038:\tnop %zmm999,%ymm100";
    let mut s = Scanner::new();
    text.chunks(1).for_each(|c| s.feed(c));
    let want = Counts {
        lines: 11,
        zmm: 2,
        ymm: 2,
    };
    assert_eq!(s.finish(), want);

    for (path, want) in [
        ("-flag", "./-flag"),
        ("@resp", "./@resp"),
        ("plain", "plain"),
        ("/tmp/@resp", "/tmp/@resp"),
    ] {
        assert_eq!(safe_operand(path), want);
    }
    render::binary_cells_name_the_isa_finding();

    let mut m = [image("Mach-O 64", "aarch64"), image("ELF64", "riscv64")].concat();
    assert!(scan(&mut m, &[], Mode::Forbid, "").unwrap().is_empty());
    for m in m.iter().flatten() {
        assert_eq!(m.isa_note.as_deref(), Some("not x86-64"));
        assert_eq!(m.zmm_insns, None);
    }

    // What cannot be verified is refused, or noted when the check is advisory.
    for mut m in [
        vec![None],
        image("script", "noarch"),
        image("large-file", "unknown"),
        image("ELF64", "unknown"),
    ] {
        scan_failed(scan(&mut m, &[], Mode::Forbid, ""));
        let notes = scan(&mut m, &[], Mode::Check, "").unwrap();
        assert!(notes.len() == 1 && (m[0].is_none() || note(&m).contains("unverified")));
        assert!(m[0].is_some() || notes[0].contains("unverified"));
    }
    scan_failed(scan(&mut image("ELF64", "x86_64"), &[], Mode::Check, ""));

    let d = Dir::new();
    let (d1, d2) = (d.dir("d1"), d.dir("d2"));
    d.mode("d1/llvm-objdump", "#!/bin/sh\nexit 0\n", 0o644);
    d.mode("d2/objdump", "#!/bin/sh\nexit 0\n", 0o755);
    assert!(!Objdump::find(&format!("{d1}:{d2}")).unwrap().llvm);
}

#[test]
fn resolve_unix_exec_path_finds_executable_in_path_skips_non_exec_and_preserves_slash_paths() {
    let d = Dir::new();
    let (noexec, subdir, exec) = (d.dir("noexec"), d.dir("subdir"), d.dir("exec"));
    d.dir("subdir/tool");
    d.mode("noexec/tool", "#!/bin/sh\n", 0o644);
    let tool = d.mode("exec/tool", "#!/bin/sh\n", 0o755);
    let path = format!(":{noexec}:{subdir}:{exec}");
    for (prog, path, want) in [
        ("tool", path.as_str(), tool.as_str()),
        ("tool", &noexec, "tool"),
        ("missing_tool", &path, "missing_tool"),
        ("tool", "", "tool"),
        ("./tool", &path, "./tool"),
        ("/abs/tool", &path, "/abs/tool"),
    ] {
        assert_eq!(resolve_exec(prog, path).as_deref(), Ok(want));
    }
}

#[test]
fn resolve_unix_exec_path_absolutizes_relative_path_fallback_and_propagates_unresolvable_cwd() {
    let d = Dir::new();
    let bin = d.dir("bin");
    let tool = real(&d.mode("bin/tool", "#!/bin/sh\n", 0o755));
    let (cwd, abs_bin) = (real("."), real(&bin));
    let up = "../".repeat(cwd.split('/').filter(|s| !s.is_empty()).count());
    let rel = format!("{up}{}", &abs_bin[1..]);
    assert_eq!(resolve_exec("tool", &rel).as_deref(), Ok(tool.as_str()));

    // A match without a canonical spelling is joined to our directory, so it cannot change
    // meaning under --cwd.
    let denied = || std::io::Error::from_raw_os_error(libc::EACCES);
    let no_tool = |p: &str| match p {
        p if p.ends_with("/tool") => Err(denied()),
        p => Ok(real(p)),
    };
    let want = format!("{cwd}/{rel}/tool");
    assert_eq!(
        resolve_exec_with("tool", &rel, &no_tool).as_deref(),
        Ok(want.as_str())
    );
    assert!(is_executable(&want));

    // Without even a directory the error is reported; absolute entries do not need one.
    let nothing = |_: &str| Err(denied());
    let e = resolve_exec_with("tool", &rel, &nothing).unwrap_err();
    assert_eq!(e, crate::binary::os_text(&denied()));
    let abs = resolve_exec_with("tool", &abs_bin, &nothing);
    assert_eq!(abs.as_deref(), Ok(tool.as_str()));
    let slash = resolve_exec_with("./tool", &rel, &nothing);
    assert_eq!(slash.as_deref(), Ok("./tool"));
}

#[test]
fn r3_path_exec_alignment_empty_disasm_ingest_rounds_target_identity_and_direct_call_guards() {
    use crate::ingest::{parse, record_mux};
    for (index, digit, want) in [
        (0, 10, 255),
        (19, 255, 255),
        (20, 0, 255),
        (19, 9, 199),
        (3, 1, 31),
    ] {
        assert_eq!(push_digit(index, digit), want);
    }
    render::decimals_are_clamped();

    let line = |hw_time_enabled, hw_time_running| IngestLine {
        name: "a".into(),
        wall_ns: Some(10),
        hw_time_enabled,
        hw_time_running,
        ..Default::default()
    };
    let mut pct = Some(100.0);
    for (l, strict, ok, want) in [
        (line(None, None), true, true, 100.0),
        (line(Some(100), None), false, true, 100.0),
        (line(Some(100), None), true, false, 100.0),
        (line(Some(0), Some(0)), false, true, 0.0),
        (line(Some(0), Some(0)), true, false, 0.0),
    ] {
        assert_eq!(record_mux(&l, "x", 1, strict, &mut pct).is_ok(), ok);
        assert_eq!(pct, Some(want));
    }
    stats::strict_mux_is_recorded();

    let row = |n: &str, rest: &str| format!("{{\"name\":\"{n}\",\"wall_ns\":100{rest}}}\n");
    let ingest = |rows: &[(&str, &str)]| {
        let text: String = rows.iter().map(|(n, r)| row(n, r)).collect();
        parse(&text, "f", false, &[]).map(|_| ())
    };
    let (r0, r1) = (",\"round\":0", ",\"round\":1");
    #[rustfmt::skip]
    assert!(ingest(&[("a", ",\"round\":1,\"seq\":2"), ("a", ",\"round\":0,\"seq\":0"), ("b", ",\"round\":0,\"seq\":1"), ("b", ",\"round\":1,\"seq\":3")]).is_ok());
    let zero = ",\"round\":0,\"seq\":0";
    for (rows, why) in [
        (&[("a", r0), ("a", r1), ("b", r0)][..], "expected 2"),
        (
            &[("a", r0), ("a", r0), ("b", r0), ("b", r1)],
            "duplicate round",
        ),
        (
            &[("a", zero), ("a", zero), ("b", zero), ("b", zero)],
            "duplicate round",
        ),
        (&[("a", r0), ("b", r1)], "round mismatch"),
        (&[("a", r0), ("b", "")], "mix"),
        (&[("a", ""), ("a", ""), ("b", "")], ""),
    ] {
        assert!(ingest(rows).unwrap_err().contains(why), "{why}");
    }

    let d = Dir::new();
    let (p1, p2) = (d.dir("p1"), d.dir("p2"));
    d.mode("p1/mytool", "#!/bin/sh\necho bad\n", 0o644);
    let good = d.mode("p2/mytool", "#!/bin/sh\necho ok\n", 0o755);
    let path = format!("{p1}:{p2}");
    assert_eq!(program_path("mytool", None, &path), Some(real(&good)));
    assert_eq!(program_path("mytool", None, &p1), None);
    // A direct launch that was not found does not search PATH again.
    let bare = spec("mytool", &["mytool"]);
    assert_eq!(
        inspect_command(&bare, Some("mytool"), None, &path),
        Ok(None)
    );

    // An x86-64 header without code, and a disassembler that prints nothing.
    let mut elf = vec![0u8; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    elf[18] = 62;
    let mock = d.dir("mock");
    d.mode("mock/objdump", "#!/bin/sh\nexit 0\n", 0o755);
    let mut cmd = spec("", &[]);
    cmd.bin = Some(d.file("empty.elf", &elf));
    let (meta, t) = inspect_command(&cmd, None, None, "").unwrap().unwrap();
    assert_eq!(
        (meta.format.as_str(), meta.arch.as_str()),
        ("ELF64", "x86_64")
    );
    let fresh = || vec![Some(meta.clone())];
    let targets = [Some(t.clone())];
    let m = scan_failed(scan(&mut fresh(), &targets, Mode::Forbid, &mock));
    assert!(m.contains("no disassembled instructions"));
    let mut m = fresh();
    let notes = scan(&mut m, &targets, Mode::Check, &mock).unwrap();
    assert!(notes.len() == 1 && notes[0].contains("unverified"));
    assert_eq!(note(&m), "unverified: no instructions disassembled");
    let got = m[0].as_ref().unwrap();
    assert!(got.zmm_insns.is_none() && got.disasm_lines.is_none());
    let stale = [Some(Target { len: 999, ..t })];
    let m = scan_failed(scan(&mut fresh(), &stale, Mode::Check, &mock));
    assert!(m.contains("changed"));

    let solo = d.file(
        "fail1.jsonl",
        "{\"name\":\"solo\",\"wall_ns\":1000,\"exit_code\":1}\n",
    );
    assert_eq!(exec(&["--ingest-jsonl", &solo]), 1);
    assert_eq!(exec(&["--ingest-jsonl", &solo, "--ignore-failure"]), 0);
    let two = d.file("fail2.jsonl", "{\"name\":\"a\",\"wall_ns\":1000,\"exit_code\":0}\n{\"name\":\"b\",\"wall_ns\":1000,\"exit_code\":2}\n");
    assert_eq!(exec(&["--ingest-jsonl", &two, "--no-verify"]), 1);
    #[rustfmt::skip]
    assert_eq!(exec(&["--ingest-jsonl", &two, "--no-verify", "--ignore-failure"]), 0);
}

fn recheck_failed(r: Result<(), Failure>) -> String {
    let e = r.unwrap_err();
    assert_eq!(e.kind, Kind::IsaScanFailed, "{}", e.message);
    e.message
}

#[test]
fn r4_cwd_resolution_shell_path_and_dynamic_guard_and_post_prepare_recheck() {
    use crate::ingest::{Group, check_rounds};
    let group = |name: &str, rounds: [u64; 2]| Group {
        name: name.into(),
        samples: rounds.map(|r| sample(r, 100, 0, 0, 0)).to_vec(),
        exit: 0,
        stdout_bytes: None,
        digest: None,
        all_digests: false,
        conflict: String::new(),
        bytes: None,
        coded_bytes: None,
    };
    let e = check_rounds(&[group("a", [2, 1]), group("b", [1, 2])], "direct.jsonl");
    assert!(e.unwrap_err().contains("unsorted round"));

    // The child's PATH as a shell run looks it up.
    let child_path = |env: &[&str]| suite::child_path(&words(env), "/fb").to_string();
    assert_eq!(child_path(&["FOO=1", "PATH=/alt"]), "/alt");
    assert_eq!(child_path(&["PATH="]), "");
    assert_eq!(child_path(&["Path=/ignored"]), "/fb");

    for plain in ["mytool", "mytool --flag 'a | b' > out"] {
        assert_eq!(plain_program(plain), Some("mytool"));
    }
    for dynamic in [
        "mytool 2>&1",
        "'mytool' arg",
        "PATH=/alt mytool",
        "FOO=1 mytool",
        "env PATH=/alt mytool",
        "/usr/bin/env mytool",
        "time mytool",
        "exec mytool",
        "$CMD arg",
        "\"$CMD\" arg",
        "~/tool",
        "./tool*",
        "(mytool)",
        "{ mytool; }",
        "mytool | other",
        "mytool && other",
        "mytool; other",
        "mytool $(other)",
        "mytool \"$(other)\"",
        "mytool <(other)",
        "<in mytool",
        "2>&1 mytool",
        "# comment",
        "",
    ] {
        assert_eq!(plain_program(dynamic), None, "{dynamic}");
    }
    let (dynamic, plain) = (shell_spec("PATH=/alt mytool"), shell_spec("mytool -v"));
    assert_eq!(program_of(&dynamic.argv), None);
    assert_eq!(program_of(&plain.argv), Some("mytool"));
    assert_eq!(program_of(&words(&["cmd.exe", "-c", "%CMD%"])), None);

    let d = Dir::new();
    let miss = d.dir("sub_miss");
    let noexec = d.dir("sub_noexec");
    let ok = d.dir("sub_ok");
    let alt = d.dir("alt");
    let parent = d.mode("tool", "#!/bin/sh\necho parent\n", 0o755);
    d.mode("sub_noexec/tool", "#!/bin/sh\necho noexec\n", 0o644);
    let ok_tool = d.mode("sub_ok/tool", "#!/bin/sh\necho ok\n", 0o755);
    let alt_tool = d.mode("alt/mytool", "#!/bin/sh\necho alt\n", 0o755);
    let ok_mytool = d.mode("sub_ok/mytool", "#!/bin/sh\necho ok_mytool\n", 0o755);

    // A relative program belongs to --cwd and never falls back to our own directory.
    let rel = spec("./tool", &["./tool"]);
    let found = |cwd: &str| {
        let f = resolve(&rel, Some("./tool"), Some(cwd), "").unwrap();
        f.map(|f| f.1)
    };
    assert_eq!(found(d.root()), Some(real(&parent)));
    assert_eq!(found(&ok), Some(real(&ok_tool)));
    for sub in [&miss, &noexec] {
        assert_eq!(found(sub), None);
        assert_eq!(program_path("./tool", Some(sub), ""), None);
        let w = ["--cwd", sub, "-w", "0", "-r", "1", "./tool"];
        assert_eq!(exec(&[&w[..], &["--forbid-avx512"]].concat()), 2);
        assert_eq!(exec(&w), 1);
    }

    // For a shell, relative and empty PATH entries also belong to --cwd.
    let scanned = |c: &Command, cwd: Option<&str>, path: &str| {
        let f = inspect_command(c, None, cwd, path).unwrap();
        f.map(|f| f.1)
    };
    let path_of = |t: Option<Target>| t.map(|t| t.path);
    assert_eq!(
        path_of(scanned(&plain, Some(d.root()), "alt")),
        Some(real(&alt_tool))
    );
    assert_eq!(
        path_of(scanned(&plain, Some(&ok), &format!(":{alt}"))),
        Some(real(&ok_mytool))
    );
    assert_eq!(scanned(&plain, Some(d.root()), ""), None);
    assert_eq!(scanned(&dynamic, Some(d.root()), &alt), None);

    let t = scanned(&plain, None, &alt).unwrap();
    let check = |path: &str| recheck(&plain, &t, "mytool", None, None, path);
    check(&alt).unwrap();
    recheck_failed(check(&format!("{ok}:{alt}")));
    d.mode("alt/mytool", "#!/bin/sh\necho replaced-binary\n", 0o755);
    assert!(recheck_failed(check(&alt)).contains("before execution"));
    std::fs::remove_file(&alt_tool).unwrap();
    assert!(recheck_failed(check(&alt)).contains("before execution"));
}

#[test]
fn r5_strict_shell_allowlist_effective_x_ok_direct_symlink_recheck_and_cleanup_only_recheck() {
    for (cmd, want) in [
        ("mytool --flag=val > redir.out", "mytool"),
        ("mytool --flag=val >redir.out", "mytool"),
        ("mytool 1> out 2> err < in", "mytool"),
        ("mytool >> log.txt", "mytool"),
        ("mytool \"a | b\" 'c$d'", "mytool"),
        ("mytool ''", "mytool"),
        ("  ./tool --k=v  ", "./tool"),
    ] {
        assert_eq!(plain_program(cmd), Some(want), "{cmd}");
    }
    for cmd in BAD_CMDS {
        assert_eq!(plain_program(cmd), None, "{cmd}");
    }
    assert_eq!(
        program_of(&words(&["cmd.exe", "-c", "mytool 'a | b'"])),
        None
    );

    // A recheck needs a mode and a scanned file, but no --prepare.
    let t = target("/bin/sh");
    assert!(recheck_target(Mode::Off, None, Some(&t)).is_none());
    assert!(recheck_target(Mode::Check, None, None).is_none());
    assert!(recheck_target(Mode::Check, None, Some(&t)).is_some());
    assert!(recheck_target(Mode::Forbid, None, Some(&t)).is_some());

    let d = Dir::new();
    let (d641, d755, d700, sub) = (d.dir("d641"), d.dir("d755"), d.dir("d700"), d.dir("sub"));
    let text = "#!/bin/sh\nexit 0\n";
    // Executable for others only, which does not help its owner.
    let f641 = d.mode("d641/mytool", text, 0o641);
    let f755 = d.mode("d755/mytool", text, 0o755);
    let f700 = d.mode("d700/mytool", text, 0o700);
    let clean = d.mode("clean", "#!/bin/sh\necho clean\n", 0o755);
    let repl = d.mode("repl", "#!/bin/sh\necho repl\n", 0o755);
    assert!(is_executable(&f700) && is_executable(&f755) && !is_executable(&d755));
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        assert!(!is_executable(&f641));
        let path = format!("{d641}:{d755}");
        assert_eq!(resolve_exec("mytool", &path).as_ref(), Ok(&f755));
        assert_eq!(program_path("mytool", None, &path), Some(real(&f755)));
    }

    // Retargeting a symlink under --cwd, and shadowing a bare name on PATH, are both noticed.
    let link = d.link(&clean, "sub/tool");
    let cmd = spec("./tool", &["./tool"]);
    let exec = Some("./tool");
    let (_, t) = inspect_command(&cmd, exec, Some(&sub), "")
        .unwrap()
        .unwrap();
    let check = || recheck(&cmd, &t, "./tool", exec, Some(&sub), "");
    check().unwrap();
    std::fs::remove_file(&link).unwrap();
    d.link(&repl, "sub/tool");
    recheck_failed(check());

    let cmd = spec("mytool", &["mytool"]);
    let exec = Some(f755.as_str());
    let (_, t) = inspect_command(&cmd, exec, None, &d755).unwrap().unwrap();
    let path = format!("{d700}:{d755}");
    recheck_failed(recheck(&cmd, &t, "mytool", exec, None, &path));
}

#[test]
fn r6_shell_bare_builtins_resolved_symlink_target_and_unchanged_oversized_advisory_binary() {
    for cmd in BARE_BUILTINS {
        assert_eq!(plain_program(cmd), None, "{cmd}");
    }
    assert!(crate::shell::BUILTINS.contains(&"[") && crate::shell::BUILTINS.contains(&":"));
    // A path names the external program, even if a builtin has the same name.
    for (cmd, want) in [
        ("/usr/bin/printf hello", "/usr/bin/printf"),
        ("/usr/bin/true", "/usr/bin/true"),
        ("/bin/echo hi", "/bin/echo"),
        ("./true", "./true"),
    ] {
        assert_eq!(plain_program(cmd), Some(want));
    }
    for cmd in CMD_BUILTINS {
        assert_eq!(program_of(&words(&["cmd.exe", "-c", cmd])), None, "{cmd}");
    }
    assert_eq!(
        program_of(&words(&["cmd.exe", "-c", "C:/bin/mytool"])),
        Some("C:/bin/mytool")
    );

    // What is already noted as unverified is not checked again.
    let t = target("/bin/sh");
    let noted = |text: &str| BinaryMeta {
        isa_note: Some(text.into()),
        ..Default::default()
    };
    for text in [
        "unverified: > 256 MiB",
        "unverified: script",
        "unverified: unknown format/arch",
        "unverified: no instructions disassembled",
        "unverified: binary changed before execution",
    ] {
        assert!(recheck_target(Mode::Check, Some(&noted(text)), Some(&t)).is_none());
    }
    assert!(recheck_target(Mode::Forbid, Some(&noted("not x86-64")), Some(&t)).is_some());

    let d = Dir::new();
    let bin = d.dir("bin");
    let found = |c: &Command, path: &str| resolve(c, None, None, path).unwrap().is_some();
    if is_executable("/usr/bin/printf") {
        assert!(found(&shell_spec("/usr/bin/printf hello"), ""));
    }
    // A symlink to a shell or to env is judged by what it points to.
    let link = d.link("/bin/sh", "bin/mytool");
    let mut bare = shell_spec("mytool -c true");
    assert!(!found(&bare, &bin));
    assert!(!found(&shell_spec(&format!("{link} -c true")), ""));
    bare.bin = Some("/usr/bin/true".into());
    assert!(found(&bare, &bin));
    if is_executable("/usr/bin/env") {
        d.link("/usr/bin/env", "bin/envtool");
        assert!(!found(&shell_spec("envtool /usr/bin/true"), &bin));
    }

    let path = format!("PATH={bin}");
    let sh = ["--shell", "/bin/sh", "-w", "0", "-r", "1"];
    let run = |rest: &[&str]| exec(&[&sh[..], rest].concat());
    assert_eq!(run(&["--forbid-avx512", "printf hello"]), 2);
    assert_eq!(run(&["--forbid-avx512", ":"]), 2);
    assert_eq!(
        run(&["--env", &path, "--forbid-avx512", "mytool -c true"]),
        2
    );
    let js = d.at("sym.json");
    #[rustfmt::skip]
    assert_eq!(run(&["--env", &path, "--check-isa", "--json", &js, "mytool -c true"]), 0);
    let r = report(&js);
    assert!(r.results[0].binary.is_none());
    assert!(r.notes.iter().any(|n| n.contains("unverified")));

    // Pointing the symlink at a shell after the scan is refused.
    let clean = d.mode("clean", "#!/bin/sh\nexit 0\n", 0o755);
    let link = d.link(&clean, "bin/relink");
    let cmd = shell_spec("relink");
    let (_, t) = inspect_command(&cmd, None, None, &bin).unwrap().unwrap();
    let check = || recheck(&cmd, &t, "relink", None, None, &bin);
    check().unwrap();
    std::fs::remove_file(&link).unwrap();
    d.link("/bin/sh", "bin/relink");
    recheck_failed(check());

    // A sparse file over the 256 MiB limit stays unverified without looking modified.
    let big = d.file("big.bin", "");
    let f = std::fs::File::options().write(true).open(&big).unwrap();
    f.set_len(283_115_520).unwrap();
    drop(f);
    let t = target(&real(&big));
    assert_eq!(t.unchanged(), Some(true));
    let shrunk = Target {
        len: 16,
        ..t.clone()
    };
    assert_eq!(shrunk.unchanged(), Some(false));
    check_identity("big.bin", &t, "before execution").unwrap();
    recheck_failed(check_scan_target("big.bin", &t, "before"));
    let js = d.at("big.json");
    #[rustfmt::skip]
    assert_eq!(exec(&["--bin", &big, "--check-isa", "-w", "0", "-r", "2", "--json", &js, "/usr/bin/true"]), 0);
    let text = read(&js);
    assert!(!text.contains("changed before execution") && !text.contains("zmm_insns"));
    let r = report(&js);
    let b = r.results[0].binary.as_ref().unwrap();
    assert_eq!(b.isa_note.as_deref(), Some("unverified: > 256 MiB"));
    assert!(b.zmm_insns.is_none() && b.ymm_insns.is_none() && b.disasm_lines.is_none());
    #[rustfmt::skip]
    assert_eq!(exec(&["--bin", &big, "--forbid-avx512", "-w", "0", "-r", "1", "/usr/bin/true"]), 2);
}
