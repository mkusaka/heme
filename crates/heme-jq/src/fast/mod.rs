//! Answers to common queries straight from the JSON text. Every function here returns `None` for
//! a document it cannot answer exactly, and the evaluator then runs on that document.
pub mod doc;
pub mod identity;
pub mod matching;
pub mod plan;
pub mod scan;
pub mod stream;

/// What a scan did with one document or element that ends at `end`.
#[derive(Clone, Copy)]
pub enum Step {
    Emitted {
        end: usize,
        truthy: bool,
    },
    /// The query has no output for it.
    Skipped {
        end: usize,
    },
}

pub type Hit = Option<Step>;

pub fn emitted(end: usize) -> Hit {
    Some(Step::Emitted { end, truthy: true })
}
