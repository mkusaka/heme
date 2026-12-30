//! `apps/bjq/builtins.blood`.
use crate::*;

/// Every builtin on a borrowed input, pushing produced values onto `out`.
pub(crate) fn builtin_into(
    ast: &mut Ast,
    b: Builtin,
    arg: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match arg {
        Some(value) => run_with_arg(ast, b, value, input, out),
        None => run_plain(ast, b, input, out),
    }
}

/// Every builtin on an owned input: `sort`, `unique`, `reverse`, `values`, `select`, `map` and
/// the `*_by` family consume or transform `input` in place without cloning.
pub(crate) fn builtin_owned_into(
    ast: &mut Ast,
    b: Builtin,
    arg: Option<NodeId>,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match arg {
        Some(value) => match b {
            Builtin::Select => select_by_owned_into(ast, value, input, out),
            Builtin::Map => map_by_owned_into(ast, value, input, out),
            Builtin::Walk => walk_owned_into(ast, value, input, out),
            Builtin::SortBy => by_key_owned_into(ast, value, input, ByMode::Sort, out),
            Builtin::UniqueBy => by_key_owned_into(ast, value, input, ByMode::Unique, out),
            Builtin::GroupBy => by_key_owned_into(ast, value, input, ByMode::Group, out),
            _ => {
                let err_opt: Option<Fault> = match 'try_1: {
                    match run_with_arg(ast, b, value, &input, out) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(err) => Some(err.clone()),
                };
                drop_value_iter(input);
                if let Some(err) = &err_opt {
                    return Err(err.clone());
                };
                Ok(())
            }
        },
        None => match b {
            Builtin::Values => {
                if matches!(input, Value::Null) {
                    drop_value_iter(input);
                    Ok(())
                } else {
                    out.push_grown(input);
                    Ok(())
                }
            }
            Builtin::Reverse => reverse_of_owned_into(input, out),
            Builtin::Sort => sorted_of_owned_into(input, false, out),
            Builtin::Unique => sorted_of_owned_into(input, true, out),
            _ => {
                let err_opt: Option<Fault> = match 'try_2: {
                    match run_plain(ast, b, &input, out) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(err) => Some(err.clone()),
                };
                drop_value_iter(input);
                if let Some(err) = &err_opt {
                    return Err(err.clone());
                };
                Ok(())
            }
        },
    }
}

pub(crate) fn run_plain(
    ast: &mut Ast,
    b: Builtin,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match b {
        Builtin::Tostream => tostream_into(ast, input, out),
        Builtin::Input => {
            let Some(value) = read_input(ast)? else {
                return Err(runtime("break"));
            };
            observe_value_depth(ast, &value);
            out.push_grown(value);
            Ok(())
        }
        Builtin::Inputs => {
            {
                while let Some(row) = read_input(ast)? {
                    observe_value_depth(ast, &row);
                    out.push_grown(row);
                }
            };
            Ok(())
        }
        Builtin::InputFilename => {
            if ast.site.name.is_empty() {
                out.push_grown(Value::Null);
                Ok(())
            } else {
                out.push_grown(Value::Str(ast.site.name.clone()));
                Ok(())
            }
        }
        Builtin::InputLineNumber => {
            out.push_grown(number_of(ast.site.line as f64));
            Ok(())
        }
        Builtin::Env => {
            out.push_grown(query_host::environment());
            Ok(())
        }
        Builtin::GetJqOrigin => {
            out.push_grown(Value::Str(query_host::origin()));
            Ok(())
        }
        Builtin::GetProgOrigin => {
            out.push_grown(Value::Str(if ast.program_origin.is_empty() {
                query_host::directory()
            } else {
                ast.program_origin.clone()
            }));
            Ok(())
        }
        Builtin::GetSearchList => {
            let mut paths = Vec::new();
            for name in search_paths(&ast.libraries, &Value::Null).iter() {
                paths.push_grown(Value::Str(name.to_str_lossy()));
            }
            out.push_grown(list_of(paths));
            Ok(())
        }
        Builtin::Modulemeta => match input {
            Value::Str(name) => {
                let meta = module_meta(&ast.libraries, name)?;
                out.push_grown(check_owned_depth_tracked(ast, meta, MAX_TREE_DEPTH)?);
                Ok(())
            }
            _ => Err(runtime("modulemeta input module name must be a string")),
        },
        Builtin::Length => length_into(input, out),
        Builtin::Utf8bytelength => match input {
            Value::Str(value) => {
                out.push_grown(Value::Number(Number {
                    text: u64_text(value.len() as u64),
                }));
                Ok(())
            }
            other => Err(runtime(&rt::text(&[
                &describe(other),
                &" only strings have UTF-8 byte length",
            ]))),
        },
        Builtin::Keys => keys_into(input, true, out),
        Builtin::KeysUnsorted => keys_into(input, false, out),
        Builtin::Values => {
            if !matches!(input, Value::Null) {
                out.push_grown(clone_value(input));
            };
            Ok(())
        }
        Builtin::Type => {
            out.push_grown(Value::Str(type_name(input)));
            Ok(())
        }
        Builtin::Empty => Ok(()),
        Builtin::Not => {
            out.push_grown(Value::Bool(!truthy(input)));
            Ok(())
        }
        Builtin::First => index_into(input, 0, false, out),
        Builtin::Last => index_into(input, -1, false, out),
        Builtin::Reverse => reverse_into(input, out),
        Builtin::Sort => sorted_into(input, false, out),
        Builtin::Unique => sorted_into(input, true, out),
        Builtin::Min => minmax_into(input, End::First, out),
        Builtin::Max => minmax_into(input, End::Last, out),
        Builtin::Add => add_into(input, out),
        Builtin::Tostring => {
            tostring_into(input, out);
            Ok(())
        }
        Builtin::Tonumber => tonumber_into(input, out),
        Builtin::Toboolean => toboolean_into(input, out),
        Builtin::Tojson => {
            out.push_grown(Value::Str(to_json_text(input)));
            Ok(())
        }
        Builtin::Fromjson => fromjson_into(ast, input, out),
        Builtin::AsciiDowncase => ascii_case_into(input, true, out),
        Builtin::AsciiUpcase => ascii_case_into(input, false, out),
        Builtin::ToEntries => entries_into(ast, input, out),
        Builtin::FromEntries => from_entries_into(input, out),
        Builtin::Transpose => transpose_into(ast, input, out),
        Builtin::Combinations => combinations_into(ast, input, None, out),
        Builtin::Error => Err(raise_error_value(ast, clone_value(input))),
        Builtin::Fromdate | Builtin::Fromdateiso8601 => fromdate_into(input, out),
        Builtin::Todate | Builtin::Todateiso8601 => todate_into(input, out),
        Builtin::Abs => abs_into(input, out),
        Builtin::Floor => floor_into(input, false, out),
        Builtin::Ceil => floor_into(input, true, out),
        Builtin::Round => round_into(input, out),
        Builtin::Explode => explode_into(input, out),
        Builtin::Implode => implode_into(input, out),
        Builtin::Trim => trim_into(input, TrimSide::Both, out),
        Builtin::Ltrim => trim_into(input, TrimSide::Left, out),
        Builtin::Rtrim => trim_into(input, TrimSide::Right, out),
        Builtin::Any => any_all_into(ast, None, None, input, false, out),
        Builtin::All => any_all_into(ast, None, None, input, true, out),
        Builtin::Flatten => {
            out.push_grown(flattened(input, -1.0)?);
            Ok(())
        }
        Builtin::Arrays => {
            type_select_into(TypePick::Arrays, input, out);
            Ok(())
        }
        Builtin::Objects => {
            type_select_into(TypePick::Objects, input, out);
            Ok(())
        }
        Builtin::Iterables => {
            type_select_into(TypePick::Iterables, input, out);
            Ok(())
        }
        Builtin::Booleans => {
            type_select_into(TypePick::Booleans, input, out);
            Ok(())
        }
        Builtin::Numbers => {
            type_select_into(TypePick::Numbers, input, out);
            Ok(())
        }
        Builtin::Normals => {
            type_select_into(TypePick::Normals, input, out);
            Ok(())
        }
        Builtin::Finites => {
            type_select_into(TypePick::Finites, input, out);
            Ok(())
        }
        Builtin::Strings => {
            type_select_into(TypePick::Strings, input, out);
            Ok(())
        }
        Builtin::Nulls => {
            type_select_into(TypePick::Nulls, input, out);
            Ok(())
        }
        Builtin::Scalars => {
            type_select_into(TypePick::Scalars, input, out);
            Ok(())
        }
        Builtin::Recurse => recurse_all_into(ast, None, None, input, out),
        Builtin::RecurseDown => recurse_all_into(ast, None, None, input, out),
        Builtin::LeafPaths => paths_into_values(ast, None, true, input, out),
        Builtin::Paths => paths_into_values(ast, None, false, input, out),
        Builtin::Builtins => {
            builtins_into(out);
            Ok(())
        }
        Builtin::HaveDecnum => {
            out.push_grown(Value::Bool(true));
            Ok(())
        }
        Builtin::HaveLiteralNumbers => {
            out.push_grown(Value::Bool(true));
            Ok(())
        }
        Builtin::Nan => {
            out.push_grown(number_of(f64::NAN));
            Ok(())
        }
        Builtin::Infinite => {
            out.push_grown(number_of(1.0 / 0.0));
            Ok(())
        }
        Builtin::Isnan | Builtin::Isinfinite | Builtin::Isfinite | Builtin::Isnormal => {
            predicate_into(b, input, out);
            Ok(())
        }
        Builtin::Erf
        | Builtin::Erfc
        | Builtin::Lgamma
        | Builtin::Gamma
        | Builtin::LgammaR
        | Builtin::Tgamma
        | Builtin::J0
        | Builtin::J1
        | Builtin::Y0
        | Builtin::Y1 => {
            ensure_number(input)?;
            out.push_grown(special_unary(b, as_f64(input)));
            Ok(())
        }
        Builtin::Frexp
        | Builtin::Modf
        | Builtin::Acosh
        | Builtin::Asinh
        | Builtin::Atanh
        | Builtin::Cosh
        | Builtin::Sinh
        | Builtin::Tanh
        | Builtin::Exp10
        | Builtin::Expm1
        | Builtin::Log1p
        | Builtin::Logb
        | Builtin::Nearbyint
        | Builtin::Rint
        | Builtin::Significand => {
            ensure_number(input)?;
            out.push_grown(extra_unary(b, as_f64(input))?);
            Ok(())
        }
        Builtin::Fabs
        | Builtin::Trunc
        | Builtin::Sqrt
        | Builtin::Cbrt
        | Builtin::Log
        | Builtin::Log2
        | Builtin::Log10
        | Builtin::Exp
        | Builtin::Exp2
        | Builtin::Sin
        | Builtin::Cos
        | Builtin::Tan
        | Builtin::Asin
        | Builtin::Acos
        | Builtin::Atan => math_unary_into(b, input, out),
        Builtin::Debug => debug_into(ast, None, input, out),
        Builtin::Stderr => {
            stderr_into(ast, input, out);
            Ok(())
        }
        Builtin::Halt => Err(halt_fault("0")),
        Builtin::HaltError => {
            let text: Str = halt_error_text_of(input);
            if !text.is_empty() {
                queue_diag(ast, &text);
            }
            Err(halt_fault("5"))
        }
        Builtin::Now => {
            now_into(out);
            Ok(())
        }
        Builtin::Gmtime | Builtin::Localtime => gmtime_into(b, input, out),
        Builtin::Mktime => mktime_into(input, out),
        _ => Err(runtime("this builtin needs an argument")),
    }
}

pub(crate) fn run_with_arg(
    ast: &mut Ast,
    b: Builtin,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match b {
        Builtin::Select => select_by_into(ast, arg, input, out),
        Builtin::Map => map_by_into(ast, arg, input, out),
        Builtin::MapValues => map_values_into(ast, arg, input, out),
        Builtin::SortBy => by_key_into(ast, arg, input, ByMode::Sort, out),
        Builtin::UniqueBy => by_key_into(ast, arg, input, ByMode::Unique, out),
        Builtin::GroupBy => by_key_into(ast, arg, input, ByMode::Group, out),
        Builtin::MinBy => minmax_by_into(ast, arg, input, End::First, out),
        Builtin::MaxBy => minmax_by_into(ast, arg, input, End::Last, out),
        // `first(f)` is jq's `limit(1; f)`: one cap, one stopping rule, one implementation.
        Builtin::First => first_by_into(ast, arg, input, out),
        Builtin::Last => stream_item(ast, arg, input, StreamPick::Last, out),
        Builtin::Walk => walk_by_into(ast, arg, input, out),
        Builtin::Combinations => combinations_by_into(ast, arg, input, out),
        Builtin::Isempty => isempty_by_into(ast, arg, input, out),
        Builtin::Repeat => repeat_by_into(ast, arg, input, out),
        Builtin::Any => any_all_into(ast, None, Some(arg), input, false, out),
        Builtin::All => any_all_into(ast, None, Some(arg), input, true, out),
        Builtin::WithEntries => with_entries_into(ast, arg, input, out),
        Builtin::InStream => in_stream_into(ast, arg, None, input, out),
        Builtin::IndexStream => index_stream_into(ast, None, arg, input, out),
        Builtin::Path => named_paths_into(ast, arg, input, out),
        Builtin::Pick => pick_into(ast, arg, input, out),
        Builtin::Recurse => recurse_all_into(ast, Some(arg), None, input, out),
        Builtin::Paths => paths_into_values(ast, Some(arg), false, input, out),
        Builtin::Debug => debug_into(ast, Some(arg), input, out),
        Builtin::HaltError => {
            let mut codes: Vec<Value> = Vec::new();
            eval_limited_buf(ast, arg, input, Some(1), &mut codes)?;
            if !codes.is_empty() {
                let code: Str = halt_code_text(input, &codes[0])?;
                let text: Str = halt_error_text_of(input);
                if !text.is_empty() {
                    queue_diag(ast, &text);
                }
                return Err(halt_fault(&code));
            };
            Ok(())
        }
        Builtin::Add => add_by_into(ast, arg, input, out),
        Builtin::TruncateStream | Builtin::Fromstream => events_into(ast, b, arg, input, out),
        Builtin::Error => error_by_into(ast, arg, input, out),
        _ => {
            if lhs_atom_frame_pure(ast, arg) {
                let got = with_borrowed_atom(ast, arg, input, |av| -> Result<_, Fault> {
                    Ok(Some(apply_one(b, input, av)?))
                })
                .map_err(|e| match e {
                    rt::OneOf2::A(e) => e,
                    rt::OneOf2::B(e) => e,
                })?;
                if let Some(res) = got {
                    out.push_grown(res);
                }
                return Ok(());
            }
            let mut values = Vec::new();
            eval_into(ast, arg, input, &mut values)?;
            for i in 0..values.len() as u64 {
                out.push_grown(apply_one(b, input, &values[i as usize])?);
            }
            Ok(())
        }
    }
}

/// Whether `op` is an ordinary one-argument builtin handled by [[apply_one]].
#[inline]
pub(crate) fn is_value_arg_builtin(op: Builtin) -> bool {
    matches!(
        op,
        Builtin::Has
            | Builtin::In
            | Builtin::Contains
            | Builtin::Inside
            | Builtin::Ltrimstr
            | Builtin::Rtrimstr
            | Builtin::Trimstr
            | Builtin::Startswith
            | Builtin::Endswith
            | Builtin::Split
            | Builtin::Format
            | Builtin::Getpath
            | Builtin::Delpaths
            | Builtin::Nth
            | Builtin::Join
            | Builtin::Bsearch
            | Builtin::Indices
            | Builtin::Index
            | Builtin::Rindex
            | Builtin::Strptime
            | Builtin::Strftime
            | Builtin::Strflocaltime
            | Builtin::Flatten
    )
}

/// Whether `op` is a pure one-argument builtin handled by [[apply_one_pure]] without `QueryHost`.
#[inline]
pub(crate) fn is_pure_value_arg_builtin(op: Builtin) -> bool {
    is_value_arg_builtin(op) && !matches!(op, Builtin::Strftime | Builtin::Strflocaltime)
}

/// Ordinary one-argument functions apply to a single argument value.
/// A generator argument resumes this very same operation in `apply_argument`;
/// no function needs its own collector or a second streaming implementation.
pub(crate) fn apply_one(op: Builtin, input: &Value, arg: &Value) -> Result<Value, Fault> {
    if is_pure_value_arg_builtin(op) {
        return apply_one_pure(op, input, arg);
    }
    if is_value_arg_builtin(op) {
        return time_apply(op, input, arg);
    }
    Err(runtime("internal: invalid value argument"))
}

/// Pure subset of [[apply_one]] (every value-argument builtin except `strftime`/`strflocaltime`).
pub(crate) fn apply_one_pure(op: Builtin, input: &Value, arg: &Value) -> Result<Value, Fault> {
    match op {
        Builtin::Has => Ok(Value::Bool(has_single(input, arg)?)),
        Builtin::In => Ok(Value::Bool(has_single(arg, input)?)),
        Builtin::Contains => Ok(Value::Bool(contains_single(input, arg)?)),
        Builtin::Inside => Ok(Value::Bool(contains_single(arg, input)?)),
        Builtin::Ltrimstr | Builtin::Rtrimstr | Builtin::Trimstr => trimstr_apply(op, input, arg),
        Builtin::Startswith | Builtin::Endswith | Builtin::Split => {
            if let Value::Str(s) = input
                && let Value::Str(t) = arg
            {
                if matches!(op, Builtin::Split) {
                    return Ok(split_to_list(s, t));
                }
                return Ok(Value::Bool(if matches!(op, Builtin::Startswith) {
                    s.starts_with(&**t)
                } else {
                    s.ends_with(&**t)
                }));
            }
            if matches!(op, Builtin::Split) {
                return Err(runtime("split input and separator must be strings"));
            }
            let name = builtin_name(op);
            Err(runtime(&rt::text(&[&name, &"() requires string inputs"])))
        }
        Builtin::Format => format_value(input, arg),
        Builtin::Getpath => get_path_value(input, arg),
        Builtin::Delpaths => remove_paths(input, arg),
        Builtin::Nth => subscript(input, arg),
        Builtin::Join => join_value(input, arg),
        Builtin::Bsearch => bsearch(input, arg),
        Builtin::Indices | Builtin::Index | Builtin::Rindex => search_value(op, input, arg),
        Builtin::Strptime => parse_time(input, arg),
        Builtin::Flatten => flattened(input, flatten_depth(input, arg)?),
        _ => Err(runtime("internal: invalid value argument")),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ByMode {
    Sort,
    Unique,
    Group,
}

pub(crate) fn value_noun(v: &Value) -> Str {
    match v {
        Value::Null => Str::lit("null"),
        Value::Bool(..) => Str::lit("a boolean"),
        Value::Number(..) => Str::lit("a number"),
        Value::Str(..) => Str::lit("a string"),
        Value::List(..) => Str::lit("an array"),
        Value::Object { .. } => Str::lit("an object"),
    }
}

pub(crate) fn split_to_list(s: &str, sep: &str) -> Value {
    let mut out: Vec<Value> = Vec::new();
    if s.is_empty() {
        return Value::List(out);
    }
    if sep.is_empty() {
        buf_reserve(&mut out, s.len() as u64);
        let mut i: u64 = 0;
        while i < s.len() as u64 {
            let w: u64 = rt::text::scalar_len(s.as_bytes()[i as usize]);
            let end: u64 = if i + w < s.len() as u64 {
                i + w
            } else {
                s.len() as u64
            };
            out.push_grown(Value::Str(Str::from(&s[i as usize..end as usize])));
            i = end;
        }
        return Value::List(out);
    }
    let mut parts: Vec<Str> = rt::text::split(s, sep);
    let n: u64 = parts.len() as u64;
    buf_reserve(&mut out, n);
    for i in 0..n {
        out.push_grown(Value::Str(std::mem::replace(
            &mut parts[i as usize],
            Str::new(),
        )));
    }
    Value::List(out)
}

pub(crate) fn entry_obj(key: Value, val: Value) -> Value {
    let mut k: Vec<Str> = Vec::new();
    buf_reserve(&mut k, 2);
    let mut v: Vec<Value> = Vec::new();
    buf_reserve(&mut v, 2);
    k.push_grown(Str::lit("key"));
    v.push_grown(key);
    k.push_grown(Str::lit("value"));
    v.push_grown(val);
    object_of(k, v)
}

// ---------------------------------------------------------------- arithmetic
pub(crate) fn value_add(a: &Value, b: &Value) -> Result<Value, Fault> {
    match a {
        Value::Null => Ok(clone_value(b)),
        Value::Number(av) => match b {
            Value::Null => Ok(clone_value(a)),
            Value::Number(bv) => match int_text_sum(&av.text, &bv.text, false) {
                Some(exact) => Ok(exact),
                None => Ok(number_of(text_f64(&av.text) + text_f64(&bv.text))),
            },
            _ => Err(arithmetic_fault(a, b, "added")),
        },
        Value::Str(av) => match b {
            Value::Null => Ok(clone_value(a)),
            Value::Str(bv) => Ok(Value::Str(rt::str_concat(av, bv))),
            _ => Err(arithmetic_fault(a, b, "added")),
        },
        Value::List(ai) => match b {
            Value::Null => Ok(clone_value(a)),
            Value::List(bi) => {
                let mut out: Vec<Value> = Vec::new();
                buf_reserve(&mut out, ai.len() as u64 + bi.len() as u64);
                for i in 0..ai.len() as u64 {
                    out.push_grown(clone_value(&ai[i as usize]));
                }
                for i in 0..bi.len() as u64 {
                    out.push_grown(clone_value(&bi[i as usize]));
                }
                Ok(Value::List(out))
            }
            _ => Err(arithmetic_fault(a, b, "added")),
        },
        Value::Object { .. } => match b {
            Value::Null => Ok(clone_value(a)),
            Value::Object { .. } => Ok(merge_objects(a, b)),
            _ => Err(arithmetic_fault(a, b, "added")),
        },
        Value::Bool(..) => match b {
            Value::Null => Ok(clone_value(a)),
            _ => Err(arithmetic_fault(a, b, "added")),
        },
    }
}

/// `a + b` that keeps `a`'s buffer instead of copying it: an array's items are appended to it,
/// an object's members merged into it, and a string or number added the way `value_add` does.
/// A `reduce` accumulator is the one owner of `a`, so this is where `reduce ... (. + [x])` stops
/// being quadratic.
pub(crate) fn value_add_owned(mut a: Value, mut b: Value) -> Result<Value, Fault> {
    if matches!(a, Value::Null) {
        return Ok(b);
    }
    if matches!(b, Value::Null) {
        return Ok(a);
    }
    // Append directly into an owned left string (e.g. `reduce .[] as $x (""; . + $x)`) instead of
    // reallocating via `av.concat(bv)` on every step.
    if matches!(a, Value::Str(_)) {
        if matches!(b, Value::Str(_)) {
            let Value::Str(left) = &mut a else {
                return Ok(Value::Null);
            };
            let mut left = rt::deep::take(left);
            let Value::Str(right) = &mut b else {
                return Ok(Value::Str(left));
            };
            let right = rt::deep::take(right);
            if !right.is_empty() {
                left.push_str(&right);
            }
            return Ok(Value::Str(left));
        }
        return value_add(&a, &b);
    }
    // Every remaining non-list/non-object sum goes through `value_add`, checked before the match so
    // no arm borrows `a` a second time.
    if !matches!(a, Value::List(_)) && !matches!(a, Value::Object(_)) {
        return value_add(&a, &b);
    }
    if kind_rank(&a) != kind_rank(&b) {
        return Err(arithmetic_fault(&a, &b, "added"));
    }
    if matches!(a, Value::List(_))
        && let Value::List(more) = &b
        && more.is_empty()
    {
        return Ok(a);
    }
    if matches!(a, Value::Object(_))
        && let Value::Object(JsonObj {
            keys: more_keys, ..
        }) = &b
        && more_keys.is_empty()
    {
        return Ok(a);
    }
    match &mut a {
        Value::List(items) => {
            let items = rt::deep::take(items);
            match &mut b {
                Value::List(more) => {
                    let more = rt::deep::take(more);
                    let mut out: Vec<Value> = items;
                    move_buf_into(more, &mut out);
                    Ok(list_of(out))
                }
                _ => Err(runtime("Invalid add operands")),
            }
        }
        Value::Object(aobj) => {
            let aobj = rt::deep::take(aobj);
            match &mut b {
                Value::Object(bobj) => {
                    let bobj = rt::deep::take(bobj);
                    let mut acc: ObjAccum = ObjAccum::from_json_obj(aobj);
                    let more_keys = bobj.keys;
                    let mut more_values = bobj.values;
                    for i in 0..more_keys.len() as u64 {
                        acc.set(&more_keys[i as usize], take_slot_null(&mut more_values, i));
                    }
                    drop_value_iter(list_of(more_values));
                    Ok(acc.into_value())
                }
                _ => Err(runtime("Invalid add operands")),
            }
        }
        // The shape check above lets only these two through.
        _ => Err(runtime("internal: a scalar reached the owned add")),
    }
}

/// Parses a plain or computed (`+`-prefixed) JSON integer within `[-EXACT_INT_MAX, EXACT_INT_MAX]`
/// (`±2^53`), where `f64` representation is exact so literal and computed forms agree with `i64`
/// equality under `number_eq`.
#[inline]
pub(crate) fn exact_int_key(text: &str) -> Option<i64> {
    let body: &str = if !text.is_empty() && text.as_bytes()[0] == 43 {
        &text[1..text.len()]
    } else {
        text
    };
    match canon_i64_text(body) {
        Some(n) if n >= -EXACT_INT_MAX && n <= EXACT_INT_MAX => Some(n),
        _ => None,
    }
}

pub(crate) fn value_sub(a: &Value, b: &Value) -> Result<Value, Fault> {
    match a {
        Value::Number(av) => match b {
            Value::Number(bv) => match int_text_sum(&av.text, &bv.text, true) {
                Some(exact) => Ok(exact),
                None => Ok(number_of(text_f64(&av.text) - text_f64(&bv.text))),
            },
            _ => Err(arithmetic_fault(a, b, "subtracted")),
        },
        Value::List(ai) => match b {
            Value::List(bi) => {
                let mut out: Vec<Value> = Vec::new();
                buf_reserve(&mut out, ai.len() as u64);
                if bi.is_empty() {
                    for i in 0..ai.len() as u64 {
                        out.push_grown(clone_value(&ai[i as usize]));
                    }
                    return Ok(Value::List(out));
                }
                if bi.len() as u64 >= OBJ_MAP_THRESHOLD && ai.len() as u64 >= OBJ_MAP_THRESHOLD {
                    let mut all_scalar: bool = true;
                    let mut has_null: bool = false;
                    let mut has_false: bool = false;
                    let mut has_true: bool = false;
                    let mut str_count: u64 = 0;
                    let mut int_count: u64 = 0;
                    for k in 0..bi.len() as u64 {
                        match &bi[k as usize] {
                            Value::Null => {
                                has_null = true;
                            }
                            Value::Bool(bv) => {
                                if *bv {
                                    has_true = true;
                                } else {
                                    has_false = true;
                                }
                            }
                            Value::Str(..) => {
                                str_count += 1;
                            }
                            Value::Number(nv) => {
                                if matches!(exact_int_key(&nv.text), Some(_)) {
                                    int_count += 1;
                                } else {
                                    all_scalar = false;
                                    break;
                                }
                            }
                            Value::List(..) | Value::Object(_) => {
                                all_scalar = false;
                                break;
                            }
                        }
                    }
                    if all_scalar {
                        let mut strs: Map<Str, bool> =
                            rt::Map::<Str, bool>::with_capacity(str_count * 2);
                        let mut ints: Set<i64> = rt::Set::<i64>::with_capacity(int_count * 2);
                        for k in 0..bi.len() as u64 {
                            match &bi[k as usize] {
                                Value::Str(s) => strs.insert_str_view(s, true),
                                Value::Number(nv) => {
                                    if let Some(n) = exact_int_key(&nv.text) {
                                        let _ = ints.insert(n);
                                    }
                                }
                                _ => {}
                            }
                        }
                        for i in 0..ai.len() as u64 {
                            let el = &ai[i as usize];
                            let drop: bool = match el {
                                Value::Null => has_null,
                                Value::Bool(bv) => {
                                    if *bv {
                                        has_true
                                    } else {
                                        has_false
                                    }
                                }
                                Value::Str(s) => {
                                    str_count > 0 && matches!(strs.lookup_str(s), Some(_))
                                }
                                Value::Number(nv) => {
                                    if int_count == 0 {
                                        false
                                    } else {
                                        match exact_int_key(&nv.text) {
                                            Some(n) => ints.contains(&n),
                                            _ => {
                                                // Non-canonical / float / |n| > 2^53: preserve exact `number_eq` semantics.
                                                'find_15: {
                                                    for k in 0..bi.len() as u64 {
                                                        if let Value::Number(bv) = &bi[k as usize]
                                                            && number_eq(&nv.text, &bv.text)
                                                        {
                                                            break 'find_15 true;
                                                        }
                                                    }
                                                    false
                                                }
                                            }
                                        }
                                    }
                                }
                                Value::List(..) | Value::Object(_) => false,
                            };
                            if !drop {
                                out.push_grown(clone_value(el));
                            }
                        }
                        return Ok(Value::List(out));
                    }
                }
                for i in 0..ai.len() as u64 {
                    let mut drop: bool = false;
                    for k in 0..bi.len() as u64 {
                        if value_eq(&ai[i as usize], &bi[k as usize]) {
                            drop = true;
                            break;
                        }
                    }
                    if !drop {
                        out.push_grown(clone_value(&ai[i as usize]));
                    }
                }
                Ok(Value::List(out))
            }
            _ => Err(arithmetic_fault(a, b, "subtracted")),
        },
        _ => Err(arithmetic_fault(a, b, "subtracted")),
    }
}

/// Multiplies two owned values, merging objects in place via [[deep_merge_owned]].
pub(crate) fn value_mul_owned(a: Value, b: Value) -> Result<Value, Fault> {
    if matches!(a, Value::Object(_)) && matches!(b, Value::Object(_)) {
        return Ok(deep_merge_owned(a, b));
    }
    value_mul(&a, &b)
}

/// Multiplies an owned LHS by a borrowed RHS, merging objects in place via [[deep_merge_at]]
/// without cloning `b` (including on type mismatch).
pub(crate) fn value_mul_owned_borrowed(a: Value, b: &Value) -> Result<Value, Fault> {
    if matches!(a, Value::Object(_)) && matches!(b, Value::Object(_)) {
        return Ok(deep_merge_at(a, b, 0));
    }
    value_mul(&a, b)
}

pub(crate) fn value_mul(a: &Value, b: &Value) -> Result<Value, Fault> {
    match a {
        Value::Number(av) => match b {
            Value::Number(bv) => Ok(int_text_mul(&av.text, &bv.text)
                .unwrap_or_else(|| number_of(text_f64(&av.text) * text_f64(&bv.text)))),
            Value::Str(bv) => repeat_str(bv, text_f64(&av.text)),
            _ => Err(arithmetic_fault(a, b, "multiplied")),
        },
        Value::Str(av) => match b {
            Value::Number(bv) => repeat_str(av, text_f64(&bv.text)),
            _ => Err(arithmetic_fault(a, b, "multiplied")),
        },
        Value::Object { .. } => match b {
            Value::Object { .. } => Ok(deep_merge(a, b)),
            _ => Err(arithmetic_fault(a, b, "multiplied")),
        },
        _ => Err(arithmetic_fault(a, b, "multiplied")),
    }
}

pub(crate) fn value_div(a: &Value, b: &Value) -> Result<Value, Fault> {
    match a {
        Value::Number(av) => match b {
            Value::Number(bv) => {
                let y: f64 = text_f64(&bv.text);
                if y == 0.0 {
                    return Err(arithmetic_fault(
                        a,
                        b,
                        "divided because the divisor is zero",
                    ));
                }
                Ok(number_of(text_f64(&av.text) / y))
            }
            _ => Err(arithmetic_fault(a, b, "divided")),
        },
        Value::Str(av) => match b {
            Value::Str(bv) => Ok(split_to_list(av, bv)),
            _ => Err(arithmetic_fault(a, b, "divided")),
        },
        _ => Err(arithmetic_fault(a, b, "divided")),
    }
}

/// Saturates a non-NaN `f64` into `[i64.MIN, i64.MAX]` before `to_i64()` so huge floats and
/// infinities never trigger LLVM `fptosi` poison and match jq 1.7's `intmax_t` `%` saturation.
pub(crate) fn f64_mod_i64(v: f64) -> i64 {
    if v >= 9223372036854775808.0 {
        return 9223372036854775807;
    }
    if v <= -9223372036854775808.0 {
        return 0 - 9223372036854775807 - 1;
    }
    v as i64
}

pub(crate) fn value_mod(a: &Value, b: &Value) -> Result<Value, Fault> {
    if matches!(a, Value::Number(_)) && matches!(b, Value::Number(_)) {
        // jq 1.7 returns NaN (type "number", prints as null) for NaN operands, truncates finite
        // sides to `intmax_t` (so zero remainder is always `0`, never `-0`), and yields `0` for
        // `i64.MIN % -1`.
        let x: f64 = as_f64(a);
        let y: f64 = as_f64(b);
        if x.is_nan() || y.is_nan() {
            return Ok(number_of(f64::NAN));
        }
        let d: i64 = f64_mod_i64(y);
        if d == 0 {
            return Err(arithmetic_fault(
                a,
                b,
                "divided (remainder) because the divisor is zero",
            ));
        }
        let n: i64 = f64_mod_i64(x);
        let r: i64 = if d == -1 { 0 } else { n % d };
        return Ok(number_of(r as f64));
    }
    Err(arithmetic_fault(a, b, "divided (remainder)"))
}

/// How large a repeated string may grow before it is refused (`INT32_MAX`, matching jq 1.7's
/// `"Repeat string result too long"` on `"a" * 2147483648` and `"ab" * 1073741824`).
pub(crate) const REPEAT_LIMIT: u64 = 2147483647;

/// `s * n`: jq answers null for a negative multiplier, keeps zero and the empty string free, and
/// refuses a result past `REPEAT_LIMIT`. Uses `std.text.repeat` (word fill / doubling copy).
pub(crate) fn repeat_str(s: &str, times: f64) -> Result<Value, Fault> {
    if times.is_nan() || times < 0.0 {
        return Ok(Value::Null);
    }
    if s.is_empty() || times < 1.0 {
        return Ok(Value::Str(Str::new()));
    }
    if times >= 9223372036854775808.0 {
        return Err(runtime("Repeat string result too long"));
    }
    let count: u64 = times as i64 as u64;
    if count > REPEAT_LIMIT / s.len() as u64 {
        return Err(runtime("Repeat string result too long"));
    }
    Ok(Value::Str(rt::text::repeat(s, count)))
}

/// jq's object `+`: the right side's members replace the left's in place, new keys join at the
/// end; O(M + N) via `ObjAccum`.
pub(crate) fn merge_objects(a: &Value, b: &Value) -> Value {
    let mut acc: ObjAccum = ObjAccum::from_value(a);
    match b {
        Value::Object(JsonObj { keys, values, .. }) => {
            for i in 0..keys.len() as u64 {
                acc.set(&keys[i as usize], clone_value(&values[i as usize]));
            }
        }
        _ => {}
    }
    acc.into_value()
}

#[derive(Debug)]
pub(crate) struct MergeFrame {
    pub acc: ObjAccum,
    pub bk: Vec<Str>,
    pub bv: Vec<Value>,
    pub at: u64,
    pub slot: u64,
}

pub(crate) fn merge_frame_of(
    acc: ObjAccum,
    bk: Vec<Str>,
    bv: Vec<Value>,
    at: u64,
    slot: u64,
) -> MergeFrame {
    MergeFrame {
        acc,
        bk,
        bv,
        at,
        slot,
    }
}

pub(crate) fn accum_of_owned(v: Value) -> ObjAccum {
    take_object_accum(v)
}

#[derive(Debug)]
pub(crate) enum MergeStep {
    Done(Value),
    Descend { a: Value, b: Value },
}

pub(crate) fn merge_scan_rhs(
    acc: ObjAccum,
    keys: Vec<Str>,
    values: Vec<Value>,
    start_at: u64,
    stack: &mut Vec<MergeFrame>,
) -> MergeStep {
    let mut a = acc;
    let bk = keys;
    let mut bv = values;
    let mut idx = start_at;
    while idx < bk.len() as u64 {
        let key = &bk[idx as usize];
        let incoming = take_slot_null(&mut bv, idx);
        idx += 1;
        match a.find_pos(key) {
            Some(pos) => {
                if matches!(a.values[pos as usize], Value::Object(_))
                    && matches!(incoming, Value::Object(_))
                {
                    let existing = take_slot(&mut a.values, pos);
                    stack.push_grown(merge_frame_of(a, bk, bv, idx, pos));
                    return MergeStep::Descend {
                        a: existing,
                        b: incoming,
                    };
                } else {
                    let old = take_slot(&mut a.values, pos);
                    drop_value_iter(old);
                    put_slot(&mut a.values, pos, incoming);
                }
            }
            None => a.set(key, incoming),
        }
    }
    MergeStep::Done(a.into_value())
}

pub(crate) fn deep_merge_owned(a: Value, b: Value) -> Value {
    if matches!(a, Value::Object(_))
        && let Value::Object(JsonObj { keys, .. }) = &b
        && keys.is_empty()
    {
        return a;
    }
    let mut stack: Vec<MergeFrame> = Vec::new();
    let mut cur_a = a;
    let mut cur_b = b;
    loop {
        let acc = accum_of_owned(cur_a);
        cur_a = Value::Null;
        let step: MergeStep = match &mut cur_b {
            Value::Object(bobj) => {
                let bobj = rt::deep::take(bobj);
                let rk = bobj.keys;
                let rv = bobj.values;
                merge_scan_rhs(acc, rk, rv, 0, &mut stack)
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Str(_) | Value::List(_) => {
                MergeStep::Done(acc.into_value())
            }
        };
        cur_b = Value::Null;
        let mut merged = match step {
            MergeStep::Descend {
                a: next_a,
                b: next_b,
            } => {
                cur_a = next_a;
                cur_b = next_b;
                continue;
            }
            MergeStep::Done(val) => val,
        };
        let mut stepped = false;
        while !stack.is_empty() {
            let top = stack.pop().expect("pop of an empty buffer");
            let mut parent_acc = top.acc;
            let bk = top.bk;
            let bv = top.bv;
            put_slot(&mut parent_acc.values, top.slot, merged);
            if top.at >= bk.len() as u64 {
                merged = parent_acc.into_value();
                continue;
            }
            match merge_scan_rhs(parent_acc, bk, bv, top.at, &mut stack) {
                MergeStep::Descend {
                    a: next_a,
                    b: next_b,
                } => {
                    cur_a = next_a;
                    cur_b = next_b;
                    merged = Value::Null;
                    stepped = true;
                    break;
                }
                MergeStep::Done(val) => {
                    merged = val;
                }
            }
        }
        if !stepped {
            return merged;
        }
    }
}

pub(crate) fn deep_merge_at(a: Value, b: &Value, depth: u64) -> Value {
    if matches!(a, Value::Object(_))
        && let Value::Object(JsonObj { keys, .. }) = b
        && keys.is_empty()
    {
        return a;
    }
    if depth >= 4 {
        return deep_merge_owned(a, b.clone());
    }
    let mut acc = take_object_accum(a);
    match b {
        Value::Object(JsonObj { keys, values, .. }) => {
            for i in 0..keys.len() as u64 {
                let key = &keys[i as usize];
                let incoming = &values[i as usize];
                match acc.find_pos(key) {
                    Some(pos) => {
                        if matches!(acc.values[pos as usize], Value::Object(_))
                            && matches!(incoming, Value::Object(_))
                        {
                            let existing = take_slot(&mut acc.values, pos);
                            let merged = deep_merge_at(existing, incoming, depth + 1);
                            put_slot(&mut acc.values, pos, merged);
                        } else {
                            acc.values[pos as usize] = incoming.clone();
                        }
                    }
                    None => acc.set(key, incoming.clone()),
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Str(_) | Value::List(_) => {}
    }
    acc.into_value()
}

/// jq's object `*`: objects merge key by key, and two objects under the same key merge again;
/// O(M + N) per level via `ObjAccum`.
pub(crate) fn deep_merge(a: &Value, b: &Value) -> Value {
    deep_merge_at(a.clone(), b, 0)
}
