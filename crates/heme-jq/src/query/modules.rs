//! `apps/bjq/query/modules.blood`.
use crate::*;

/// The search path exposed by get_search_list is also the one used for
/// import, include, and modulemeta. Expansion is deferred until lookup.
pub(crate) const DEFAULT_LIBRARIES: [&str; 3] = ["~/.jq", "$ORIGIN/../lib/jq", "$ORIGIN/../lib"];

#[derive(Debug)]
pub(crate) struct ModuleFile {
    pub(crate) path: OsPath,
    pub(crate) text: Str,
}

#[derive(Debug)]
pub(crate) struct Import {
    pub(crate) path: Str,
    pub(crate) alias: Str,
    pub(crate) data: bool,
    pub(crate) options: Value,
}

#[derive(Debug)]
pub(crate) struct Header {
    pub(crate) meta: Value,
    pub(crate) dependencies: Vec<Import>,
}

pub(crate) fn qualified_name(p: &mut Parser) -> Result<Str, Fault> {
    let start = p.at;
    let _ = p.word();
    while p.peek() == b':' && p.peek_at(1) == b':' {
        p.at += 2;
        if !is_word_start(p.peek()) {
            return Err(unexpected(p, ", expecting IDENT"));
        }
        let _ = p.word();
    }
    Ok(Str::from(&p.src[start as usize..p.at as usize]))
}

/// Metadata is data. Never run a filter (or read input) to obtain it.
pub(crate) fn metadata_value(p: &Parser, id: NodeId, start: u64) -> Result<Value, Fault> {
    match &p.nodes[id.raw as usize] {
        Node::Literal(value) => Ok(value.clone()),
        Node::Negate(operand) => {
            let v = metadata_value(p, *operand, start)?;
            let Value::Number(n) = &v else {
                return Err(compile_at(p, start, "Module metadata must be constant"));
            };
            Ok(negated_number(&n.text))
        }
        Node::Object(entries) => {
            let mut obj = ObjAccum::new();
            for e in entries.iter() {
                let Key::Name(text) = &e.key else {
                    return Err(compile_at(p, start, "Module metadata must be constant"));
                };
                obj.set(text, metadata_value(p, e.value, start)?);
            }
            Ok(obj.into_value())
        }
        Node::Array(body) => {
            let mut items = Vec::new();
            let mut todo: Vec<NodeId> = Vec::new();
            if let Some(expr) = *body {
                todo.push_grown(expr);
            }
            while !todo.is_empty() {
                let item = todo.pop().expect("pop of an empty buffer");
                if let Node::Comma { left, right } = &p.nodes[item.raw as usize] {
                    todo.push_grown(*right);
                    todo.push_grown(*left);
                } else {
                    items.push_grown(metadata_value(p, item, start)?);
                }
            }
            Ok(list_of(items))
        }
        _ => Err(compile_at(p, start, "Module metadata must be constant")),
    }
}

pub(crate) fn module_options(p: &mut Parser, start: u64) -> Result<Value, Fault> {
    p.skip();
    if p.eat(b';') {
        return Ok(ObjAccum::new().into_value());
    }
    let saved = p.nodes.len() as u64;
    let id = parse_primary(p)?;
    let options = metadata_value(p, id, start)?;
    p.nodes.truncate(saved as usize);
    if !matches!(options, Value::Object(_)) {
        return Err(compile_at(p, start, "Module metadata must be an object"));
    }
    p.skip();
    p.expect(b';')?;
    Ok(options)
}

pub(crate) fn module_header(p: &mut Parser) -> Result<Header, Fault> {
    p.skip();
    let first = p.at;
    let meta = if p.eat_word("module") {
        module_options(p, first)?
    } else {
        ObjAccum::new().into_value()
    };
    let mut dependencies: Vec<Import> = Vec::new();
    loop {
        p.skip();
        let start = p.at;
        let named = p.eat_word("import");
        if !named && !p.eat_word("include") {
            break;
        }
        p.skip();
        let quote = p.at;
        if p.peek() != b'"' {
            return Err(unexpected(p, ", expecting FORMAT or QQSTRING_START"));
        }
        let purpose = p.purpose;
        p.purpose = Purpose::Inspect;
        let ParsedStr::Plain(text) = p.parse_string(None)? else {
            return Err(compile_at(p, quote, "Import path must be constant"));
        };
        p.purpose = purpose;
        p.skip();
        let mut data = false;
        let alias = if named {
            if !p.eat_word("as") {
                return Err(unexpected(p, ", expecting as"));
            }
            p.skip();
            data = p.eat(b'$');
            let ident = p.word().clone();
            if ident.is_empty() {
                return Err(unexpected(p, ", expecting IDENT"));
            }
            ident
        } else {
            Str::new()
        };
        let options = module_options(p, start)?;
        dependencies.push_grown(Import {
            path: text,
            alias,
            data,
            options,
        });
    }
    Ok(Header { meta, dependencies })
}

pub(crate) fn search_paths(libraries: &Vec<OsPath>, options: &Value) -> Vec<OsPath> {
    let mut paths: Vec<OsPath> = Vec::new();
    if let Some(value) = object_find(options, "search") {
        if let Value::Str(path) = &value {
            paths.push_grown(rt::OsPath::from_str(path));
        }
        if let Value::List(items) = &value {
            for i in 0..items.len() as u64 {
                if let Value::Str(path) = &items[i as usize] {
                    paths.push_grown(rt::OsPath::from_str(path));
                }
            }
        }
        return paths;
    }
    if !libraries.is_empty() {
        return rt::clone_vec(libraries);
    }
    for path in DEFAULT_LIBRARIES.iter().copied() {
        paths.push_grown(rt::OsPath::from_str(path));
    }
    paths
}

pub(crate) fn library_root(dir: &OsPath) -> OsPath {
    let raw = dir.view_of();
    if raw.len() >= 8 && rt::bytes::eq(&raw[..8], b"$ORIGIN/") {
        return rt::OsPath::from_str(&query_host::origin()).join(&raw[8..raw.len()]);
    }
    if raw.len() >= 2 && raw[0] == b'~' && raw[1] == b'/' {
        return rt::OsPath::from_str(&query_host::home()).join(&raw[2..raw.len()]);
    }
    dir.clone()
}

pub(crate) fn lookup_module(
    libraries: &Vec<OsPath>,
    name: &str,
    data: bool,
    options: &Value,
) -> Result<Option<ModuleFile>, Fault> {
    let mut prev = Str::new();
    let mut i = 0u64;
    while i < name.len() as u64 {
        let end = rt::bytes::find_byte(name.as_bytes(), i, name.len() as u64, b'/');
        let part = &name[i as usize..end as usize];
        if part == ".." {
            return Err(runtime(&rt::text(&[
                &"Relative paths to modules may not traverse to parent directories (",
                &name,
                &")",
            ])));
        }
        if !part.is_empty() && *part == prev {
            return Err(runtime(&rt::text(&[
                &"module names must not have equal consecutive components: ",
                &name,
            ])));
        }
        prev = rt::owned(&part);
        i = end + 1;
    }
    let ext: &str = if data { ".json" } else { ".jq" };
    let flavor = rt::path::host_flavor();
    let child = rt::path::file_name_in(flavor, name).unwrap_or_else(|_| rt::owned(&name));
    for dir in search_paths(libraries, options).iter() {
        let root = library_root(dir);
        if let Some(file) = query_host::module_file(&root.join_str(&rt::str_concat(name, ext))) {
            return Ok(Some(file));
        }
        let base = root.join_str(name);
        if let Some(file) = query_host::module_file(&base.join_str(&rt::str_concat(&child, ext))) {
            return Ok(Some(file));
        }
    }
    if matches!(object_find(options, "optional"), Some(Value::Bool(true))) {
        return Ok(None);
    }
    Err(runtime(&rt::text(&[&"module not found: ", &name])))
}

/// Link declarations into the current node arena. Bodies already refer to
/// lexical slots when we qualify exported names; no textual substitution
/// can alter a comment, a quoted string or a shadowed name.
pub(crate) fn link_header(
    p: &mut Parser,
    h: &Header,
    libraries: &Vec<OsPath>,
    stack: &mut Vec<OsPath>,
    cap: u64,
) -> Result<(), Fault> {
    let mut sources: Vec<Option<ModuleFile>> = Vec::new();
    let mut i = h.dependencies.len() as u64;
    while i > 0 {
        i -= 1;
        let dep = &h.dependencies[i as usize];
        let source = match lookup_module(libraries, &dep.path, dep.data, &dep.options) {
            Ok(v) => v,
            Err(Fault { msg, .. }) => return Err(compile(&rt::str_concat(&msg, "\n"))),
        };
        sources.push_grown(source);
    }
    for dep in h.dependencies.iter() {
        let Some(file) = sources.pop().expect("pop of an empty buffer") else {
            continue;
        };
        if dep.data {
            let value = match json_file_values(strip_utf8_bom(file.text.as_bytes()), cap) {
                Ok(v) => v,
                Err(Fault { msg, .. }) => {
                    return Err(compile(&rt::text(&[
                        &"Bad JSON in ",
                        &file.path.display_safe(),
                        &": ",
                        &msg,
                        &"\n",
                    ])));
                }
            };
            p.vars.push_grown(Var {
                name: dep.alias.clone(),
                value,
            });
            continue;
        }
        if stack.len() as u64 >= MAX_QUERY_DEPTH {
            return Err(compile("module import depth exceeded"));
        }
        for name in stack.iter() {
            if rt::bytes::eq(name.view_of(), file.path.view_of()) {
                return Err(compile(&rt::text(&[
                    &"cyclic module import: ",
                    &name.display_safe(),
                ])));
            }
        }
        stack.push_grown(file.path.clone());
        let saved_src = std::mem::take(&mut p.src);
        let saved_file = std::mem::take(&mut p.file);
        let saved_at = p.at;
        let saved_last = p.last;
        p.last = None;
        let saved_scope = p.first_scope;
        let base = p.scopes.len() as u64;
        let vars = p.vars.len() as u64;
        p.src = file.text;
        p.file = file.path;
        p.at = 0;
        p.first_scope = base;
        let child = module_header(p)?;
        link_header(p, &child, libraries, stack, cap)?;
        let exports = p.scopes.len() as u64;
        parse_declarations(p)?;
        if p.at != p.src.len() as u64 {
            return Err({
                let at = p.at;
                compile_at(
                    p,
                    at,
                    "Library should only have function definitions, not a main expression",
                )
            });
        }
        // Imported helpers remain in their lexical frames but are private
        // to the module that imported them.
        for j in base..p.scopes.len() as u64 {
            if let Scope::Def(func) = p.scopes[j as usize] {
                if j < exports {
                    p.funcs[func as usize].name = Str::new();
                } else if !dep.alias.is_empty() {
                    p.funcs[func as usize].name =
                        rt::text(&[&dep.alias, &"::", &p.funcs[func as usize].name]);
                }
            }
        }
        for j in vars..p.vars.len() as u64 {
            p.vars[j as usize].name = Str::new();
        }
        p.src = saved_src;
        p.file = saved_file;
        p.at = saved_at;
        p.last = saved_last;
        p.first_scope = saved_scope;
        stack.truncate(stack.len() - 1);
    }
    Ok(())
}

pub(crate) fn command_program(
    text: Str,
    vars: Vec<Var>,
    libraries: Vec<OsPath>,
    stack_bytes: u64,
) -> Result<Ast, Fault> {
    let mut p = parser(text, vars);
    p.skip();
    if p.at_word("module") || p.at_word("import") || p.at_word("include") {
        let header = module_header(&mut p)?;
        let mut stack: Vec<OsPath> = Vec::new();
        link_header(&mut p, &header, &libraries, &mut stack, MAX_DOCUMENT_DEPTH)?;
    }
    finish_program(p, stack_bytes, libraries)
}

pub(crate) fn metadata_fields(value: &Value) -> ObjAccum {
    let mut obj = ObjAccum::new();
    if let Value::Object(JsonObj { keys, values, .. }) = value {
        for i in 0..keys.len() as u64 {
            obj.set(&keys[i as usize], values[i as usize].clone());
        }
    }
    obj
}

/// Inspect the declared interface without loading dependencies or running
/// a function. Only declarations at the module scope are exports.
pub(crate) fn module_meta(libraries: &Vec<OsPath>, name: &str) -> Result<Value, Fault> {
    let Some(file) = lookup_module(libraries, name, false, &Value::Null)? else {
        return Err(runtime(&rt::text(&[&"module not found: ", &name])));
    };
    let mut p = parser(file.text, Vec::new());
    p.file = file.path;
    p.purpose = Purpose::Inspect;
    let header = module_header(&mut p)?;
    parse_declarations(&mut p)?;
    let mut obj = metadata_fields(&header.meta);
    let mut deps = Vec::new();
    for dep in header.dependencies.iter() {
        let mut entry = metadata_fields(&dep.options);
        if !dep.alias.is_empty() {
            entry.set("as", Value::Str(dep.alias.clone()));
        }
        entry.set("is_data", Value::Bool(dep.data));
        entry.set("relpath", Value::Str(dep.path.clone()));
        deps.push_grown(entry.into_value());
    }
    let mut defs = Vec::new();
    for scope in p.scopes.iter() {
        if let Scope::Def(func) = scope {
            let f = &p.funcs[*func as usize];
            defs.push_grown(Value::Str(rt::text(&[
                &f.name,
                &"/",
                &(f.params.len() as u64),
            ])));
        }
    }
    obj.set("deps", list_of(deps));
    obj.set("defs", list_of(defs));
    Ok(obj.into_value())
}
