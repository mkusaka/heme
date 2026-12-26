//! Built-in ripgrep-compatible file-type table (`-t`/`--type`, `-T`/`--type-not`, `--type-add`,
//! `--type-clear`, `--type-list`). Pure `*.ext` patterns split into suffix slices for
//! allocation-free per-entry matching; more complex patterns (`*.[chH]`, `*Dockerfile*`,
//! `[Mm]akefile*`, exact basenames, and negated `!glob` entries) use `walk.Glob`.
use crate::*;

/// Mutable type definition built lazily during CLI parsing when type flags are present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub globs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TypeRule {
    pub include: bool,
    pub exts: Vec<String>,
    pub globs: Vec<walker::Glob>,
    pub neg_globs: Vec<walker::Glob>,
}

/// Precompiled `-t` / `-T` filter applied to walked file basenames (last matching rule wins).
#[derive(Clone, Debug)]
pub struct TypeFilter {
    pub rules: Vec<TypeRule>,
    pub has_inc: bool,
    pub has_exc: bool,
}

pub fn clone_type_rule(rule: &TypeRule) -> TypeRule {
    let mut exts = Vec::with_capacity(rule.exts.len());
    for s in &rule.exts {
        exts.push(s.to_string());
    }
    let mut globs = Vec::with_capacity(rule.globs.len());
    for g in &rule.globs {
        globs.push(g.clone());
    }
    let mut neg_globs = Vec::with_capacity(rule.neg_globs.len());
    for g in &rule.neg_globs {
        neg_globs.push(g.clone());
    }
    TypeRule {
        include: rule.include,
        exts,
        globs,
        neg_globs,
    }
}

/// A deep copy: `TypeFilter` owns its vectors, so `Options` copies are explicit.
pub fn clone_type_filter(tf: &TypeFilter) -> TypeFilter {
    let mut rules = Vec::with_capacity(tf.rules.len());
    for r in &tf.rules {
        rules.push(clone_type_rule(r));
    }
    TypeFilter {
        rules,
        has_inc: tf.has_inc,
        has_exc: tf.has_exc,
    }
}

impl TypeFilter {
    pub fn empty() -> TypeFilter {
        TypeFilter {
            rules: Vec::new(),
            has_inc: false,
            has_exc: false,
        }
    }
}

/// Every type from `rg 16.0.0 --type-list` verbatim (231 names), plus `blood` and bgrep's
/// long-standing aliases (`rs`, `rb`, `kt`, `yml`, ...) so existing `-t` flags keep resolving.
/// The pairs stay a literal (never a `const`) so every reader keeps the static `str` bytes and the
/// per-entry copies stay allocation-free.
pub fn builtin_type_pairs() -> [(String, String); 249] {
    [("ada".to_string(), "*.adb, *.ads".to_string()), ("agda".to_string(), "*.agda, *.lagda".to_string()), ("aidl".to_string(), "*.aidl".to_string()), ("alire".to_string(), "alire.toml".to_string()), ("amake".to_string(), "*.bp, *.mk".to_string()), ("asciidoc".to_string(), "*.adoc, *.asc, *.asciidoc".to_string()), ("asm".to_string(), "*.S, *.asm, *.s".to_string()), ("asp".to_string(), "*.ascx, *.ascx.cs, *.ascx.vb, *.asp, *.aspx, *.aspx.cs, *.aspx.vb".to_string()), ("ats".to_string(), "*.ats, *.dats, *.hats, *.sats".to_string()), ("avro".to_string(), "*.avdl, *.avpr, *.avsc".to_string()), ("awk".to_string(), "*.awk".to_string()), ("bat".to_string(), "*.bat".to_string()), ("batch".to_string(), "*.bat".to_string()), ("bazel".to_string(), "*.BUILD, *.bazel, *.bazelrc, *.bzl, BUILD, MODULE.bazel, WORKSPACE, WORKSPACE.bazel, WORKSPACE.bzlmod".to_string()), ("bitbake".to_string(), "*.bb, *.bbappend, *.bbclass, *.conf, *.inc".to_string()), ("blood".to_string(), "*.blood".to_string()), ("boxlang".to_string(), "*.bx, *.bxm, *.bxs".to_string()), ("brotli".to_string(), "*.br".to_string()), ("buildstream".to_string(), "*.bst".to_string()), ("bzip2".to_string(), "*.bz2, *.tbz2".to_string()), ("c".to_string(), "*.[chH], *.[chH].in, *.cats".to_string()), ("c3".to_string(), "*.c3, *.c3i, *.c3t".to_string()), ("cabal".to_string(), "*.cabal".to_string()), ("candid".to_string(), "*.did".to_string()), ("carp".to_string(), "*.carp".to_string()), ("cbor".to_string(), "*.cbor".to_string()), ("ceylon".to_string(), "*.ceylon".to_string()), ("cfg".to_string(), "*.cfg, *.conf, *.config, *.ini".to_string()), ("cfml".to_string(), "*.cfc, *.cfm".to_string()), ("clj".to_string(), "*.clj, *.cljc, *.cljs, *.cljx".to_string()), ("clojure".to_string(), "*.clj, *.cljc, *.cljs, *.cljx".to_string()), ("cmake".to_string(), "*.cmake, CMakeLists.txt".to_string()), ("cmd".to_string(), "*.bat, *.cmd".to_string()), ("cml".to_string(), "*.cml".to_string()), ("coffeescript".to_string(), "*.coffee".to_string()), ("config".to_string(), "*.cfg, *.conf, *.config, *.ini".to_string()), ("container".to_string(), "*Containerfile*, *Dockerfile*".to_string()), ("coq".to_string(), "*.v".to_string()), ("cpp".to_string(), "*.[ChH], *.[ChH].in, *.[ch]pp, *.[ch]pp.in, *.[ch]xx, *.[ch]xx.in, *.cc, *.cc.in, *.hh, *.hh.in, *.inl".to_string()), ("creole".to_string(), "*.creole".to_string()), ("crystal".to_string(), "*.cr, *.ecr, Projectfile, shard.yml".to_string()), ("cs".to_string(), "*.cs".to_string()), ("csharp".to_string(), "*.cs".to_string()), ("cshtml".to_string(), "*.cshtml".to_string()), ("csproj".to_string(), "*.csproj".to_string()), ("css".to_string(), "*.css, *.scss".to_string()), ("csv".to_string(), "*.csv".to_string()), ("cuda".to_string(), "*.cu, *.cuh".to_string()), ("cython".to_string(), "*.pxd, *.pxi, *.pyx".to_string()), ("d".to_string(), "*.d".to_string()), ("dart".to_string(), "*.dart".to_string()), ("devicetree".to_string(), "*.dts, *.dtsi, *.dtso".to_string()), ("dhall".to_string(), "*.dhall".to_string()), ("diff".to_string(), "*.diff, *.patch".to_string()), ("dita".to_string(), "*.dita, *.ditamap, *.ditaval".to_string()), ("docker".to_string(), "*Dockerfile*".to_string()), ("dockercompose".to_string(), "docker-compose.*.yml, docker-compose.yml".to_string()), ("dockerfile".to_string(), "*Dockerfile*".to_string()), ("dts".to_string(), "*.dts, *.dtsi".to_string()), ("dvc".to_string(), "*.dvc, Dvcfile".to_string()), ("ebuild".to_string(), "*.ebuild, *.eclass".to_string()), ("edn".to_string(), "*.edn".to_string()), ("elisp".to_string(), "*.el".to_string()), ("elixir".to_string(), "*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd".to_string()), ("elm".to_string(), "*.elm".to_string()), ("erb".to_string(), "*.erb".to_string()), ("erl".to_string(), "*.erl, *.hrl".to_string()), ("erlang".to_string(), "*.erl, *.hrl".to_string()), ("ex".to_string(), "*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd".to_string()), ("fennel".to_string(), "*.fnl".to_string()), ("fidl".to_string(), "*.fidl".to_string()), ("fish".to_string(), "*.fish".to_string()), ("flatbuffers".to_string(), "*.fbs".to_string()), ("fortran".to_string(), "*.F, *.F77, *.F90, *.F95, *.f, *.f77, *.f90, *.f95, *.pfo".to_string()), ("fsharp".to_string(), "*.fs, *.fsi, *.fsx".to_string()), ("fut".to_string(), "*.fut".to_string()), ("gap".to_string(), "*.g, *.gap, *.gd, *.gi, *.tst".to_string()), ("gdscript".to_string(), "*.gd".to_string()), ("gleam".to_string(), "*.gleam".to_string()), ("glsl".to_string(), "*.comp, *.frag, *.geom, *.glsl, *.tesc, *.tese, *.vert".to_string()), ("gn".to_string(), "*.gn, *.gni".to_string()), ("go".to_string(), "*.go".to_string()), ("gprbuild".to_string(), "*.gpr".to_string()), ("gradle".to_string(), "*.gradle, *.gradle.kts, gradle-wrapper.*, gradle.properties, gradlew, gradlew.bat".to_string()), ("graphql".to_string(), "*.graphql, *.graphqls".to_string()), ("groovy".to_string(), "*.gradle, *.groovy".to_string()), ("gzip".to_string(), "*.gz, *.tgz".to_string()), ("h".to_string(), "*.h, *.hh, *.hpp".to_string()), ("haml".to_string(), "*.haml".to_string()), ("hare".to_string(), "*.ha".to_string()), ("haskell".to_string(), "*.c2hs, *.cpphs, *.hs, *.hsc, *.lhs".to_string()), ("hbs".to_string(), "*.hbs".to_string()), ("hs".to_string(), "*.hs, *.lhs".to_string()), ("html".to_string(), "*.ejs, *.htm, *.html".to_string()), ("hurl".to_string(), "*.hurl".to_string()), ("hy".to_string(), "*.hy".to_string()), ("idris".to_string(), "*.idr, *.lidr".to_string()), ("ini".to_string(), "*.cfg, *.conf, *.config, *.ini".to_string()), ("janet".to_string(), "*.janet".to_string()), ("java".to_string(), "*.java, *.jsp, *.jspx, *.properties".to_string()), ("javascript".to_string(), "*.cjs, *.js, *.jsx, *.mjs, *.vue".to_string()), ("jinja".to_string(), "*.j2, *.jinja, *.jinja2".to_string()), ("jl".to_string(), "*.jl".to_string()), ("js".to_string(), "*.cjs, *.js, *.jsx, *.mjs, *.vue".to_string()), ("json".to_string(), "*.json, *.sarif, composer.lock".to_string()), ("jsonl".to_string(), "*.jsonl".to_string()), ("julia".to_string(), "*.jl".to_string()), ("jupyter".to_string(), "*.ipynb, *.jpynb".to_string()), ("k".to_string(), "*.k".to_string()), ("kconfig".to_string(), "Kconfig, Kconfig.*".to_string()), ("kotlin".to_string(), "*.kt, *.kts".to_string()), ("kt".to_string(), "*.kt, *.kts".to_string()), ("lean".to_string(), "*.lean".to_string()), ("less".to_string(), "*.less".to_string()), ("license".to_string(), "*[.-]LICEN[CS]E*, AGPL-*[0-9]*, APACHE-*[0-9]*, BSD-*[0-9]*, CC-BY-*, COPYING, COPYING[.-]*, COPYRIGHT, COPYRIGHT[.-]*, EULA, EULA[.-]*, GFDL-*[0-9]*, GNU-*[0-9]*, GPL-*[0-9]*, LGPL-*[0-9]*, LICEN[CS]E, LICEN[CS]E[.-]*, MIT-*[0-9]*, MPL-*[0-9]*, NOTICE, NOTICE[.-]*, OFL-*[0-9]*, PATENTS, PATENTS[.-]*, UNLICEN[CS]E, UNLICEN[CS]E[.-]*, agpl[.-]*, gpl[.-]*, lgpl[.-]*, licen[cs]e, licen[cs]e.*".to_string()), ("lilypond".to_string(), "*.ily, *.ly".to_string()), ("lisp".to_string(), "*.el, *.jl, *.lisp, *.lsp".to_string()), ("llvm".to_string(), "*.ll".to_string()), ("lock".to_string(), "*.lock, .terraform.lock.hcl, gradle.lockfile, package-lock.json, pnpm-lock.yaml, pylock*.toml".to_string()), ("log".to_string(), "*.log".to_string()), ("lua".to_string(), "*.lua".to_string()), ("lz4".to_string(), "*.lz4".to_string()), ("lzma".to_string(), "*.lzma".to_string()), ("m4".to_string(), "*.ac, *.m4".to_string()), ("make".to_string(), "*.mak, *.mk, Makefile.*, [Gg][Nn][Uu]makefile, [Gg][Nn][Uu]makefile.am, [Gg][Nn][Uu]makefile.in, [Mm]akefile, [Mm]akefile.am, [Mm]akefile.in".to_string()), ("mako".to_string(), "*.mako, *.mao".to_string()), ("man".to_string(), "*.[0-9][cEFMmpSx], *.[0-9lnpx]".to_string()), ("markdown".to_string(), "*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn".to_string()), ("matlab".to_string(), "*.m".to_string()), ("md".to_string(), "*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn".to_string()), ("meson".to_string(), "meson.build, meson.options, meson_options.txt".to_string()), ("metal".to_string(), "*.metal".to_string()), ("minified".to_string(), "*.min.css, *.min.html, *.min.js".to_string()), ("mint".to_string(), "*.mint".to_string()), ("mk".to_string(), "mkfile".to_string()), ("ml".to_string(), "*.ml".to_string()), ("mojo".to_string(), "*.mojo".to_string()), ("motoko".to_string(), "*.mo".to_string()), ("msbuild".to_string(), "*.csproj, *.fsproj, *.proj, *.props, *.sln, *.slnf, *.slnx, *.targets, *.vcxproj".to_string()), ("nim".to_string(), "*.nim, *.nimble, *.nimf, *.nims".to_string()), ("ninja".to_string(), "*.ninja".to_string()), ("nix".to_string(), "*.nix".to_string()), ("objc".to_string(), "*.h, *.m".to_string()), ("objcpp".to_string(), "*.h, *.mm".to_string()), ("ocaml".to_string(), "*.ml, *.mli, *.mll, *.mly".to_string()), ("org".to_string(), "*.org, *.org_archive".to_string()), ("pants".to_string(), "BUILD".to_string()), ("pascal".to_string(), "*.dpr, *.inc, *.lpr, *.pas, *.pp".to_string()), ("pdf".to_string(), "*.pdf".to_string()), ("perl".to_string(), "*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t".to_string()), ("php".to_string(), "*.php, *.php3, *.php4, *.php5, *.php7, *.php8, *.pht, *.phtml".to_string()), ("pkgbuild".to_string(), "PKGBUILD".to_string()), ("pl".to_string(), "*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t".to_string()), ("po".to_string(), "*.po".to_string()), ("pod".to_string(), "*.pod".to_string()), ("postscript".to_string(), "*.eps, *.ps".to_string()), ("powershell".to_string(), "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml".to_string()), ("prolog".to_string(), "*.P, *.pl, *.pro, *.prolog".to_string()), ("proto".to_string(), "*.proto".to_string()), ("protobuf".to_string(), "*.proto".to_string()), ("ps".to_string(), "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml".to_string()), ("puppet".to_string(), "*.epp, *.erb, *.pp, *.rb".to_string()), ("purs".to_string(), "*.purs".to_string()), ("pwsh".to_string(), "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml".to_string()), ("py".to_string(), "*.py, *.pyi".to_string()), ("python".to_string(), "*.py, *.pyi".to_string()), ("qmake".to_string(), "*.prf, *.pri, *.pro".to_string()), ("qml".to_string(), "*.qml".to_string()), ("qrc".to_string(), "*.qrc".to_string()), ("qui".to_string(), "*.ui".to_string()), ("r".to_string(), "*.R, *.Rmd, *.Rnw, *.r, *.rmd, *.rnw".to_string()), ("racket".to_string(), "*.rkt".to_string()), ("raku".to_string(), "*.p6, *.pl6, *.pm6, *.raku, *.rakudoc, *.rakumod, *.rakutest".to_string()), ("rb".to_string(), "*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru".to_string()), ("rdoc".to_string(), "*.rdoc".to_string()), ("readme".to_string(), "*README, README*".to_string()), ("reasonml".to_string(), "*.re, *.rei".to_string()), ("red".to_string(), "*.r, *.red, *.reds".to_string()), ("rego".to_string(), "*.rego".to_string()), ("rescript".to_string(), "*.res, *.resi".to_string()), ("robot".to_string(), "*.robot".to_string()), ("rocq".to_string(), "*.v".to_string()), ("rs".to_string(), "*.rs".to_string()), ("rst".to_string(), "*.rst".to_string()), ("ruby".to_string(), "*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru".to_string()), ("rust".to_string(), "*.rs".to_string()), ("sass".to_string(), "*.sass, *.scss".to_string()), ("scala".to_string(), "*.sbt, *.scala".to_string()), ("scdoc".to_string(), "*.scd, *.scdoc".to_string()), ("scheme".to_string(), "*.sc, *.scm, *.sld, *.ss".to_string()), ("scss".to_string(), "*.scss".to_string()), ("seed7".to_string(), "*.s7i, *.sd7".to_string()), ("sh".to_string(), "*.bash, *.bashrc, *.csh, *.cshrc, *.env, *.ksh, *.kshrc, *.sh, *.tcsh, *.zsh, .bash_login, .bash_logout, .bash_profile, .bashrc, .cshrc, .env, .kshrc, .login, .logout, .profile, .tcshrc, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, bash_login, bash_logout, bash_profile, bashrc, profile, zlogin, zlogout, zprofile, zshenv, zshrc".to_string()), ("slim".to_string(), "*.skim, *.slim, *.slime".to_string()), ("smarty".to_string(), "*.tpl".to_string()), ("sml".to_string(), "*.sig, *.sml".to_string()), ("sol".to_string(), "*.sol".to_string()), ("solidity".to_string(), "*.sol".to_string()), ("soy".to_string(), "*.soy".to_string()), ("spark".to_string(), "*.spark".to_string()), ("spec".to_string(), "*.spec".to_string()), ("sql".to_string(), "*.psql, *.sql".to_string()), ("ssa".to_string(), "*.ssa".to_string()), ("stylus".to_string(), "*.styl".to_string()), ("sv".to_string(), "*.h, *.sv, *.svh, *.v, *.vg".to_string()), ("svelte".to_string(), "*.svelte, *.svelte.ts".to_string()), ("svg".to_string(), "*.svg".to_string()), ("swift".to_string(), "*.swift".to_string()), ("swig".to_string(), "*.def, *.i".to_string()), ("systemd".to_string(), "*.automount, *.conf, *.device, *.link, *.mount, *.path, *.scope, *.service, *.slice, *.socket, *.swap, *.target, *.timer".to_string()), ("taskpaper".to_string(), "*.taskpaper".to_string()), ("tcl".to_string(), "*.tcl".to_string()), ("tex".to_string(), "*.bib, *.cls, *.dtx, *.ins, *.ltx, *.sty, *.tex".to_string()), ("texinfo".to_string(), "*.texi".to_string()), ("textile".to_string(), "*.textile".to_string()), ("tf".to_string(), "*.terraform.lock.hcl, *.terraformrc, *.tf, *.tf.json, *.tfrc, *.tfvars, *.tfvars.json, terraform.rc".to_string()), ("thrift".to_string(), "*.thrift".to_string()), ("toit".to_string(), "*.toit".to_string()), ("toml".to_string(), "*.toml, Cargo.lock".to_string()), ("ts".to_string(), "*.cts, *.mts, *.ts, *.tsx".to_string()), ("twig".to_string(), "*.twig".to_string()), ("txt".to_string(), "*.txt".to_string()), ("typescript".to_string(), "*.cts, *.mts, *.ts, *.tsx".to_string()), ("typoscript".to_string(), "*.ts, *.typoscript".to_string()), ("typst".to_string(), "*.typ".to_string()), ("usd".to_string(), "*.usd, *.usda, *.usdc".to_string()), ("v".to_string(), "*.v, *.vsh".to_string()), ("vala".to_string(), "*.vala".to_string()), ("vb".to_string(), "*.vb".to_string()), ("vcl".to_string(), "*.vcl".to_string()), ("verilog".to_string(), "*.sv, *.svh, *.v, *.vh".to_string()), ("vhdl".to_string(), "*.vhd, *.vhdl".to_string()), ("vim".to_string(), "*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc".to_string()), ("vimscript".to_string(), "*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc".to_string()), ("vue".to_string(), "*.vue".to_string()), ("wasm".to_string(), "*.wasm, *.wat".to_string()), ("webidl".to_string(), "*.idl, *.webidl, *.widl".to_string()), ("wgsl".to_string(), "*.wgsl".to_string()), ("wiki".to_string(), "*.mediawiki, *.wiki".to_string()), ("xml".to_string(), "*.dtd, *.rng, *.sch, *.xhtml, *.xjb, *.xml, *.xml.dist, *.xsd, *.xsl, *.xslt".to_string()), ("xz".to_string(), "*.txz, *.xz".to_string()), ("yacc".to_string(), "*.y".to_string()), ("yaml".to_string(), "*.yaml, *.yml".to_string()), ("yang".to_string(), "*.yang".to_string()), ("yml".to_string(), "*.yaml, *.yml".to_string()), ("z".to_string(), "*.Z".to_string()), ("zig".to_string(), "*.zig".to_string()), ("zsh".to_string(), "*.zsh, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, zlogin, zlogout, zprofile, zshenv, zshrc".to_string()), ("zstd".to_string(), "*.zst, *.zstd".to_string())]
}

pub fn split_csv_globs(csv: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < csv.len() {
        while i < csv.len() && (csv.as_bytes()[i] == b' ' || csv.as_bytes()[i] == b',') {
            i += 1;
        }
        if i >= csv.len() {
            break;
        }
        let start = i;
        while i < csv.len() && csv.as_bytes()[i] != b',' {
            i += 1;
        }
        let mut end = i;
        while end > start && csv.as_bytes()[end - 1] == b' ' {
            end -= 1;
        }
        if end > start {
            out.push(csv[start..end].to_string());
        }
    }
    out
}

/// Initializes a mutable type table from all built-in ripgrep-compatible types.
pub fn type_defs_builtin() -> Vec<TypeDef> {
    let pairs = builtin_type_pairs();
    let mut out = Vec::with_capacity(pairs.len());
    for i in 0..pairs.len() {
        let (name, globs) = &pairs[i];
        out.push(TypeDef {
            name: name.to_string(),
            globs: split_csv_globs(globs),
        });
    }
    out
}

pub fn find_type_def(defs: &[TypeDef], name: &str) -> Option<usize> {
    defs.iter().position(|d| d.name == name)
}

pub fn is_valid_type_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    for i in 0..name.len() {
        let c = name.as_bytes()[i];
        let ok = c.is_ascii_lowercase()
            || c.is_ascii_uppercase()
            || c.is_ascii_digit()
            || c == b'_'
            || c == b'-';
        if !ok {
            return false;
        }
    }
    true
}

/// Applies one `--type-add NAME:SPEC` rule (supporting `NAME:GLOB`, `NAME:!GLOB`, and
/// `NAME:include:OTHER`), matching `rg`'s error exit on malformed specs or unknown includes.
pub fn type_defs_add(defs: &mut Vec<TypeDef>, raw: &str) -> Result<(), Fault> {
    let colon = find_byte(raw.as_bytes(), 0, raw.len(), b':');
    if colon == 0 || colon + 1 >= raw.len() {
        return Err(usage_err(format!(
            "hgrep: invalid definition '{raw}' (format is type:glob, e.g., html:*.html)"
        )));
    }
    let name = &raw[..colon];
    if !is_valid_type_name(name) {
        return Err(usage_err(format!(
            "hgrep: invalid type name '{name}' in '{raw}'"
        )));
    }
    let spec = &raw[colon + 1..];
    let mut to_add: Vec<String> = Vec::new();
    if let Some(targets) = spec.strip_prefix("include:") {
        if targets.is_empty() {
            return Err(usage_err(format!(
                "hgrep: invalid definition '{raw}' (empty include target)"
            )));
        }
        let mut pos: usize = 0;
        loop {
            let comma = find_byte(targets.as_bytes(), pos, targets.len(), b',');
            let part = &targets[pos..comma];
            if part.is_empty() {
                return Err(usage_err(format!(
                    "hgrep: invalid definition '{raw}' (empty include target)"
                )));
            }
            match find_type_def(&defs[..], part) {
                Some(idx) => {
                    let mut cur: usize = 0;
                    while cur < defs[idx].globs.len() {
                        to_add.push(defs[idx].globs[cur].clone());
                        cur += 1;
                    }
                }
                None => {
                    return Err(usage_err(format!("hgrep: unrecognized file type: {part}")));
                }
            }
            if comma >= targets.len() {
                break;
            }
            pos = comma + 1;
        }
    } else {
        validate_glob(spec)?;
        to_add.push(spec.to_string());
    }
    match find_type_def(&defs[..], name) {
        Some(idx) => {
            for g in &to_add {
                defs[idx].globs.push(g.to_string());
            }
            Ok(())
        }
        None => {
            defs.push(TypeDef {
                name: name.to_string(),
                globs: to_add,
            });
            Ok(())
        }
    }
}

/// Applies `--type-clear NAME`, removing all globs registered for `NAME` (no-op if absent).
pub fn type_defs_clear(defs: &mut Vec<TypeDef>, name: &str) {
    if let Some(idx) = find_type_def(&defs[..], name) {
        let _removed = (|| -> Result<bool, NotFound> {
            let _ = remove_at(defs, idx)?;
            Ok(true)
        })()
        .unwrap_or(false);
    }
}

pub fn is_simple_ext_glob(pat: &str) -> bool {
    if pat.len() < 3 || pat.as_bytes()[0] != b'*' || pat.as_bytes()[1] != b'.' {
        return false;
    }
    for i in 2..pat.len() {
        let c = pat.as_bytes()[i];
        if c == b'*'
            || c == b'?'
            || c == b'['
            || c == b']'
            || c == b'{'
            || c == b'}'
            || c == b'/'
            || c == b'.'
            || c == b'\\'
        {
            return false;
        }
    }
    true
}

pub fn add_type_glob_list(
    pats: &[String],
    exts: &mut Vec<String>,
    globs: &mut Vec<walker::Glob>,
    neg_globs: &mut Vec<walker::Glob>,
) {
    for pat in pats {
        if pat.is_empty() {
            continue;
        }
        if pat.as_bytes()[0] == b'!' {
            if pat.len() > 1 {
                neg_globs.push(walker::Glob::parse(&pat[1..]));
            }
        } else if is_simple_ext_glob(pat) {
            exts.push(pat[2..].to_string());
        } else {
            globs.push(walker::Glob::parse(pat));
        }
    }
}

pub fn def_has_neg_glob(pats: &[String]) -> bool {
    for pat in pats {
        if pat.len() > 1 && pat.as_bytes()[0] == b'!' {
            return true;
        }
    }
    false
}

pub fn push_type_rule(
    tf: &mut TypeFilter,
    include: bool,
    exts: Vec<String>,
    globs: Vec<walker::Glob>,
    neg_globs: Vec<walker::Glob>,
) {
    if !exts.is_empty() || !globs.is_empty() {
        tf.rules.push(TypeRule {
            include,
            exts,
            globs,
            neg_globs,
        });
    }
}

/// Registers a `-t`/`--type` (`include == true`) or `-T`/`--type-not` (`include == false`) rule
/// from the resolved `defs` table.
pub fn type_filter_add_from(
    defs: &[TypeDef],
    tf: &mut TypeFilter,
    name: &str,
    include: bool,
) -> Result<(), Fault> {
    let mut exts: Vec<String> = Vec::new();
    let mut globs: Vec<walker::Glob> = Vec::new();
    let mut neg_globs: Vec<walker::Glob> = Vec::new();
    if name == "all" {
        for i in 0..defs.len() {
            let pats = &defs[i].globs[..];
            if def_has_neg_glob(pats) {
                let mut d_exts: Vec<String> = Vec::new();
                let mut d_globs: Vec<walker::Glob> = Vec::new();
                let mut d_neg_globs: Vec<walker::Glob> = Vec::new();
                add_type_glob_list(pats, &mut d_exts, &mut d_globs, &mut d_neg_globs);
                push_type_rule(tf, include, d_exts, d_globs, d_neg_globs);
            } else {
                add_type_glob_list(pats, &mut exts, &mut globs, &mut neg_globs);
            }
        }
        push_type_rule(tf, include, exts, globs, neg_globs);
    } else {
        let idx: usize = match find_type_def(defs, name) {
            Some(k) => k,
            None => {
                return Err(usage_err(format!("hgrep: unrecognized file type: {name}")));
            }
        };
        add_type_glob_list(&defs[idx].globs[..], &mut exts, &mut globs, &mut neg_globs);
        push_type_rule(tf, include, exts, globs, neg_globs);
    }
    if include {
        tf.has_inc = true;
        Ok(())
    } else {
        tf.has_exc = true;
        Ok(())
    }
}

/// Formats `--type-list` output sorted alphabetically (`name: glob1, glob2, ...`) from `defs`.
pub fn format_type_list_from(defs: &[TypeDef]) -> String {
    let mut names = Vec::with_capacity(defs.len());
    for d in defs {
        names.push(d.name.clone());
    }
    names.sort();
    let mut out = String::with_capacity(4096);
    for i in 0..names.len() {
        if i > 0 {
            out.push(10 as char);
        }
        let nm = &names[i];
        out.push_str(nm);
        out.push_str(": ");
        if let Some(idx) = find_type_def(defs, nm) {
            let mut gs = Vec::with_capacity(defs[idx].globs.len());
            for g in &defs[idx].globs {
                gs.push(g.to_string());
            }
            gs.sort();
            for k in 0..gs.len() {
                if k > 0 {
                    out.push_str(", ");
                }
                out.push_str(&gs[k]);
            }
        }
    }
    out
}

/// Formats `--type-list` output sorted alphabetically (`name: glob1, glob2, ...`).
pub fn format_type_list() -> String {
    let pairs = builtin_type_pairs();
    let mut out = String::with_capacity(4096);
    for i in 0..pairs.len() {
        if i > 0 {
            out.push(10 as char);
        }
        let (name, globs) = &pairs[i];
        out.push_str(name);
        out.push_str(": ");
        out.push_str(globs);
    }
    out
}

pub fn matches_type_set_bytes(
    name: &[u8],
    dot: usize,
    exts: &[String],
    globs: &[walker::Glob],
    neg_globs: &[walker::Glob],
) -> bool {
    if !neg_globs.is_empty() {
        let ns = from_utf8_lossy(name);
        for i in 0..neg_globs.len() {
            if neg_globs[i].matches(&ns, walker::EntryKind::File) {
                return false;
            }
        }
    }
    if !exts.is_empty() && dot > 0 && dot < name.len() {
        let elen = name.len() - dot;
        for i in 0..exts.len() {
            let e = &exts[i];
            if e.len() == elen {
                let eq = 'scan: {
                    for k in 0..elen {
                        if name[dot + k] != e.as_bytes()[k] {
                            break 'scan false;
                        }
                    }
                    true
                };
                if eq {
                    return true;
                }
            }
        }
    }
    if !globs.is_empty() {
        let ns = from_utf8_lossy(name);
        for i in 0..globs.len() {
            if globs[i].matches(&ns, walker::EntryKind::File) {
                return true;
            }
        }
    }
    false
}

/// Raw-byte filter for `DirCursor` dirents (zero-allocation for extension-only rules;
/// glob-bearing rules decode lossily via `std.text.from_utf8_lossy`). Evaluates `-t`/`-T` rules
/// in reverse so the last matching flag wins; when none matches, allows `name` iff no `-t` rule
/// was added.
#[inline]
pub fn type_filter_allows_bytes(tf: &TypeFilter, name: &[u8]) -> bool {
    if !tf.has_inc && !tf.has_exc {
        return true;
    }
    let mut dot = name.len();
    while dot > 0 && name[dot - 1] != b'.' {
        dot -= 1;
    }
    let mut i = tf.rules.len();
    while i > 0 {
        i -= 1;
        if matches_type_set_bytes(
            name,
            dot,
            &tf.rules[i].exts[..],
            &tf.rules[i].globs[..],
            &tf.rules[i].neg_globs[..],
        ) {
            return tf.rules[i].include;
        }
    }
    !tf.has_inc
}
