//! What a program sees of closed streams, signals and arguments.
#![cfg_attr(not(test), no_main)]
use heme_rt::sys::{env, process, stdio};

/// More than a stack holds.
#[inline(never)]
fn deep(n: usize) -> usize {
    let a = std::hint::black_box([n; 64]);
    if n == usize::MAX {
        0
    } else {
        deep(n + 1) ^ a[n % 64]
    }
}

/// Every way to stop that a program has.
fn stop(how: &[u8]) -> u8 {
    let zero = std::hint::black_box(0usize);
    match how {
        b"bounds" => [1, 2][zero + 7],
        b"division" => u8::from(5 / zero == 1),
        b"panic" => panic!("text of a panic"),
        b"thread" => u8::from(std::thread::spawn(|| panic!("in a thread")).join().is_ok()),
        b"scope" => std::thread::scope(|s| {
            s.spawn(|| panic!("in a scope"));
            0
        }),
        b"catch" => u8::from(std::panic::catch_unwind(|| panic!("caught")).is_err()),
        b"abort" => std::process::abort(),
        b"stack" => u8::from(deep(zero) == 1),
        // SAFETY: a signal to this process, which has no handler of its own.
        b"term" => unsafe { libc::raise(libc::SIGTERM) as u8 },
        // SAFETY: as above.
        b"segv" => unsafe { libc::raise(libc::SIGSEGV) as u8 },
        _ => 8,
    }
}

fn run() -> u8 {
    let show = |r: Result<u64, heme_rt::sys::IoError>| match r {
        Ok(n) => format!("{n}"),
        Err(e) => format!("{}:{:?}", e.path, e.kind),
    };
    let args: Vec<_> = (0..).map_while(env::arg_bytes).collect();
    match args.first().map(Vec::as_slice) {
        Some(b"args") => stdio::write_out(&args.join(&b"|"[..])).map_or(1, |()| 0),
        Some(b"in") => {
            stdio::eprintln(&show(stdio::read_in(&mut Vec::new())));
            0
        }
        Some(b"trap") => {
            let v = std::hint::black_box(vec![1u8, 2]);
            v[args.len() + 4]
        }
        Some(b"trap-in-task") => {
            heme_rt::tasks::parallel_for(64, |i| {
                assert!(std::hint::black_box(i) != 40, "stop");
            });
            0
        }
        Some(b"stop") => stop(args.get(1).map_or(b"", Vec::as_slice)),
        // Whether there is any way to use what has this name.
        Some(b"use") => {
            use std::os::unix::ffi::OsStrExt;
            let name = std::path::Path::new(std::ffi::OsStr::from_bytes(&args[1]));
            let open = |write: bool| {
                std::fs::OpenOptions::new()
                    .read(!write)
                    .write(write)
                    .open(name)
            };
            let ways = [
                std::fs::read_dir(name).is_ok(),
                std::fs::read_dir(name.join(".")).is_ok(),
                open(false).is_ok(),
                open(true).is_ok(),
            ];
            u8::from(ways.contains(&true)) + 4
        }
        // Whether the file with this name can be read.
        Some(b"read") => {
            use std::os::unix::ffi::OsStrExt;
            let name = std::ffi::OsStr::from_bytes(&args[1]);
            if std::fs::read(name).is_ok() { 0 } else { 4 }
        }
        // Opens a file for writing, and then writes to both outputs.
        Some(b"beside") => {
            use std::os::unix::ffi::OsStrExt;
            let name = std::ffi::OsStr::from_bytes(&args[1]);
            let _file = std::fs::File::create(name).expect("a new file");
            let _ = stdio::write_out(b"output");
            stdio::eprintln("message");
            0
        }
        Some(b"out") => {
            stdio::eprintln(&show(stdio::write_out(b"x").map(|()| 1)));
            0
        }
        Some(how) => {
            if how == b"ignore" {
                process::ignore_sigpipe();
            }
            for _ in 0..100_000 {
                let got = if how == b"nosig" {
                    stdio::write_out_no_sigpipe(b"line\n")
                } else {
                    stdio::write_out(b"line\n")
                };
                if let Err(e) = got {
                    stdio::eprintln(&show(Err(e)));
                    return 3;
                }
            }
            0
        }
        None => 9,
    }
}
#[cfg(not(test))]
heme_rt::main!(run);
#[cfg(test)]
fn main() {
    run();
}
