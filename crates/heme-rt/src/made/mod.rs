//! Translated functions of `std`.
#[cfg(test)]
pub mod array_eq_tests;
pub mod atomiccell;
pub mod bigint;
pub mod bigint_bigint;
pub mod binaryheap;
pub mod bind;
#[cfg(test)]
pub mod bits_tests;
pub mod bytes;
pub mod bytes_byteset;
#[cfg(test)]
pub mod bytes_cursor_tests;
pub mod bytes_hits;
#[cfg(test)]
pub mod bytes_ops_tests;
pub mod bytes_reader;
#[cfg(test)]
pub mod bytes_set_tests;
#[cfg(test)]
pub mod bytes_tests;
pub mod bytes_writer;
pub mod crypto;
pub mod crypto_sha1;
pub mod crypto_sha256;
pub mod crypto_sipkey;
#[cfg(test)]
pub mod derive_array_ord_hash_tests;
#[cfg(test)]
pub mod derive_generic_tests;
pub mod enc;
#[cfg(test)]
pub mod enc_tests;
pub mod f32_;
pub mod f64_;
pub mod ffi_cfn;
pub mod ffi_cnfds;
pub mod ffi_cstr;
pub mod fs_ops;
pub mod fs_ops_tempfile;
#[cfg(test)]
pub mod fs_ops_tests;
pub mod hash;
pub mod hash_fnv64;
#[cfg(test)]
pub mod hash_tests;
pub mod hash_wyhash;
pub mod hash_xxh64;
#[cfg(test)]
pub mod hof_extra_tests;
pub mod i64_;
pub mod io;
pub mod io_fdlinereader;
pub mod io_options;
pub mod io_stdinlinereader;
pub mod io_stdoutwriter;
#[cfg(test)]
pub mod io_tests;
#[cfg(test)]
pub mod io_tests_chunk_tape;
pub mod io_transformstep;
pub mod json;
pub mod json_cursor;
pub mod json_framer;
#[cfg(test)]
pub mod json_tests;
pub mod json_value;
#[cfg(test)]
pub mod math_tests;
#[cfg(test)]
pub mod mem_tests;
pub mod mmap_table;
#[cfg(test)]
pub mod mmap_table_tests;
pub mod mmaptable;
pub mod mmaptablebuilder;
pub mod num;
#[cfg(test)]
pub mod num_tests;
pub mod option_;
#[cfg(test)]
pub mod option_tests;
#[cfg(test)]
pub mod ord_tests;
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
#[cfg(test)]
pub mod os_poll_entry_tests;
pub mod os_pollfd;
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
pub mod perf_epochlock;
pub mod perf_epochrecord;
pub mod perf_hwcounters;
pub mod perf_hwextended;
pub mod perf_hwextsnap;
pub mod perf_hwsample;
pub mod perf_stats;
pub mod perf_stats_perfverdict;
pub mod perf_stats_verdictconfig;
pub mod pipechildguard;
#[cfg(test)]
pub mod process_batch_tests;
pub mod rand;
pub mod rand_rng;
pub mod replace_mode_probe;
#[cfg(test)]
pub mod result_tests;
pub mod reverse;
pub mod root;
#[cfg(test)]
pub mod scalars_tests;
pub mod securemap;
pub mod sim;
pub mod sim_cut_sweep_target;
pub mod sim_cutsweep;
pub mod sim_disk;
#[cfg(test)]
pub mod simd_tests;
pub mod slice;
#[cfg(test)]
pub mod slice_tests;
pub mod sort;
pub mod sync;
pub mod sys;
pub mod sys_atomiccommiterror;
pub mod sys_atomicfile;
pub mod sys_childenv;
pub mod sys_clock;
pub mod sys_clock_test;
pub mod sys_clock_test_control;
pub mod sys_colormode;
pub mod sys_command;
#[cfg(test)]
pub mod sys_dns_tests;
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
#[cfg(test)]
pub mod sys_mmap_fd_tests;
pub mod sys_nativefilefd;
#[cfg(test)]
pub mod sys_ops_tests;
#[cfg(test)]
pub mod sys_pal_win_paths_tests;
pub mod sys_pipechild;
pub mod sys_poll;
pub mod sys_poller;
pub mod sys_process;
pub mod sys_random;
pub mod sys_rawcommand;
pub mod sys_readpipechild;
pub mod sys_readyset;
pub mod sys_signal;
pub mod sys_signals;
pub mod sys_signals_test;
pub mod sys_signals_test_control;
#[cfg(test)]
pub mod sys_signals_tests;
pub mod sys_signalwatcher;
pub mod sys_sigpipeguard;
pub mod sys_spawnoptions;
pub mod sys_stat;
pub mod sys_stdio;
pub mod sys_stdio_capture;
pub mod sys_stdio_capture_control;
pub mod sys_tests;
pub mod sys_timerheap;
pub mod sys_tty;
pub mod sys_volume_swap;
pub mod sys_waitsiginfo;
pub mod sys_waker;
pub mod sys_watchedspawn;
pub mod sys_wsapollfd;
pub mod tape;
#[cfg(test)]
pub mod tape_tests;
pub mod tasks;
pub mod test;
pub mod test_memfs;
#[cfg(test)]
pub mod test_temp_dir_tests;
pub mod test_tempdir;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
pub mod tests_arena;
#[cfg(test)]
pub mod tests_asserts;
#[cfg(test)]
pub mod tests_atomic_fault_ctrl;
#[cfg(test)]
pub mod tests_bind_pack;
#[cfg(test)]
pub mod tests_bind_scalars;
#[cfg(test)]
pub mod tests_bits;
#[cfg(test)]
pub mod tests_btree_btree;
#[cfg(test)]
pub mod tests_bytes;
#[cfg(test)]
pub mod tests_bytes_cursor;
#[cfg(test)]
pub mod tests_bytes_ops;
#[cfg(test)]
pub mod tests_bytes_set;
#[cfg(test)]
pub mod tests_core;
#[cfg(test)]
pub mod tests_crypto_argon2;
#[cfg(test)]
pub mod tests_crypto_chacha20_poly1305;
#[cfg(test)]
pub mod tests_crypto_ct;
#[cfg(test)]
pub mod tests_crypto_ed25519;
#[cfg(test)]
pub mod tests_crypto_secret;
#[cfg(test)]
pub mod tests_crypto_sha1;
#[cfg(test)]
pub mod tests_crypto_sha1_hw;
#[cfg(test)]
pub mod tests_crypto_sha256;
#[cfg(test)]
pub mod tests_crypto_siphash;
#[cfg(test)]
pub mod tests_derive_generic;
#[cfg(test)]
pub mod tests_dir_probe;
#[cfg(test)]
pub mod tests_enc;
#[cfg(test)]
pub mod tests_ffi_cfn;
#[cfg(test)]
pub mod tests_ffi_cstr;
#[cfg(test)]
pub mod tests_ffi_types;
#[cfg(test)]
pub mod tests_fs_ops;
#[cfg(test)]
pub mod tests_fs_probe_control;
#[cfg(test)]
pub mod tests_growing_read_ctrl;
#[cfg(test)]
pub mod tests_hash;
#[cfg(test)]
pub mod tests_heap_binary_heap;
#[cfg(test)]
pub mod tests_hof_extra;
#[cfg(test)]
pub mod tests_io;
#[cfg(test)]
pub mod tests_json;
#[cfg(test)]
pub mod tests_json_derive;
#[cfg(test)]
pub mod tests_json_derive_runtime;
#[cfg(test)]
pub mod tests_json_writer;
#[cfg(test)]
pub mod tests_kv_clock;
#[cfg(test)]
pub mod tests_kv_prefix;
#[cfg(test)]
pub mod tests_map_ordered;
#[cfg(test)]
pub mod tests_map_secure;
#[cfg(test)]
pub mod tests_math;
#[cfg(test)]
pub mod tests_math_float_scratch;
#[cfg(test)]
pub mod tests_math_special;
#[cfg(test)]
pub mod tests_mem;
#[cfg(test)]
pub mod tests_mem_mmap_table;
#[cfg(test)]
pub mod tests_memdb_layer;
#[cfg(test)]
pub mod tests_meta_derive_array;
#[cfg(test)]
pub mod tests_meta_dispatch;
#[cfg(test)]
pub mod tests_mock_tty_control;
#[cfg(test)]
pub mod tests_newline_fail_stdio_control;
#[cfg(test)]
pub mod tests_num;
#[cfg(test)]
pub mod tests_option;
#[cfg(test)]
pub mod tests_ord;
#[cfg(test)]
pub mod tests_os;
#[cfg(test)]
pub mod tests_os_errno;
#[cfg(test)]
pub mod tests_os_fd;
#[cfg(test)]
pub mod tests_os_net;
#[cfg(test)]
pub mod tests_os_poll_entry;
#[cfg(test)]
pub mod tests_os_sys_abi;
#[cfg(test)]
pub mod tests_os_sys_soundness;
#[cfg(test)]
pub mod tests_os_unix;
#[cfg(test)]
pub mod tests_parse;
#[cfg(test)]
pub mod tests_path;
#[cfg(test)]
pub mod tests_path_os_path;
#[cfg(test)]
pub mod tests_perf;
#[cfg(test)]
pub mod tests_perf_paired;
#[cfg(test)]
pub mod tests_perf_stats;
#[cfg(test)]
pub mod tests_proc_tape;
#[cfg(test)]
pub mod tests_process_batch;
#[cfg(test)]
pub mod tests_rand;
#[cfg(test)]
pub mod tests_raw_err_fd_control;
#[cfg(test)]
pub mod tests_recording_stdio_control;
#[cfg(test)]
pub mod tests_result;
#[cfg(test)]
pub mod tests_rt_args;
#[cfg(test)]
pub mod tests_rt_buf;
#[cfg(test)]
pub mod tests_rt_buf_realloc;
#[cfg(test)]
pub mod tests_rt_futex;
#[cfg(test)]
pub mod tests_rt_sync;
#[cfg(test)]
pub mod tests_sim_copy_spy_ctrl;
#[cfg(test)]
pub mod tests_sim_fs;
#[cfg(test)]
pub mod tests_sim_win_console_control;
#[cfg(test)]
pub mod tests_simd;
#[cfg(test)]
pub mod tests_slice;
#[cfg(test)]
pub mod tests_slice_array_eq;
#[cfg(test)]
pub mod tests_sort;
#[cfg(test)]
pub mod tests_stdin_fixture;
#[cfg(test)]
pub mod tests_stdio_record_log;
#[cfg(test)]
pub mod tests_step_stdio_control;
#[cfg(test)]
pub mod tests_sync_atomic;
#[cfg(test)]
pub mod tests_sync_barrier;
#[cfg(test)]
pub mod tests_sync_channel;
#[cfg(test)]
pub mod tests_sync_flight;
#[cfg(test)]
pub mod tests_sync_wait_flag;
#[cfg(test)]
pub mod tests_sys_color;
#[cfg(test)]
pub mod tests_sys_dns;
#[cfg(test)]
pub mod tests_sys_env;
#[cfg(test)]
pub mod tests_sys_fs;
#[cfg(test)]
pub mod tests_sys_fs_lock;
#[cfg(test)]
pub mod tests_sys_fs_os;
#[cfg(test)]
pub mod tests_sys_fs_tree;
#[cfg(test)]
pub mod tests_sys_host;
#[cfg(test)]
pub mod tests_sys_mmap_fd;
#[cfg(test)]
pub mod tests_sys_net_vectored_sendfile;
#[cfg(test)]
pub mod tests_sys_pal_win_host_console_write;
#[cfg(test)]
pub mod tests_sys_pal_win_host_random;
#[cfg(test)]
pub mod tests_sys_pal_win_io;
#[cfg(test)]
pub mod tests_sys_pal_win_paths;
#[cfg(test)]
pub mod tests_sys_pal_win_rename;
#[cfg(test)]
pub mod tests_sys_poll;
#[cfg(test)]
pub mod tests_sys_process;
#[cfg(test)]
pub mod tests_sys_process_io;
#[cfg(test)]
pub mod tests_sys_process_linux_chdir;
#[cfg(test)]
pub mod tests_sys_process_spawn;
#[cfg(test)]
pub mod tests_sys_read_pipe;
#[cfg(test)]
pub mod tests_sys_remove_all;
#[cfg(test)]
pub mod tests_sys_signals;
#[cfg(test)]
pub mod tests_sys_stdio;
#[cfg(test)]
pub mod tests_sys_sys_ops;
#[cfg(test)]
pub mod tests_sys_time;
#[cfg(test)]
pub mod tests_sys_timer_heap;
#[cfg(test)]
pub mod tests_sys_unix;
#[cfg(test)]
pub mod tests_sys_win_process_drain_race;
#[cfg(test)]
pub mod tests_sys_win_process_pipes;
#[cfg(test)]
pub mod tests_sys_win_process_stream_trunc;
#[cfg(test)]
pub mod tests_tape;
#[cfg(test)]
pub mod tests_tasks;
#[cfg(test)]
pub mod tests_tasks_det;
#[cfg(test)]
pub mod tests_tasks_timeout;
#[cfg(test)]
pub mod tests_test_host_helpers;
#[cfg(test)]
pub mod tests_test_layers;
#[cfg(test)]
pub mod tests_test_memfs;
#[cfg(test)]
pub mod tests_test_temp_dir;
#[cfg(test)]
pub mod tests_test_trap;
#[cfg(test)]
pub mod tests_text;
#[cfg(test)]
pub mod tests_text_builder;
#[cfg(test)]
pub mod tests_text_case;
#[cfg(test)]
pub mod tests_text_f64;
#[cfg(test)]
pub mod tests_text_float;
#[cfg(test)]
pub mod tests_text_fmt;
#[cfg(test)]
pub mod tests_text_ops;
#[cfg(test)]
pub mod tests_text_split;
#[cfg(test)]
pub mod tests_text_utf8;
#[cfg(test)]
pub mod tests_time;
#[cfg(test)]
pub mod tests_tty_test_tty_test_pty_stdio_control;
#[cfg(test)]
pub mod tests_tuple;
#[cfg(test)]
pub mod tests_unicode;
#[cfg(test)]
pub mod tests_unicode_ascii_bounded;
#[cfg(test)]
pub mod tests_vec;
#[cfg(test)]
pub mod tests_vec_hof;
#[cfg(test)]
pub mod tests_vec_ops;
#[cfg(test)]
pub mod tests_vec_try_push;
#[cfg(test)]
pub mod tests_which_fs_tape;
pub mod text;
pub mod text_builder;
#[cfg(test)]
pub mod text_builder_tests;
#[cfg(test)]
pub mod text_case_tests;
#[cfg(test)]
pub mod text_float_tests;
#[cfg(test)]
pub mod text_fmt_tests;
#[cfg(test)]
pub mod text_split_tests;
#[cfg(test)]
pub mod text_tests;
#[cfg(test)]
pub mod text_utf8_tests;
pub mod time;
pub mod time_timer;
pub mod types;
pub mod u16_;
pub mod u32_;
pub mod u64_;
pub mod u8_;
pub mod utf16;
pub mod vec_;
#[cfg(test)]
pub mod vec_hof_tests;
#[cfg(test)]
pub mod vec_ops_tests;
#[cfg(test)]
pub mod vec_tests;
#[cfg(test)]
pub mod vec_try_push_tests;
