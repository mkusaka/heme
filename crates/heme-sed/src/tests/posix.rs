//! `--posix` and `POSIXLY_CORRECT`.
use super::*;

#[track_caller]
fn pt_assert_rejected(words: &[&str], stdin: &str, needle: &str) {
    let (code, out, err) = exec_in_fs(words, stdin);
    assert_eq!((code, &out[..]), (2, ""), "{words:?}");
    assert!(err.starts_with("hsed: ") && err.contains(needle), "{err}");
}

#[test]
fn posix_and_posixly_correct_reject_q_t_r_w_f_and_z_with_exit_2() {
    {
        let _world = world::enter();
        let cases = [
            ("Q", "unknown command: `Q'"),
            ("Q 5", "unknown command: `Q'"),
            ("1,2Q", "unknown command: `Q'"),
            ("T", "unknown command: `T'"),
            ("T done\n:done", "unknown command: `T'"),
            ("R /in.txt", "unknown command: `R'"),
            ("R", "unknown command: `R'"),
            ("W /out.txt", "unknown command: `W'"),
            ("W", "unknown command: `W'"),
            ("2W /out.txt", "unknown command: `W'"),
            ("1!W /out.txt", "unknown command: `W'"),
            ("{W /out.txt\n}", "unknown command: `W'"),
            ("F", "unknown command: `F'"),
            ("z", "unknown command: `z'"),
        ];
        for row in cases {
            let (script, needle) = row;
            pt_assert_rejected(&["--posix", script], "", needle);
        }

        // Script loaded via `-f` goes through the same parser guard.
        write_text("/script.sed", "2W /out.txt\n");
        pt_assert_rejected(
            &["--posix", "-f", "/script.sed"],
            "",
            "unknown command: `W'",
        );
        assert!(!exists("/out.txt"));

        // `POSIXLY_CORRECT` enables the same `--posix` command check.
        world::with(|w| w.posix = true);
        let env_cases = [
            ("Q", "unknown command: `Q'"),
            ("T", "unknown command: `T'"),
            ("R /in.txt", "unknown command: `R'"),
            ("W /out.txt", "unknown command: `W'"),
            ("F", "unknown command: `F'"),
            ("z", "unknown command: `z'"),
        ];
        for row in env_cases {
            let (script, needle) = row;
            pt_assert_rejected(&[script], "", needle);
        }
    }
}

#[test]
fn posix_rejects_w_before_opening_creating_or_truncating_output_files() {
    {
        let _world = world::enter();
        let orig = "keep-exact\nbytes";
        write_text("/out.txt", orig);
        write_text("/ok.txt", "ok-before\n");
        write_text("/in.txt", "one\ntwo\n");

        // Raw non-UTF-8 bytes are also preserved untouched.
        let raw_orig = b"\xde\xad\0\xbe\xef";
        {
            write_text("/bin.out", raw_orig);
        }

        // `2W` on empty and non-empty stdin neither truncates existing files nor creates new ones.
        pt_assert_rejected(&["--posix", "2W /out.txt"], "", "unknown command: `W'");
        pt_assert_rejected(
            &["--posix", "2W /out.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );
        pt_assert_rejected(&["--posix", "2W /bin.out"], "", "unknown command: `W'");
        pt_assert_rejected(&["--posix", "2W /new.txt"], "", "unknown command: `W'");

        // Verify with `Stdio.Null` as well.
        assert_eq!(exec_code(&["--posix", "2W /out.txt"]), 2);

        // Earlier valid `w` / `s///w` followed by `2W` (separated by newline or `-e`, since POSIX
        // `sed` treats `;` as part of `w`'s filename) must fail before opening any output target.
        pt_assert_rejected(
            &["--posix", "w /out.txt\n2W /out.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );
        pt_assert_rejected(
            &["--posix", "-e", "w /out.txt", "-e", "2W /out.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );
        pt_assert_rejected(
            &["--posix", "-e", "w /ok.txt", "-e", "2W /bad.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );
        pt_assert_rejected(
            &["--posix", "-e", "w /ok_new.txt", "-e", "2W /bad.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );
        pt_assert_rejected(
            &["--posix", "s/a/b/w /out.txt\n2W /out.txt"],
            "a\nb\n",
            "unknown command: `W'",
        );

        // In-place mode also rejects `W` during parsing before opening `/out.txt` or editing `/in.txt`.
        pt_assert_rejected(
            &["--posix", "-i", "2W /out.txt", "/in.txt"],
            "",
            "unknown command: `W'",
        );

        // `POSIXLY_CORRECT` without `--posix` preserves existing files and skips creating new ones.
        world::with(|w| w.posix = true);
        pt_assert_rejected(&["2W /out.txt"], "", "unknown command: `W'");
        pt_assert_rejected(&["2W /env_new.txt"], "", "unknown command: `W'");

        assert_eq!(read_text("/out.txt"), orig);
        assert_eq!(read_text("/ok.txt"), "ok-before\n");
        assert_eq!(read_text("/in.txt"), "one\ntwo\n");
        assert_eq!(
            std::fs::read(world::path("/bin.out".as_ref())).unwrap(),
            raw_orig
        );
        assert!(!exists("/new.txt"));
        assert!(!exists("/bad.txt"));
        assert!(!exists("/ok_new.txt"));
        assert!(!exists("/env_new.txt"));
    }
}

#[test]
fn gnu_commands_still_work_without_posix_and_posix_lowercase_commands_stay_accepted() {
    {
        let _world = world::enter();
        write_text("/r.txt", "r1\nr2\n");
        write_text("/f.txt", "hi\n");

        // Default (GNU) mode keeps Q, T, R, W, F, and z working.
        let (cw, ow, ew) = exec_in_fs(&["-n", "N;W /first.txt"], "L1\nL2\n");
        assert!(cw == 0 && ow.is_empty() && ew.is_empty() && read_text("/first.txt") == "L1\n");

        let (cq, oq, eq) = exec_in_fs(&["Q 3"], "hi\n");
        assert!(cq == 3 && oq.is_empty() && eq.is_empty());

        let (ct, ot, et) = exec_in_fs(&["s/x/y/;T end;s/a/A/;:end"], "a\n");
        assert!(ct == 0 && ot == "a\n" && et.is_empty());

        let (cr, or_, er) = exec_in_fs(&["R /r.txt"], "a\nb\n");
        assert!(cr == 0 && or_ == "a\nr1\nb\nr2\n" && er.is_empty());

        let (cf, of, ef) = exec_in_fs(&["F", "/f.txt"], "");
        assert!(cf == 0 && of == "/f.txt\nhi\n" && ef.is_empty());

        let (cz, oz, ez) = exec_in_fs(&["z"], "hi\n");
        assert!(cz == 0 && oz == "\n" && ez.is_empty());

        // `--posix` keeps standard lowercase q, t, r, w, and s working.
        let (pq, poq, peq) = exec_in_fs(&["--posix", "1q"], "a\nb\n");
        assert!(pq == 0 && poq == "a\n" && peq.is_empty());

        let (pt_, pot, pet) = exec_in_fs(&["--posix", "s/a/b/;t done;s/b/c/;:done"], "a\n");
        assert!(pt_ == 0 && pot == "b\n" && pet.is_empty());

        let (pr, por, per) = exec_in_fs(&["--posix", "r /r.txt"], "a\n");
        assert!(pr == 0 && por == "a\nr1\nr2\n" && per.is_empty());

        let (pw, pow, pew) = exec_in_fs(&["--posix", "-n", "w /pw.txt"], "a\nb\n");
        assert!(pw == 0 && pow.is_empty() && pew.is_empty() && read_text("/pw.txt") == "a\nb\n");

        let (ps, pos, pes) = exec_in_fs(&["--posix", "s/a/b/"], "a\n");
        assert!(ps == 0 && pos == "b\n" && pes.is_empty());
    }
}

#[test]
fn w22_posix_rejects_0_re_and_l_width_and_posixly_correct_stops_option_scan() {
    {
        let _world = world::enter();
        let (c0, _, e0) = exec_in_fs(&["--posix", "0,/a/d"], "a\n");
        assert!(c0 == 2 && e0.contains("0"));
        let (cl, _, _) = exec_in_fs(&["--posix", "l 40"], "a\n");
        assert_eq!(cl, 2);
        let (cok, _, _) = exec_in_fs(&["--posix", "l"], "a\n");
        assert_eq!(cok, 0);
        let (cg, og, _) = exec_in_fs(&["0,/a/d"], "a\nb\n");
        assert!(cg == 0 && og == "b\n");

        write_text("-n", "hi\n");
        world::with(|w| w.posix = true);
        let (cp, op, _) = exec_in_fs(&["p", "-n"], "");
        assert!(cp == 0 && op == "hi\nhi\n");
        let (ch, oh, _) = exec_in_fs(&["p", "--help"], "");
        assert!(ch != 0 && !oh.contains("Usage"));
        let (ce, oe, _) = exec_in_fs(&["-e", "p", "-n", "--", "-n"], "");
        assert!(ce == 0 && oe == "hi\n");
    }
}

#[test]
fn w27_escaped_delimiter_beats_escape_sequences_in_y_and_s_replacement() {
    {
        let _world = world::enter();
        let (cy, oy, _) = exec_in_fs(&["yn\\nnxn"], "n\n");
        assert!(cy == 0 && oy == "x\n");
        let (c1, o1, _) = exec_in_fs(&["s1a1\\11"], "a\n");
        assert!(c1 == 0 && o1 == "1\n");
        let (cn, on, _) = exec_in_fs(&["snanb\\ncn"], "a\n");
        assert!(cn == 0 && on == "bnc\n");
        let (cx, ox, _) = exec_in_fs(&["sxax\\x41x"], "a\n");
        assert!(cx == 0 && ox == "x41\n");
        let (cu, ou, _) = exec_in_fs(&["sUaU\\UbU"], "a\n");
        assert!(cu == 0 && ou == "Ub\n");
    }
}
