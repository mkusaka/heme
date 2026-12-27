//! `src/rec.blood` by hand: the report must not depend on the rules it tests.
use std::io::Write;

pub struct Rec {
    pub from: u64,
    pub at: u64,
    /// The last number with a line of its own.
    pub said: u64,
}

impl Rec {
    pub fn on(&mut self) -> bool {
        self.at += 1;
        self.at > self.from
    }
    pub fn put(&mut self, text: &str) {
        let line = format!("{} {}\n", self.at, text);
        std::io::stdout().write_all(line.as_bytes()).unwrap();
        self.said = self.at;
    }
    pub fn u(&mut self, x: u64) {
        self.put(&x.to_string());
    }
    pub fn i(&mut self, x: i64) {
        self.put(&x.to_string());
    }
    pub fn f(&mut self, x: f64) {
        self.u(x.to_bits());
    }
    pub fn b(&mut self, x: bool) {
        self.put(if x { "true" } else { "false" });
    }
    pub fn list(&mut self, v: &[u64]) {
        let s: String = v.iter().map(|x| format!("{x},")).collect();
        self.put(&s);
    }
}
