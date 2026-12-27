//! The inputs of the tests with `@budget(max_steps)`, at two sizes. `md` promises work in proportion
//! to the input, so four times the input may take about four times the work; quadratic work would
//! take sixteen times. Six leaves room for buffers that grow and for the cache.
use crate::*;
use heme_rt::steps::growth;

const LIMIT: f64 = 6.0;

fn linear(name: &str, n: usize, doc: impl Fn(usize) -> String, run: impl Fn(&str) -> Str) {
    let (small, large) = (doc(n / 4), doc(n));
    let measure = || growth(|| drop(run(&small)), || drop(run(&large)));
    let mut times = measure();
    // Without a counter of instructions this is processor time, which a busy machine disturbs. Quadratic work is over the limit
    // every time.
    for _ in 0..3 {
        if times <= LIMIT {
            break;
        }
        println!("{name}: {times:.2}, measured again");
        times = measure();
    }
    println!("{name}: {times:.2}");
    assert!(
        times <= LIMIT,
        "{name}: {times:.2} times the work for 4 times the input"
    );
}

#[test]
fn html_work_grows_with_the_input() {
    let html =
        |name: &str, n: usize, doc: &dyn Fn(usize) -> String| linear(name, n, doc, |s| to_html(s));
    html("nested links", 8000, &|n| {
        "[".repeat(n) + "x" + &"](https://a)".repeat(n)
    });
    for (name, unit, n) in [
        ("stars", "*a", 15000),
        ("underscores", "_a", 15000),
        ("tildes", "~~a", 15000),
        ("images", "![", 15000),
        ("ticks", "`a ", 15000),
        ("ampersands", "&", 200000),
        ("rule of three, single first", "*a**a", 4000),
        ("rule of three, double first", "**a*a", 4000),
    ] {
        html(name, n, &|n| unit.repeat(n));
    }
    html("run of tildes", 30000, &|n| {
        "a".to_string() + &"~".repeat(n)
    });
    html("autolinks", 15000, &|n| "<https://".repeat(n) + ">");
    html("tags", 15000, &|n| "<div ".repeat(n) + ">");
    html("ticks in brackets", 10000, &|n| "[a `".repeat(n) + "`](u)");
    html("backslashes", 20000, &|n| "\\".repeat(n) + "|");
    html("ticks in a row", 4000, &|n| "| `a ".repeat(n) + "\n|---|");
}
#[test]
fn table_work_grows_with_the_input() {
    let table = |n: usize| "|a".repeat(n) + "|\n" + &"|-".repeat(n) + "|\n" + &"|x|\n".repeat(n);
    linear("table", 2000, table, |s| to_html(s));
    linear("table, ansi", 2000, table, |s| to_ansi(s, 80));
}
#[test]
fn ansi_work_grows_with_the_input() {
    linear(
        "wide cells",
        10000,
        |n| {
            let c = "x".repeat(n);
            format!("| {c} | {c} | {c} |\n|---|---|---|\n| {c} | {c} | {c} |")
        },
        |s| to_ansi(s, 60),
    );
    linear(
        "quotes",
        10000,
        |n| "> ".repeat(n) + "x",
        |s| to_ansi(s, 80),
    );
}
