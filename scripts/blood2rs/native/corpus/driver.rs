use std::process::ExitCode;

trait CorpusExit {
    fn exit_code(self) -> ExitCode;
}

impl CorpusExit for () {
    fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

impl CorpusExit for u8 {
    fn exit_code(self) -> ExitCode {
        ExitCode::from(self)
    }
}

fn main() -> ExitCode {
    converted::main().exit_code()
}
