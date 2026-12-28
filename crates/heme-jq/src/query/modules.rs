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

pub(crate) fn search_paths(libraries: &Vec<LibraryEntry>, options: &Value) -> Vec<OsPath> {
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
        for entry in libraries.iter() {
            paths.push_grown(entry.path());
        }
        return paths;
    }
    for path in DEFAULT_LIBRARIES.iter().copied() {
        paths.push_grown(rt::OsPath::from_str(path));
    }
    paths
}

/// One `-L` search entry: `Anchored` entries existed at CLI parse time and stay rooted at the
/// process cwd even when `Fs.resolve` cannot return an absolute path (such as `MemFs` or a
/// non-UTF-8 cwd); `Deferred` entries expand and join `from_dir` at lookup time.
#[derive(Debug)]
pub(crate) enum LibraryEntry {
    Anchored(OsPath),
    Deferred(OsPath),
}

impl LibraryEntry {
    /// Returns a cloned copy of the entry's underlying path.
    pub(crate) fn path(&self) -> OsPath {
        match self {
            LibraryEntry::Anchored(p) | LibraryEntry::Deferred(p) => p.clone(),
        }
    }
}

/// Whether a lookup without an explicit `search` option checks `.` before the library list.
/// `import` and `include` do; `modulemeta` searches only the library list.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SearchScope {
    WithCwd,
    LibrariesOnly,
}

/// Returns the parent directory of `path`, or `.None` when it has no parent component.
pub(crate) fn file_parent(path: &OsPath) -> Option<OsPath> {
    let Some(bytes) = path.parent() else {
        return None;
    };
    if bytes.is_empty() {
        return None;
    }
    Some(rt::OsPath::from_bytes(bytes))
}

/// Strips leading path separators under `flavor` and appends `rest` under `base`, returning `.None`
/// if a Windows suffix still carries a drive or non-relative prefix (e.g. `~//C:\mods`).
pub(crate) fn join_prefix_suffix(flavor: PathFlavor, base: &str, rest: &[u8]) -> Option<OsPath> {
    let mut i: u64 = 0;
    while i < rest.len() as u64 && rt::path::is_sep_in(flavor, rest[i as usize]) {
        i += 1;
    }
    let tail = &rest[i as usize..rest.len()];
    if matches!(flavor, PathFlavor::Windows)
        && !matches!(
            rt::path::parse_win_prefix(tail).kind,
            WinPrefixKind::Relative
        )
    {
        return None;
    }
    Some(rt::OsPath::from_str(base).join_in(flavor, tail))
}

/// Resolves one search directory against `from_dir` when relative, matching jq 1.8.2:
/// literal `.` stays anchored to cwd, `$ORIGIN/` and `~/` expand first (returning `.None` for `~/`
/// when no home directory is set), absolute paths stay anchored to root, and all other relative
/// entries (including `""`, `./`, `..`, `sub`, and a relative expanded `HOME`) join `from_dir`.
pub(crate) fn resolve_search_dir(dir: &OsPath, from_dir: &Option<OsPath>) -> Option<OsPath> {
    if dir.eq_bytes(b".") {
        return Some(dir.clone());
    }
    let flavor = rt::path::host_flavor();
    let raw = dir.view_of();
    if raw.len() >= 8 && rt::bytes::eq(&raw[..8], b"$ORIGIN/") {
        return join_prefix_suffix(flavor, &query_host::origin(), &raw[8..raw.len()]);
    }
    let expanded = if raw.len() >= 2 && raw[0] == b'~' && raw[1] == b'/' {
        let home = query_host::home();
        if home.is_empty() {
            return None;
        }
        let Some(joined) = join_prefix_suffix(flavor, &home, &raw[2..raw.len()]) else {
            return None;
        };
        joined
    } else {
        dir.clone()
    };
    if expanded.is_absolute() {
        return Some(expanded);
    }
    match from_dir {
        Some(base) => Some(base.join_path(&expanded)),
        None => Some(expanded),
    }
}

/// Tries jq 1.8.2's three candidate file paths under `root`: `name<ext>`, `name/jq/main<ext>`,
/// then `name/<child><ext>`.
pub(crate) fn probe_module_root(
    root: &OsPath,
    name: &str,
    child: &str,
    ext: &str,
) -> Option<ModuleFile> {
    if let Some(file) = query_host::module_file(&root.join_str(&rt::str_concat(name, ext))) {
        return Some(file);
    }
    let base = root.join_str(name);
    if let Some(file) =
        query_host::module_file(&base.join_str("jq").join_str(&rt::str_concat("main", ext)))
    {
        return Some(file);
    }
    query_host::module_file(&base.join_str(&rt::str_concat(child, ext)))
}

pub(crate) fn lookup_module(
    libraries: &Vec<LibraryEntry>,
    from_dir: &Option<OsPath>,
    scope: SearchScope,
    name: &str,
    data: bool,
    options: &Value,
) -> Result<Option<ModuleFile>, Fault> {
    let mut prev = Str::new();
    let mut i: u64 = 0;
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
    if matches!(scope, SearchScope::WithCwd) && matches!(object_find(options, "search"), None) {
        if let Some(file) = probe_module_root(&rt::OsPath::from_str("."), name, &child, ext) {
            return Ok(Some(file));
        }
    }
    if matches!(object_find(options, "search"), Some(_)) || libraries.is_empty() {
        for dir in search_paths(&Vec::new(), options).iter() {
            let Some(root) = resolve_search_dir(dir, from_dir) else {
                continue;
            };
            if let Some(file) = probe_module_root(&root, name, &child, ext) {
                return Ok(Some(file));
            }
        }
    } else {
        for entry in libraries.iter() {
            let root_opt: Option<OsPath> = match entry {
                LibraryEntry::Anchored(dir) => Some(dir.clone()),
                LibraryEntry::Deferred(dir) => resolve_search_dir(dir, from_dir),
            };
            let Some(root) = &root_opt else {
                continue;
            };
            if let Some(file) = probe_module_root(root, name, &child, ext) {
                return Ok(Some(file));
            }
        }
    }
    if matches!(object_find(options, "optional"), Some(Value::Bool(true))) {
        return Ok(None);
    }
    Err(runtime(&rt::text(&[&"module not found: ", &name])))
}

/// Parses and links one `.jq` library file into `p`, keeping its own imports private and
/// optionally qualifying its exported definitions with `alias::`.
pub(crate) fn load_module_file(
    p: &mut Parser,
    file: ModuleFile,
    alias: &str,
    libraries: &Vec<LibraryEntry>,
    stack: &mut Vec<OsPath>,
    cap: u64,
) -> Result<(), Fault> {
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
    let dir = file_parent(&file.path);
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
    link_header(p, &child, libraries, &dir, stack, cap)?;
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
    // Imported helpers remain in their lexical frames but are private to the importing module.
    for j in base..p.scopes.len() as u64 {
        if let Scope::Def(func) = p.scopes[j as usize] {
            if j < exports {
                p.funcs[func as usize].name = Str::new();
            } else if !alias.is_empty() {
                p.funcs[func as usize].name =
                    rt::text(&[&alias, &"::", &p.funcs[func as usize].name]);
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
    Ok(())
}

/// Link declarations into the current node arena. Bodies already refer to
/// lexical slots when we qualify exported names; no textual substitution
/// can alter a comment, a quoted string or a shadowed name.
pub(crate) fn link_header(
    p: &mut Parser,
    h: &Header,
    libraries: &Vec<LibraryEntry>,
    from_dir: &Option<OsPath>,
    stack: &mut Vec<OsPath>,
    cap: u64,
) -> Result<(), Fault> {
    let mut sources: Vec<Option<ModuleFile>> = Vec::new();
    let mut i = h.dependencies.len() as u64;
    while i > 0 {
        i -= 1;
        let dep = &h.dependencies[i as usize];
        let source = match lookup_module(
            libraries,
            from_dir,
            SearchScope::WithCwd,
            &dep.path,
            dep.data,
            &dep.options,
        ) {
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
        load_module_file(p, file, &dep.alias, libraries, stack, cap)?;
    }
    Ok(())
}

/// Compiles a CLI program, loading `~/.jq` first when it exists as a readable file and resolving
/// relative search entries against `origin` when the filter was loaded via `-f`.
pub(crate) fn command_program(
    text: Str,
    vars: Vec<Var>,
    libraries: Vec<LibraryEntry>,
    origin: &Option<OsPath>,
    stack_bytes: u64,
) -> Result<Ast, Fault> {
    let mut p = parser(text, vars);
    let mut stack: Vec<OsPath> = Vec::new();
    let home = query_host::home();
    if !home.is_empty() {
        let dot_jq = rt::OsPath::from_str(&home).join_str(".jq");
        if let Some(file) = query_host::module_file(&dot_jq) {
            load_module_file(&mut p, file, "", &libraries, &mut stack, MAX_DOCUMENT_DEPTH)?;
        }
    }
    p.skip();
    if p.at_word("module") || p.at_word("import") || p.at_word("include") {
        let header = module_header(&mut p)?;
        link_header(
            &mut p,
            &header,
            &libraries,
            origin,
            &mut stack,
            MAX_DOCUMENT_DEPTH,
        )?;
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
pub(crate) fn module_meta(libraries: &Vec<LibraryEntry>, name: &str) -> Result<Value, Fault> {
    let Some(file) = lookup_module(
        libraries,
        &None,
        SearchScope::LibrariesOnly,
        name,
        false,
        &Value::Null,
    )?
    else {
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
