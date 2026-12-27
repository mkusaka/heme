
/// A stop is a result too: the case starts again behind it.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut from: u64 = args[2].parse().unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    loop {
        let mut r = Rec { from, at: 0, said: 0 };
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&args[1], &mut r)));
        let Err(why) = done else { return };
        let text = why
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| why.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        if r.at <= from {
            // Outside of the results: starting again would change nothing.
            println!("{} PANIC {}", from + 1, text.replace('\n', " "));
            return;
        }
        // A stop behind a result is the next one.
        let at = r.at.max(r.said + 1);
        println!("{at} PANIC {}", text.replace('\n', " "));
        from = at;
    }
}
