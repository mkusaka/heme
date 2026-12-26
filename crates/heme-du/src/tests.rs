//! The tests of `apps/bdu`, file by file. `docs/tools/hdu.md` lists what is not here.
// The tests keep the form of the originals.
#![allow(clippy::field_reassign_with_default, clippy::vec_init_then_push)]

// Blood's tests share one namespace, with the program and with each other.
use crate::*;
use heme_terminal::grid::Grid;
use heme_terminal::input::{self, Event, InputStream};
use std::sync::Arc;

mod support;

mod cli_path_fidelity;
mod du;
mod du_cli;
mod du_ncdu;
mod du_scan;
mod du_tui;
mod report_parity;
mod sum_fast;

use du::*;
use du_cli::*;
use du_scan::*;
use report_parity::*;
use support::*;
