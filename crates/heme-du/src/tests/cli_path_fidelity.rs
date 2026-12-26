//! `apps/bdu/cli_path_fidelity_tests.blood`.
use super::*;

#[test]
fn bdu_raw_argv_preserves_non_utf_8_o_f_paths_refuses_bad_utf_8_flags_and_isolates_u_fffd_siblings()
{
    let o_arg = raw_arg("-oexp-", &[0xff]);
    let dd = raw_arg("--", &[]);
    let p_arg = raw_arg("-dir-", &[0xfe]);
    let opts = parse_raw_args(&[o_arg, dd, p_arg]).unwrap();
    assert!(
        (if let Some(ep) = &opts.raw_export_file
            && ep.as_bytes() == b"exp-\xff"
        {
            true
        } else {
            false
        })
    );
    assert!(opts.raw_paths.len() == 1 && &opts.raw_paths[0][..] == b"-dir-\xfe");
    let bad_sort = raw_arg("--sort=", &[0xff]);
    let bad_msg = match (|| -> Result<String, Failure> {
        let _ = parse_raw_args(&[bad_sort])?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Failure::Fault(Fault::UsageNamed { message })) => message,
        Err(e) => {
            panic!("{e:?}");
        }
    };
    assert_bad_utf8_named(&bad_msg, 1);
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-raw-pf");
        let dir = td.path();
        let scan_dir = format!("{dir}/tree");
        make_dir_all(&scan_dir);
        write_text(&format!("{scan_dir}/a.txt"), "hello");
        let raw_exp = raw_arg(&format!("{dir}/ncdu-"), &[0xff, 46, 106, 115, 111, 110]);
        let fffd_exp = format!("{dir}/ncdu-�.json");
        write_text(&fffd_exp, "SENTINEL");
        let o_flag = raw_arg("-o", &[]);
        let tree_arg = raw_arg(&scan_dir, &[]);
        let exp_vec: Vec<Vec<u8>> = vec![o_flag, raw_exp.clone(), tree_arg];
        assert_eq!(run_with_raw_args(&exp_vec).unwrap(), 0);
        assert_eq!(read_text(&fffd_exp), "SENTINEL");
        let f_flag = raw_arg("-f", &[]);
        let json_flag = raw_arg("--json", &[]);
        let imp_vec: Vec<Vec<u8>> = vec![f_flag, raw_exp, json_flag];
        assert_eq!(run_with_raw_args(&imp_vec).unwrap(), 0);
        assert!(capture::stdout_text().contains("a.txt"));
    };
}
