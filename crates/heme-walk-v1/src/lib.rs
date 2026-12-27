//! Gitignore-aware directory walking shared by `hgrep`, `hfd`, `hdu` and `hloc`: a Rust port of
//! Blood's `pkg/walk`, module by module.
//!
//! * [`RawWalk`] is the serial walk. It yields every entry as raw path bytes.
//! * [`StealShared`], [`StealWorker`] and [`DirJob`] are the parallel one, with [`DigBank`] for the
//!   ignore rules that queued directories inherit.
//! * [`list_dir_raw`] lists one directory, and [`RootIgnore`] and [`DirIgnore`] evaluate its ignore
//!   rules, for tools with their own loop.
//! * [`Glob`] and the `glob_at` functions match the globs of ignore files and options.

mod darwin_bulk;
mod glob;
mod ignore;
pub mod os;
mod par_walk;
mod raw_walk;
mod simd;
mod walk;

pub use darwin_bulk::{
    BulkFirst, BulkMeta, BulkRec, BulkWant, DARWIN_ATTR_CMN_ACCESSMASK, DARWIN_ATTR_CMN_FILEID,
    DARWIN_ATTR_CMN_MODTIME, DARWIN_ATTR_CMN_NAME, DARWIN_ATTR_CMN_OBJTYPE,
    DARWIN_ATTR_FILE_ALLOCSIZE, DARWIN_ATTR_FILE_DATALENGTH, DARWIN_ATTR_FILE_LINKCOUNT,
    DARWIN_FILE_ATTRS_REQUIRED, bulk_chunk_has_cachedir_tag, bulk_decode_rec, bulk_read_dir_chunk,
    bulk_try_first_chunk, darwin_objtype_kind,
};
pub use glob::{
    EntryScratch, Glob, GlobOptions, allowed, allowed_entry, exclude_verdict_entry, excluded,
    excluded_bytes, glob_at, glob_at_bytes, glob_at_bytes_with, has_positive_glob,
};
pub use ignore::{BaseKind, Ignore, Tier};
pub use os::{DirCursor, DirFd, DirPin, DirPinPool, Errno, FileKind, RawDirent, Stat};
pub use par_walk::{
    ActiveDirJob, DigBank, DirJob, FdPlan, MAX_WORKERS, StealConfig, StealShared, StealWorker,
    build_root_ignore_with_tool_options, compute_fd_plan, compute_fd_plan_for,
    compute_fd_plan_for_reserved, compute_fd_plan_reserved, detach_job_pin,
    extend_dir_ignore_with_tool, extend_dir_ignore_with_tool_options, publish_and_release_dig,
    publish_dig, release_dig, resolve_dig, retain_dig,
};
pub use raw_walk::{
    DirIgnore, DirIgnoreMark, RawEntry, RawListConfig, RawOptions, RawWalk, RootIgnore,
    build_root_ignore_options, dir_dev, git_exclude_path, join_path_cstr, list_dir_raw, new_cstr,
    open_dir_under, open_dir_under_opt, raw_root_stat, read_ignore_path_bytes, resolve_dirent_kind,
};
pub use walk::paths::{join_path_bytes, leaf_of_bytes, normalize_raw_path, resolve_path};
pub use walk::{
    CaseMode, DirMeta, EntryKind, GitIgnorePolicy, IgnoreOptions, MAX_DEPTH, RawDirItem,
    ToolIgnore, hidden_allowed, resolve_global_ignore, resolve_global_ignore_env,
    resolve_global_ignore_vars,
};

#[cfg(test)]
mod bulk_tests;
#[cfg(test)]
mod ignore_leaf_tests;
#[cfg(test)]
mod test_util;
#[cfg(test)]
mod walk_tests;
