//! The answer of a script. Nothing reaches stdout until every statement has succeeded; past
//! 64 KiB it waits in an unlinked temporary file instead of memory.
use crate::error::Error;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, Write};

const SPILL_AT: usize = 1 << 16;
const BATCH: usize = 1 << 20;

#[derive(Default)]
pub struct Output {
    buf: Vec<u8>,
    file: Option<File>,
}

impl Output {
    /// The growing tail. Call `flush_full` after each row.
    pub fn buf(&mut self) -> &mut Vec<u8> {
        &mut self.buf
    }

    pub fn flush_full(&mut self) -> Result<(), Error> {
        let limit = if self.file.is_some() { BATCH } else { SPILL_AT };
        if self.buf.len() <= limit {
            return Ok(());
        }
        if self.file.is_none() {
            self.file = Some(tempfile::tempfile()?);
        }
        if let Some(f) = &mut self.file {
            f.write_all(&self.buf)?;
        }
        self.buf.clear();
        Ok(())
    }

    /// Copies everything to stdout.
    pub fn publish(mut self) -> Result<(), Error> {
        if self.file.is_none() && self.buf.is_empty() {
            return Ok(());
        }
        crate::startup::check(1)?;
        let mut out = std::io::stdout().lock();
        if let Some(f) = &mut self.file {
            f.rewind()?;
            let mut chunk = vec![0; BATCH];
            loop {
                match f.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => out.write_all(&chunk[..n])?,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => return Err(e.into()),
                }
            }
        }
        out.write_all(&self.buf)?;
        Ok(out.flush()?)
    }
}
