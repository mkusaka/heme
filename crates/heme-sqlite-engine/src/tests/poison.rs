use super::*;

#[derive(Clone, Copy, Debug)]
pub enum FailureSite {
    Commit,
    Exec,
    Reset,
    Finish,
}
