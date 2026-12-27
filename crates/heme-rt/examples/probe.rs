//! What a program sees of closed streams, signals and arguments.
#![cfg_attr(not(test), no_main)]
use heme_rt::sys::{env, process, stdio};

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
