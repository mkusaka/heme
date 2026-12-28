#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Attempt, BorrowedFd, CopyOptions, DirEntry, DirListing, Duration, EnvCase, EnvPatch, FileTime, FlockMode, NativeFileFd, NativeWatchToken, Nonzero, Output, SharedReadMap, SyncMode, TempDir, Timestamp};
#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, ArgOptions, ArgRole, Attrs, Bytes, BytesOutput, CNfds, CStr, CmdId, ColorMode, Command, DarwinSigaction, Decoded, DenseId, Errno, Exit, Fd, FileKind, Header, HelpLevel, I16x16, I16x8, I32x8, I8x16, I8x32, IoError, IoKind, Kind, LinuxSigaction, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Matches, NotFound, OpenHow, Os, OsPath, Overflow, PipeChild, PipePair, PollBatch, RawCommand, RawOperand, ReadMap, Scoped, SigSet, Signal, SignalWatcher, SigpipeGuard, SpawnOptions, Spec, Stat, StdinMode, Str, Stream, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, Usage, ValueError, WatchedSpawn, WhichMode, Winsize, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bbat_cli_render.rs"]
mod tests_bbat_cli_render;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bbat_lex.rs"]
mod tests_bbat_lex;
#[path = "cli.rs"]
mod cli;
#[allow(unused_imports)]
pub use cli::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli_path_fidelity.rs"]
mod tests_cli_path_fidelity;
#[path = "detect.rs"]
mod detect;
#[allow(unused_imports)]
pub use detect::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/detect_git.rs"]
mod tests_detect_git;
#[path = "io_pager.rs"]
mod io_pager;
#[allow(unused_imports)]
pub use io_pager::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/io_pager.rs"]
mod tests_io_pager;
#[path = "lex/cfamily.rs"]
mod lex_cfamily;
#[allow(unused_imports)]
pub use lex_cfamily::*;
#[path = "lex/cfamily/keywords.rs"]
mod lex_cfamily_keywords;
#[allow(unused_imports)]
pub use lex_cfamily_keywords::*;
#[path = "lex/data.rs"]
mod lex_data;
#[allow(unused_imports)]
pub use lex_data::*;
#[path = "lex/data/config.rs"]
mod lex_data_config;
#[allow(unused_imports)]
pub use lex_data_config::*;
#[path = "lex/data/markup.rs"]
mod lex_data_markup;
#[allow(unused_imports)]
pub use lex_data_markup::*;
#[path = "lex/script.rs"]
mod lex_script;
#[allow(unused_imports)]
pub use lex_script::*;
#[path = "lex/script/python.rs"]
mod lex_script_python;
#[allow(unused_imports)]
pub use lex_script_python::*;
#[path = "lex/script/shell.rs"]
mod lex_script_shell;
#[allow(unused_imports)]
pub use lex_script_shell::*;
#[path = "lex/script/sql.rs"]
mod lex_script_sql;
#[allow(unused_imports)]
pub use lex_script_sql::*;
#[path = "lex/web.rs"]
mod lex_web;
#[allow(unused_imports)]
pub use lex_web::*;
#[path = "lex/web/js.rs"]
mod lex_web_js;
#[allow(unused_imports)]
pub use lex_web_js::*;
#[path = "lex/web/markup.rs"]
mod lex_web_markup;
#[allow(unused_imports)]
pub use lex_web_markup::*;
#[path = "lut.rs"]
mod lut;
#[allow(unused_imports)]
pub use lut::*;
#[path = "main.rs"]
mod main;
#[allow(unused_imports)]
pub use main::*;
#[path = "render.rs"]
mod render;
#[allow(unused_imports)]
pub use render::*;
#[path = "render/chrome.rs"]
mod render_chrome;
#[allow(unused_imports)]
pub use render_chrome::*;
#[path = "render/lines.rs"]
mod render_lines;
#[allow(unused_imports)]
pub use render_lines::*;
#[path = "render/lines/emit.rs"]
mod render_lines_emit;
#[allow(unused_imports)]
pub use render_lines_emit::*;
#[path = "theme.rs"]
mod theme;
#[allow(unused_imports)]
pub use theme::*;
#[path = "types.rs"]
mod types;
#[allow(unused_imports)]
pub use types::*;
#[path = "expanded/cli.rs"]
mod expanded_cli;
#[allow(unused_imports)]
pub use expanded_cli::*;
#[path = "expanded/types.rs"]
mod expanded_types;
#[allow(unused_imports)]
pub use expanded_types::*;
