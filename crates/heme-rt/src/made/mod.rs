//! Translated functions of `std`.
pub mod bigint;
pub mod bigint_bigint;
#[cfg(test)]
pub mod bits_tests;
pub mod bytes;
pub mod bytes_byteset;
#[cfg(test)]
pub mod bytes_cursor_tests;
#[cfg(test)]
pub mod bytes_ops_tests;
pub mod bytes_reader;
#[cfg(test)]
pub mod bytes_set_tests;
#[cfg(test)]
pub mod bytes_tests;
pub mod bytes_writer;
pub mod crypto;
pub mod crypto_sha256;
pub mod crypto_sipkey;
pub mod enc;
#[cfg(test)]
pub mod enc_tests;
pub mod f32_;
pub mod f64_;
pub mod ffi_cnfds;
pub mod ffi_cstr;
pub mod fs_ops;
pub mod fs_ops_tempfile;
#[cfg(test)]
pub mod fs_ops_tests;
pub mod hash;
pub mod hash_fnv64;
pub mod hash_wyhash;
pub mod i64_;
pub mod io;
pub mod io_fdlinereader;
pub mod io_options;
pub mod io_stdinlinereader;
pub mod io_stdoutwriter;
#[cfg(test)]
pub mod io_tests;
pub mod io_transformstep;
pub mod json;
#[cfg(test)]
pub mod mem_tests;
pub mod mmap_table;
#[cfg(test)]
pub mod mmap_table_tests;
pub mod mmaptable;
pub mod num;
#[cfg(test)]
pub mod num_tests;
pub mod option_;
pub mod os;
pub mod os_borroweddirfd;
pub mod os_borrowedfd;
pub mod os_dircursor;
pub mod os_dirfd;
pub mod os_dirpinpool;
pub mod os_fd;
#[cfg(test)]
pub mod os_fd_tests;
pub mod os_kevent64;
pub mod os_sockvalue;
pub mod os_statxbuf;
#[cfg(test)]
pub mod os_sys_abi_tests;
#[cfg(test)]
pub mod os_tests;
#[cfg(test)]
pub mod parse_tests;
pub mod path;
#[cfg(test)]
pub mod path_os_path_tests;
pub mod path_ospath;
#[cfg(test)]
pub mod path_tests;
pub mod perf;
pub mod pipechildguard;
pub mod rand;
pub mod rand_rng;
pub mod replace_mode_probe;
pub mod root;
pub mod sim;
pub mod sim_cut_sweep_target;
pub mod sim_cutsweep;
pub mod sim_disk;
pub mod slice;
#[cfg(test)]
pub mod slice_tests;
pub mod sync;
pub mod sys;
pub mod sys_atomiccommiterror;
pub mod sys_atomicfile;
pub mod sys_clock;
pub mod sys_clock_test_control;
pub mod sys_command;
pub mod sys_env;
pub mod sys_env_test;
pub mod sys_env_test_control;
#[cfg(test)]
pub mod sys_env_tests;
pub mod sys_envcase;
pub mod sys_envmap;
pub mod sys_envpatch;
pub mod sys_fs;
pub mod sys_fs_lock;
pub mod sys_fs_lock_kind;
#[cfg(test)]
pub mod sys_fs_lock_tests;
#[cfg(test)]
pub mod sys_fs_lock_tests_clockprobe_calls;
#[cfg(test)]
pub mod sys_fs_lock_tests_fsprobe_record;
#[cfg(test)]
pub mod sys_fs_os_tests;
#[cfg(test)]
pub mod sys_fs_tests;
#[cfg(test)]
pub mod sys_host_tests;
pub mod sys_interest;
pub mod sys_iochild;
pub mod sys_ioerror;
pub mod sys_iokind;
pub mod sys_memoryvolume;
pub mod sys_nativefilefd;
#[cfg(test)]
pub mod sys_ops_tests;
pub mod sys_pipechild;
pub mod sys_poll;
pub mod sys_process;
pub mod sys_random;
pub mod sys_rawcommand;
pub mod sys_readpipechild;
pub mod sys_readyset;
pub mod sys_signal;
pub mod sys_signals;
pub mod sys_signals_test_control;
pub mod sys_sigpipeguard;
pub mod sys_stat;
pub mod sys_stdio;
pub mod sys_stdio_capture;
pub mod sys_stdio_capture_control;
pub mod sys_tests;
pub mod sys_tty;
pub mod sys_volume_swap;
pub mod sys_waitsiginfo;
pub mod sys_watchedspawn;
pub mod tape;
pub mod test;
pub mod test_memfs;
pub mod test_tempdir;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
pub mod tests_atomic_fault_ctrl;
#[cfg(test)]
pub mod tests_bits;
#[cfg(test)]
pub mod tests_bytes;
#[cfg(test)]
pub mod tests_bytes_cursor;
#[cfg(test)]
pub mod tests_bytes_ops;
#[cfg(test)]
pub mod tests_bytes_set;
#[cfg(test)]
pub mod tests_clock_probe_control;
#[cfg(test)]
pub mod tests_core;
#[cfg(test)]
pub mod tests_dir_probe;
#[cfg(test)]
pub mod tests_enc;
#[cfg(test)]
pub mod tests_fs_ops;
#[cfg(test)]
pub mod tests_fs_probe_control;
#[cfg(test)]
pub mod tests_growing_read_ctrl;
#[cfg(test)]
pub mod tests_io;
#[cfg(test)]
pub mod tests_mem;
#[cfg(test)]
pub mod tests_mem_mmap_table;
#[cfg(test)]
pub mod tests_mock_tty_control;
#[cfg(test)]
pub mod tests_newline_fail_stdio_control;
#[cfg(test)]
pub mod tests_num;
#[cfg(test)]
pub mod tests_os;
#[cfg(test)]
pub mod tests_os_fd;
#[cfg(test)]
pub mod tests_os_sys_abi;
#[cfg(test)]
pub mod tests_os_sys_soundness;
#[cfg(test)]
pub mod tests_parse;
#[cfg(test)]
pub mod tests_path;
#[cfg(test)]
pub mod tests_path_os_path;
#[cfg(test)]
pub mod tests_raw_err_fd_control;
#[cfg(test)]
pub mod tests_recording_stdio_control;
#[cfg(test)]
pub mod tests_sim_win_console_control;
#[cfg(test)]
pub mod tests_slice;
#[cfg(test)]
pub mod tests_sort;
#[cfg(test)]
pub mod tests_stdin_fixture;
#[cfg(test)]
pub mod tests_stdio_record_log;
#[cfg(test)]
pub mod tests_step_stdio_control;
#[cfg(test)]
pub mod tests_sys_env;
#[cfg(test)]
pub mod tests_sys_fs;
#[cfg(test)]
pub mod tests_sys_fs_lock;
#[cfg(test)]
pub mod tests_sys_fs_os;
#[cfg(test)]
pub mod tests_sys_host;
#[cfg(test)]
pub mod tests_sys_process;
#[cfg(test)]
pub mod tests_sys_read_pipe;
#[cfg(test)]
pub mod tests_sys_stdio;
#[cfg(test)]
pub mod tests_sys_sys_ops;
#[cfg(test)]
pub mod tests_text;
#[cfg(test)]
pub mod tests_text_builder;
#[cfg(test)]
pub mod tests_text_case;
#[cfg(test)]
pub mod tests_text_ops;
#[cfg(test)]
pub mod tests_text_utf8;
#[cfg(test)]
pub mod tests_tty_test_tty_test_pty_stdio_control;
#[cfg(test)]
pub mod tests_unicode;
#[cfg(test)]
pub mod tests_unicode_ascii_bounded;
#[cfg(test)]
pub mod tests_vec;
#[cfg(test)]
pub mod tests_vec_ops;
#[cfg(test)]
pub mod tests_which_fs_tape;
pub mod text;
pub mod text_builder;
#[cfg(test)]
pub mod text_builder_tests;
#[cfg(test)]
pub mod text_case_tests;
#[cfg(test)]
pub mod text_tests;
#[cfg(test)]
pub mod text_utf8_tests;
pub mod time;
pub mod types;
pub mod u64_;
pub mod utf16;
pub mod vec_;
#[cfg(test)]
pub mod vec_ops_tests;
#[cfg(test)]
pub mod vec_tests;
