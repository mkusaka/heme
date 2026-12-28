//! `apps/bdiff/brief.blood`.
use crate::*;

/// A brief comparison can stop at the first differing byte, including
/// on pipes, stdin and kernel files whose reported size is meaningless.
/// Reads on the two sides need not stop at the same boundaries.
#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) data: Bytes,
    pub(crate) pos: u64,
    pub(crate) end: u64,
}

pub(crate) fn available(
    block: &mut Block,
    f: &File,
    fd: Option<BorrowedFd>,
) -> Result<u64, IoError> {
    if block.pos < block.end {
        return Ok(block.end - block.pos);
    }
    block.pos = 0;
    if let Some(handle) = fd {
        if block.data.is_empty() {
            block.data.resize(BATCH as usize, 0);
        }
        let view = &mut block.data[..BATCH as usize];
        block.end = match handle.read(view) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &f.path.to_str_lossy())),
        };
    } else if matches!(f.source, Source::Stdin) {
        block.data.clear();
        block.end = rt::sys::stdio::read_in(&mut block.data)?;
    } else {
        block.end = 0;
    }
    Ok(block.end)
}

pub(crate) fn brief_streams(
    o: &Options,
    pair: &Pair,
    left: Option<BorrowedFd>,
    right: Option<BorrowedFd>,
) -> Result<u8, IoError> {
    let mut a = Block {
        data: Bytes::new(),
        pos: 0,
        end: 0,
    };
    let mut b = Block {
        data: Bytes::new(),
        pos: 0,
        end: 0,
    };
    loop {
        let na = available(&mut a, &pair.a, left)?;
        let nb = available(&mut b, &pair.b, right)?;
        let n = na.min(nb);
        if n == 0 {
            if na == nb {
                return Ok(0);
            }
            return differ(o, pair);
        }
        if !rt::bytes::eq(
            &a.data[a.pos as usize..(a.pos + n) as usize],
            &b.data[b.pos as usize..(b.pos + n) as usize],
        ) {
            return differ(o, pair);
        }
        a.pos += n;
        b.pos += n;
    }
}

/// At most one operand is a disk file. A missing operand (-N) is already
/// at EOF; two references to stdin have already been treated as identical.
pub(crate) fn brief_special(o: &Options, pair: &Pair) -> Result<u8, IoError> {
    if matches!(pair.a.source, Source::Disk) {
        let fd = open_arg_read(&pair.a.path)?;
        let end_2__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_2: {
            break 'defer_2 rt::Flow::Return(brief_streams(o, pair, Some(fd), None));
        };
        let _ = rt::sys::fs::close(fd);
        match end_2__ {
            rt::Flow::Return(v) => return v,
        }
    }
    if matches!(pair.b.source, Source::Disk) {
        let fd = open_arg_read(&pair.b.path)?;
        let end_3__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_3: {
            break 'defer_3 rt::Flow::Return(brief_streams(o, pair, None, Some(fd)));
        };
        let _ = rt::sys::fs::close(fd);
        match end_3__ {
            rt::Flow::Return(v) => return v,
        }
    }
    brief_streams(o, pair, None, None)
}
