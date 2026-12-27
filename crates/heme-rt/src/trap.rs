//! What a stop looks like from outside. A trap ends a program built with Blood with status 101 and a
//! line on stderr, wherever it happens, also inside a task. A Rust program that aborts on a panic
//! would end with a signal.
use std::any::Any;
use std::panic::PanicHookInfo;

/// The name that Blood gives to this kind of trap, and its words.
fn describe(text: &str) -> (&'static str, String) {
    if let Some(rest) = text.strip_prefix("index out of bounds: the len is ")
        && let Some((len, index)) = rest.split_once(" but the index is ")
    {
        return (
            "bounds_check",
            format!("index {index} out of bounds for len {len}"),
        );
    }
    let kinds = [
        ("out of range", "bounds_check"),
        ("out of bounds", "bounds_check"),
        ("divide by zero", "division_by_zero"),
        ("divisor of zero", "division_by_zero"),
        ("shift", "shift_out_of_bounds"),
        ("with overflow", "integer_overflow"),
        ("assertion", "requires_violation"),
    ];
    let kind = kinds.iter().find(|(part, _)| text.contains(part));
    (kind.map_or("panic", |(_, name)| name), text.to_string())
}

fn message(payload: &dyn Any) -> &str {
    let text = payload.downcast_ref::<String>().map(String::as_str);
    text.or(payload.downcast_ref::<&str>().copied())
        .unwrap_or("")
}

fn stop(info: &PanicHookInfo<'_>) {
    let (kind, words) = describe(message(info.payload()));
    let place = info
        .location()
        .map(|l| format!(" at {}:{}", l.file(), l.line()));
    let line = format!("trap: {kind}{}: {words}\n", place.unwrap_or_default());
    // SAFETY: the buffer is valid, and `_exit` takes no pointer. Other threads may still run, so
    // nothing of the program is taken down in order.
    unsafe {
        libc::write(2, line.as_ptr().cast(), line.len());
        libc::_exit(101);
    }
}

/// Makes every later panic of the process a trap. For `main`; tests keep the unwinding.
pub fn install() {
    std::panic::set_hook(Box::new(stop));
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn kinds_have_the_names_of_blood() {
        let (kind, words) = describe("index out of bounds: the len is 2 but the index is 5");
        assert_eq!(
            (kind, words.as_str()),
            ("bounds_check", "index 5 out of bounds for len 2")
        );
        assert_eq!(
            describe("attempt to add with overflow").0,
            "integer_overflow"
        );
        assert_eq!(
            describe("attempt to shift left with overflow").0,
            "shift_out_of_bounds"
        );
        assert_eq!(describe("attempt to divide by zero").0, "division_by_zero");
        assert_eq!(describe("assertion failed: n > 0").0, "requires_violation");
    }
}
