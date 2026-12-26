//! Markdown to HTML5 or ANSI: the port of Blood's `pkg/md`, with the parts of `pkg/ansi`,
//! `pkg/html` and `std` it relies on. The `hmd` command owns all file and terminal I/O.
mod ansi;
mod autolink;
mod blocks;
mod bytes;
mod ctl;
mod entity;
mod events;
mod html;
mod inline;
mod raw;
mod reference;
mod simd;
mod slugs;
mod stage;
mod stream;
mod tables;
#[cfg(test)]
mod tests;
mod unicode;
mod url;

pub use autolink::{AutoKind, is_angle_autolink};
pub use blocks::{Align, Block, Column, List, Position, Span, Task, is_tight_para, split_row};
pub use events::{Batch, Inline, Inlines, Sink, parse_events};
pub use html::Options;
pub use inline::Tag;
pub use simd::is_utf8;
pub use stream::{Bookmark, EventBookmark, EventStream, Renderer};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flavor {
    /// The tool's own style: compact HTML5, heading ids, tables, tasks and `~~` strikes.
    Document,
    CommonMark,
    Gfm,
}

fn render(s: &str, mut r: Renderer) -> String {
    let mut out = Vec::with_capacity(s.len() + s.len() / 2 + 64);
    r.feed(s.as_bytes(), &mut out);
    r.finish(&mut out);
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Renders a whole document as HTML.
pub fn to_html(s: &str, opts: Options) -> String {
    render(s, Renderer::html(opts))
}

/// Renders a whole document for a terminal `width` columns wide.
pub fn to_ansi(s: &str, width: usize, flavor: Flavor) -> String {
    render(s, Renderer::ansi(width, flavor))
}
