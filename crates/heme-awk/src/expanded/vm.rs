//! `apps/bawk2/expanded/vm.blood`.
use crate::*;

// Defined in apps/bawk2/vm.blood:107 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum ExecPhase {
//         Begin,
//         Main,
//         End,
//     }
impl BytecodeTag for ExecPhase {
fn bytecode_tag(&self) -> u8 {
match *self {
ExecPhase::Begin => 0,
ExecPhase::Main => 1,
ExecPhase::End => 2,
}
}
fn from_u8_tag(v0: u8) -> Option<ExecPhase> {
match v0 {
0 => Some(ExecPhase::Begin),
1 => Some(ExecPhase::Main),
2 => Some(ExecPhase::End),
_ => None,
}
}
}
