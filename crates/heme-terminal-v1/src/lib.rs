//! What Heme's interactive tools need to own a terminal, ported from Blood's `pkg/terminal` and
//! the reachable part of `pkg/tui`: a cell grid that tracks damage, an encoder that writes the
//! fewest bytes it can, a decoder for keys, mouse reports and terminal replies, and a host that
//! restores the terminal however the process ends.

pub mod caps;
pub mod cell;
mod draw;
pub mod encode;
mod exit;
pub mod grid;
pub mod host;
pub mod input;
mod pool;
pub mod runtime;
pub mod sanitize;
mod scroll;
mod tables;
pub mod text;

#[cfg(test)]
mod tests;
