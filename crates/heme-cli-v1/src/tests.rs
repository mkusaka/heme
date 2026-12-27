//! The tests of Blood's `std/cli`, one by one and under the same names.
//!
//! Blood derives a command from a type. [`command!`] and [`commands!`] do the same here for the
//! commands of the tests: they declare the arguments and read them back into fields.
use crate::matches::RawOperand;
use crate::parse::Usage;
use crate::scan::Word;
use crate::spec::{Attrs, CmdId, EnvVal, Hit, Kind, ROOT, Role, Spec};
use crate::value::{ColorMode, Toggle, Value, ValueError};
use crate::{Matches, ParseError, UsageKind};

type Checked<T> = Result<T, Box<Usage>>;

trait Command: Sized {
    const NAME: &'static str;
    const ABOUT: &'static str;
    fn spec(s: &mut Spec, cmd: CmdId);
    fn decode(m: &Matches, cmd: CmdId) -> Checked<Self>;
}

/// A type of a field.
trait Field: Sized {
    fn kind() -> Kind;
    fn choices() -> Vec<String> {
        Vec::new()
    }
    fn attrs(a: Attrs) -> Attrs {
        a
    }
    fn get(m: &Matches, cmd: CmdId, field: &str) -> Checked<Self>;
}

fn is_count(m: &Matches, cmd: CmdId, field: &str) -> bool {
    let arg = m.spec.find_arg(cmd, field).unwrap();
    m.spec.args[arg.0].a.role == Role::Count
}

/// Fields that are read from texts.
macro_rules! values {
    ($($t:ty)*) => {$(
        impl Field for $t {
            fn kind() -> Kind {
                <$t as Value>::kind()
            }
            fn choices() -> Vec<String> {
                <$t as Value>::choices()
            }
            fn get(m: &Matches, cmd: CmdId, field: &str) -> Checked<$t> {
                m.read(cmd, field)
            }
        }
    )*};
}
values!(bool String Toggle ColorMode i8 i16 i32 i64 f32 f64);
values!(Option<bool> Option<String> Option<Toggle> Option<ColorMode> Option<u8> Option<u64>);
values!(Option<i64> Option<f64> Option<f32> Vec<String> Vec<u64> Vec<ColorMode>);

/// Numbers can also count a flag.
macro_rules! numbers {
    ($($t:ty, $count:ident;)*) => {$(
        impl Field for $t {
            fn kind() -> Kind {
                <$t as Value>::kind()
            }
            fn get(m: &Matches, cmd: CmdId, field: &str) -> Checked<$t> {
                if is_count(m, cmd, field) {
                    return Ok(m.$count(cmd, field) as $t);
                }
                m.read(cmd, field)
            }
        }
    )*};
}
numbers! {
    u8, count_u8;
    u16, count_u16;
    u32, count_u32;
    u64, count;
}

/// Fields that are read in another way: the type, its kind, its attributes and the reader.
macro_rules! readers {
    ($($t:ty, $kind:ident, $a:ident => $attrs:expr, $all:ident => $read:expr;)*) => {$(
        impl Field for $t {
            fn kind() -> Kind {
                Kind::$kind
            }
            fn attrs($a: Attrs) -> Attrs {
                $attrs
            }
            fn get(m: &Matches, cmd: CmdId, field: &str) -> Checked<$t> {
                let mut $all = m.$all(cmd, field);
                Ok($read)
            }
        }
    )*};
}
/// A path as bytes.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct OsPath(Vec<u8>);
type OsPair = (String, OsPath);
type Pair = (String, String);

readers! {
    RawOperand, One, a => a.raw_bytes(true), raw_operands => raw_operands.pop().unwrap();
    Option<RawOperand>, Maybe, a => a.raw_bytes(true), raw_operands => raw_operands.pop();
    Vec<RawOperand>, Many, a => a.raw_bytes(true), raw_operands => std::mem::take(&mut raw_operands);
    OsPath, One, a => a.raw_bytes(true), os_paths => OsPath(os_paths.pop().unwrap_or_default());
    Option<OsPath>, Maybe, a => a.raw_bytes(true), os_paths => os_paths.pop().map(OsPath);
    Vec<OsPath>, Many, a => a.raw_bytes(true), os_paths => os_paths.drain(..).map(OsPath).collect();
    Pair, One, a => a, pairs => pairs.pop().unwrap_or_default();
    Option<Pair>, Maybe, a => a, pairs => pairs.pop();
    Vec<Pair>, Many, a => a, pairs => std::mem::take(&mut pairs);
    Option<Vec<String>>, Maybe, a => a, groups => groups.pop();
    Vec<Vec<String>>, Many, a => a, groups => std::mem::take(&mut groups);
    OsPair, One, a => a.raw_pair_value(true), os_path_pairs => os_pair(os_path_pairs.pop().unwrap());
    Option<OsPair>, Maybe, a => a.raw_pair_value(true), os_path_pairs => os_path_pairs.pop().map(os_pair);
    Vec<OsPair>, Many, a => a.raw_pair_value(true), os_path_pairs => os_path_pairs.drain(..).map(os_pair).collect();
}

fn os_pair((name, path): (String, Vec<u8>)) -> OsPair {
    (name, OsPath(path))
}

/// Declares a field. Words that a type accepts come from the type.
fn declare<T: Field>(s: &mut Spec, cmd: CmdId, field: &str, a: Attrs) {
    let mut a = T::attrs(a);
    a.choices = T::choices();
    s.arg(cmd, field, T::kind(), a);
}

/// `command! { Lens "lens" "What it does" { path: String = Attrs::positional(), } }`
macro_rules! command {
    ($(#[$doc:meta])* $t:ident $name:literal $about:literal {
        $($(#[$fdoc:meta])* $f:ident: $ft:ty = $a:expr,)*
    }) => {
        $(#[$doc])*
        #[derive(Debug, PartialEq)]
        struct $t {
            $($(#[$fdoc])* $f: $ft,)*
        }
        impl Command for $t {
            const NAME: &'static str = $name;
            const ABOUT: &'static str = $about;
            fn spec(s: &mut Spec, cmd: CmdId) {
                $(declare::<$ft>(s, cmd, stringify!($f), $a);)*
            }
            fn decode(m: &Matches, cmd: CmdId) -> Checked<$t> {
                Ok($t { $($f: <$ft as Field>::get(m, cmd, stringify!($f))?,)* })
            }
        }
    };
}

/// The same for subcommands, each with its aliases. The one without a name runs by default.
macro_rules! commands {
    ($(#[$doc:meta])* $t:ident $name:literal $about:literal {
        $($v:ident $vname:literal [$($alias:literal),*] $help:literal {
            $($f:ident: $ft:ty = $a:expr,)*
        })*
    }) => {
        $(#[$doc])*
        #[derive(Debug, PartialEq)]
        enum $t {
            $($v { $($f: $ft,)* },)*
        }
        impl Command for $t {
            const NAME: &'static str = $name;
            const ABOUT: &'static str = $about;
            fn spec(s: &mut Spec, cmd: CmdId) {
                $(
                    let _sub = if $vname.is_empty() {
                        s.default_sub(cmd, $help)
                    } else {
                        s.sub_aliased(cmd, $vname, &[$($alias),*], $help)
                    };
                    $(declare::<$ft>(s, _sub, stringify!($f), $a);)*
                )*
            }
            fn decode(m: &Matches, cmd: CmdId) -> Checked<$t> {
                let cmd = m.chosen(cmd);
                match m.spec.command_name(cmd) {
                    $($vname => Ok($t::$v {
                        $($f: <$ft as Field>::get(m, cmd, stringify!($f))?,)*
                    }),)*
                    name => panic!("unknown command {name}"),
                }
            }
        }
    };
}

/// A command made of shared options and subcommands, which all belong to the same command.
macro_rules! flattened {
    ($t:ident $name:literal $about:literal { $($f:ident: $ft:ty,)* }) => {
        #[derive(Debug, PartialEq)]
        struct $t {
            $($f: $ft,)*
        }
        impl Command for $t {
            const NAME: &'static str = $name;
            const ABOUT: &'static str = $about;
            fn spec(s: &mut Spec, cmd: CmdId) {
                $(<$ft as Command>::spec(s, cmd);)*
            }
            fn decode(m: &Matches, cmd: CmdId) -> Checked<$t> {
                Ok($t { $($f: <$ft as Command>::decode(m, cmd)?,)* })
            }
        }
    };
}

mod cli;
mod complete;
mod error;
mod help;
mod parse;
mod spec;

/// The spec of a command, under its own name when `name` is empty.
fn describe<T: Command>(name: &str) -> Spec {
    let name = if name.is_empty() { T::NAME } else { name };
    let mut s = Spec::new(name, T::ABOUT);
    T::spec(&mut s, ROOT);
    s
}

/// Matches words that are text. The spec is never freed, so that a result can stay on its own.
fn matches<S: AsRef<str>>(s: Spec, args: &[S]) -> Checked<Matches<'static>> {
    Box::leak(Box::new(s)).matches(args)
}
fn matches_bytes(s: Spec, args: &[Vec<u8>]) -> Checked<Matches<'static>> {
    Box::leak(Box::new(s)).matches_bytes(args)
}
/// Matches as on a system where paths have to be text as well.
fn matches_strict(s: Spec, args: &[Vec<u8>]) -> Checked<Matches<'static>> {
    let word = |i: usize| Word {
        bytes: &args[i],
        text: None,
    };
    let s = Box::leak(Box::new(s));
    s.run(args.len(), &word, false, &|_| None)
}
/// A result that is put together by hand.
fn assembled(s: &Spec, hits: Vec<Hit>, env: &[EnvVal]) -> Matches<'static> {
    let s = Box::leak(Box::new(s.clone()));
    Matches::new(s, hits, vec![0], env.to_vec())
}
/// Matches with these variables in the environment.
fn matches_env(s: Spec, args: &[&str], env: &[(&str, &str)]) -> Checked<Matches<'static>> {
    let args: Vec<Vec<u8>> = args.iter().map(|a| os(a)).collect();
    let value = |name: &str| {
        let var = env.iter().find(|v| v.0 == name);
        var.map(|v| v.1.to_string())
    };
    Box::leak(Box::new(s)).matches_env(&args, &value)
}

fn parse<T: Command>(args: &[impl AsRef<str>]) -> Checked<T> {
    parse_versioned("", "", args)
}
fn parse_versioned<T: Command>(name: &str, version: &str, args: &[impl AsRef<str>]) -> Checked<T> {
    T::decode(&matches(describe::<T>(name).version(version), args)?, ROOT)
}
fn parse_bytes<T: Command>(args: &[Vec<u8>]) -> Checked<T> {
    T::decode(&matches_bytes(describe::<T>(""), args)?, ROOT)
}

fn read<T: Value>(texts: &[&str]) -> Result<T, ValueError> {
    let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
    T::read(&texts)
}

/// `line` as words.
fn argv(line: &str) -> Vec<String> {
    if line.is_empty() {
        return Vec::new();
    }
    line.split(' ').map(String::from).collect()
}

fn os(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

fn operand(path: &str, after_double_dash: bool) -> RawOperand {
    RawOperand {
        path: path.into(),
        after_double_dash,
    }
}
/// The sentence with which an error starts.
fn head(text: impl AsRef<str>) -> String {
    let text = text.as_ref();
    let body = text.strip_prefix("error: ").unwrap_or(text);
    body.split("\n\n").next().unwrap_or("").into()
}
/// The sentence of an error, or `ok`.
fn says<T>(result: Checked<T>) -> String {
    match result {
        Ok(_) => "ok".into(),
        Err(u) => head(&u.message),
    }
}
/// What was printed instead of a result.
fn refused<T>(result: Checked<T>) -> Usage {
    match result {
        Ok(_) => panic!("the command line was accepted"),
        Err(u) => *u,
    }
}
/// The text of `--help` or `--version`.
fn info<T>(result: Checked<T>) -> String {
    let u = refused(result);
    assert_eq!(u.code, 0);
    u.message
}
fn error_of(u: &Usage) -> &ParseError {
    match &u.kind {
        UsageKind::Error(e) => e,
        kind => panic!("not an error: {kind:?}"),
    }
}

/// What a value was expected to be.
fn expected<T>(result: Result<T, ValueError>) -> String {
    result.map_or_else(|e| e.expected, |_| "ok".into())
}
const NONE: [&str; 0] = [];

/// The words that a shell offers.
struct Words(Vec<String>);

impl Words {
    fn of(s: &Spec, cmd: CmdId) -> Words {
        Words(s.complete_words(cmd))
    }
    fn contains(&self, word: &str) -> bool {
        self.0.iter().any(|w| w == word)
    }
}

/// Counts what the current thread allocates.
struct Counting;

thread_local! {
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// SAFETY: every call goes on to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        // SAFETY: the caller keeps the promises of `alloc`.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: `p` comes from `alloc`, which is the system allocator.
        unsafe { std::alloc::System.dealloc(p, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// How often `f` allocates.
fn allocations(f: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    f();
    ALLOCATIONS.get() - before
}

fn last(texts: &[String]) -> String {
    texts.last().cloned().unwrap_or_default()
}

fn env_val(name: &str, value: &str) -> EnvVal {
    EnvVal {
        name: name.into(),
        value: value.into(),
    }
}
