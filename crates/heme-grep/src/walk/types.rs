//! `apps/bgrep/walk/types.blood`.
use crate::*;

/// Mutable type definition built lazily during CLI parsing when type flags are present.
#[derive(Debug)]
pub struct TypeDef {
pub name: Str,
pub globs: Vec<Str>,
}

#[derive(Clone, Debug)]
pub(crate) struct TypeRule {
pub include: bool,
pub exts: Vec<Str>,
pub globs: Vec<heme_walk::Glob>,
pub neg_globs: Vec<heme_walk::Glob>,
}

/// Precompiled `-t` / `-T` filter applied to walked file basenames (last matching rule wins).
#[derive(Clone, Debug)]
pub struct TypeFilter {
pub(crate) rules: Vec<TypeRule>,
pub has_inc: bool,
pub has_exc: bool,
}

pub(crate) fn clone_type_rule(rule: &TypeRule) -> TypeRule {
let mut exts: Vec<Str> = Vec::with_capacity(rule.exts.len());
for s in rule.exts.iter() {
exts.push(rt::owned(&s));
}
let mut globs: Vec<heme_walk::Glob> = Vec::with_capacity(rule.globs.len());
for g in rule.globs.iter() {
globs.push(g.clone());
}
let mut neg_globs: Vec<heme_walk::Glob> = Vec::with_capacity(rule.neg_globs.len());
for g in rule.neg_globs.iter() {
neg_globs.push(g.clone());
}
TypeRule { include: rule.include, exts, globs, neg_globs }
}

/// A deep copy: `TypeFilter` owns its vectors, so `Options` copies are explicit.
pub fn clone_type_filter(tf: &TypeFilter) -> TypeFilter {
let mut rules: Vec<TypeRule> = Vec::with_capacity(tf.rules.len());
for r in tf.rules.iter() {
rules.push(clone_type_rule(r));
}
TypeFilter { rules, has_inc: tf.has_inc, has_exc: tf.has_exc }
}

impl TypeFilter {
pub fn empty() -> TypeFilter {
TypeFilter { rules: Vec::new(), has_inc: false, has_exc: false }
}
}

/// Every type from `rg 16.0.0 --type-list` verbatim (231 names), plus `blood` and bgrep's
/// long-standing aliases (`rs`, `rb`, `kt`, `yml`, ...) so existing `-t` flags keep resolving.
/// The pairs stay a literal (never a `const`) so every reader keeps the static `str` bytes and the
/// per-entry copies stay allocation-free.
pub(crate) fn builtin_type_pairs() -> [(Str, Str); 249] {
[(Str::lit("ada"), Str::lit("*.adb, *.ads")), (Str::lit("agda"), Str::lit("*.agda, *.lagda")), (Str::lit("aidl"), Str::lit("*.aidl")), (Str::lit("alire"), Str::lit("alire.toml")), (Str::lit("amake"), Str::lit("*.bp, *.mk")), (Str::lit("asciidoc"), Str::lit("*.adoc, *.asc, *.asciidoc")), (Str::lit("asm"), Str::lit("*.S, *.asm, *.s")), (Str::lit("asp"), Str::lit("*.ascx, *.ascx.cs, *.ascx.vb, *.asp, *.aspx, *.aspx.cs, *.aspx.vb")), (Str::lit("ats"), Str::lit("*.ats, *.dats, *.hats, *.sats")), (Str::lit("avro"), Str::lit("*.avdl, *.avpr, *.avsc")), (Str::lit("awk"), Str::lit("*.awk")), (Str::lit("bat"), Str::lit("*.bat")), (Str::lit("batch"), Str::lit("*.bat")), (Str::lit("bazel"), Str::lit("*.BUILD, *.bazel, *.bazelrc, *.bzl, BUILD, MODULE.bazel, WORKSPACE, WORKSPACE.bazel, WORKSPACE.bzlmod")), (Str::lit("bitbake"), Str::lit("*.bb, *.bbappend, *.bbclass, *.conf, *.inc")), (Str::lit("blood"), Str::lit("*.blood")), (Str::lit("boxlang"), Str::lit("*.bx, *.bxm, *.bxs")), (Str::lit("brotli"), Str::lit("*.br")), (Str::lit("buildstream"), Str::lit("*.bst")), (Str::lit("bzip2"), Str::lit("*.bz2, *.tbz2")), (Str::lit("c"), Str::lit("*.[chH], *.[chH].in, *.cats")), (Str::lit("c3"), Str::lit("*.c3, *.c3i, *.c3t")), (Str::lit("cabal"), Str::lit("*.cabal")), (Str::lit("candid"), Str::lit("*.did")), (Str::lit("carp"), Str::lit("*.carp")), (Str::lit("cbor"), Str::lit("*.cbor")), (Str::lit("ceylon"), Str::lit("*.ceylon")), (Str::lit("cfg"), Str::lit("*.cfg, *.conf, *.config, *.ini")), (Str::lit("cfml"), Str::lit("*.cfc, *.cfm")), (Str::lit("clj"), Str::lit("*.clj, *.cljc, *.cljs, *.cljx")), (Str::lit("clojure"), Str::lit("*.clj, *.cljc, *.cljs, *.cljx")), (Str::lit("cmake"), Str::lit("*.cmake, CMakeLists.txt")), (Str::lit("cmd"), Str::lit("*.bat, *.cmd")), (Str::lit("cml"), Str::lit("*.cml")), (Str::lit("coffeescript"), Str::lit("*.coffee")), (Str::lit("config"), Str::lit("*.cfg, *.conf, *.config, *.ini")), (Str::lit("container"), Str::lit("*Containerfile*, *Dockerfile*")), (Str::lit("coq"), Str::lit("*.v")), (Str::lit("cpp"), Str::lit("*.[ChH], *.[ChH].in, *.[ch]pp, *.[ch]pp.in, *.[ch]xx, *.[ch]xx.in, *.cc, *.cc.in, *.hh, *.hh.in, *.inl")), (Str::lit("creole"), Str::lit("*.creole")), (Str::lit("crystal"), Str::lit("*.cr, *.ecr, Projectfile, shard.yml")), (Str::lit("cs"), Str::lit("*.cs")), (Str::lit("csharp"), Str::lit("*.cs")), (Str::lit("cshtml"), Str::lit("*.cshtml")), (Str::lit("csproj"), Str::lit("*.csproj")), (Str::lit("css"), Str::lit("*.css, *.scss")), (Str::lit("csv"), Str::lit("*.csv")), (Str::lit("cuda"), Str::lit("*.cu, *.cuh")), (Str::lit("cython"), Str::lit("*.pxd, *.pxi, *.pyx")), (Str::lit("d"), Str::lit("*.d")), (Str::lit("dart"), Str::lit("*.dart")), (Str::lit("devicetree"), Str::lit("*.dts, *.dtsi, *.dtso")), (Str::lit("dhall"), Str::lit("*.dhall")), (Str::lit("diff"), Str::lit("*.diff, *.patch")), (Str::lit("dita"), Str::lit("*.dita, *.ditamap, *.ditaval")), (Str::lit("docker"), Str::lit("*Dockerfile*")), (Str::lit("dockercompose"), Str::lit("docker-compose.*.yml, docker-compose.yml")), (Str::lit("dockerfile"), Str::lit("*Dockerfile*")), (Str::lit("dts"), Str::lit("*.dts, *.dtsi")), (Str::lit("dvc"), Str::lit("*.dvc, Dvcfile")), (Str::lit("ebuild"), Str::lit("*.ebuild, *.eclass")), (Str::lit("edn"), Str::lit("*.edn")), (Str::lit("elisp"), Str::lit("*.el")), (Str::lit("elixir"), Str::lit("*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd")), (Str::lit("elm"), Str::lit("*.elm")), (Str::lit("erb"), Str::lit("*.erb")), (Str::lit("erl"), Str::lit("*.erl, *.hrl")), (Str::lit("erlang"), Str::lit("*.erl, *.hrl")), (Str::lit("ex"), Str::lit("*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd")), (Str::lit("fennel"), Str::lit("*.fnl")), (Str::lit("fidl"), Str::lit("*.fidl")), (Str::lit("fish"), Str::lit("*.fish")), (Str::lit("flatbuffers"), Str::lit("*.fbs")), (Str::lit("fortran"), Str::lit("*.F, *.F77, *.F90, *.F95, *.f, *.f77, *.f90, *.f95, *.pfo")), (Str::lit("fsharp"), Str::lit("*.fs, *.fsi, *.fsx")), (Str::lit("fut"), Str::lit("*.fut")), (Str::lit("gap"), Str::lit("*.g, *.gap, *.gd, *.gi, *.tst")), (Str::lit("gdscript"), Str::lit("*.gd")), (Str::lit("gleam"), Str::lit("*.gleam")), (Str::lit("glsl"), Str::lit("*.comp, *.frag, *.geom, *.glsl, *.tesc, *.tese, *.vert")), (Str::lit("gn"), Str::lit("*.gn, *.gni")), (Str::lit("go"), Str::lit("*.go")), (Str::lit("gprbuild"), Str::lit("*.gpr")), (Str::lit("gradle"), Str::lit("*.gradle, *.gradle.kts, gradle-wrapper.*, gradle.properties, gradlew, gradlew.bat")), (Str::lit("graphql"), Str::lit("*.graphql, *.graphqls")), (Str::lit("groovy"), Str::lit("*.gradle, *.groovy")), (Str::lit("gzip"), Str::lit("*.gz, *.tgz")), (Str::lit("h"), Str::lit("*.h, *.hh, *.hpp")), (Str::lit("haml"), Str::lit("*.haml")), (Str::lit("hare"), Str::lit("*.ha")), (Str::lit("haskell"), Str::lit("*.c2hs, *.cpphs, *.hs, *.hsc, *.lhs")), (Str::lit("hbs"), Str::lit("*.hbs")), (Str::lit("hs"), Str::lit("*.hs, *.lhs")), (Str::lit("html"), Str::lit("*.ejs, *.htm, *.html")), (Str::lit("hurl"), Str::lit("*.hurl")), (Str::lit("hy"), Str::lit("*.hy")), (Str::lit("idris"), Str::lit("*.idr, *.lidr")), (Str::lit("ini"), Str::lit("*.cfg, *.conf, *.config, *.ini")), (Str::lit("janet"), Str::lit("*.janet")), (Str::lit("java"), Str::lit("*.java, *.jsp, *.jspx, *.properties")), (Str::lit("javascript"), Str::lit("*.cjs, *.js, *.jsx, *.mjs, *.vue")), (Str::lit("jinja"), Str::lit("*.j2, *.jinja, *.jinja2")), (Str::lit("jl"), Str::lit("*.jl")), (Str::lit("js"), Str::lit("*.cjs, *.js, *.jsx, *.mjs, *.vue")), (Str::lit("json"), Str::lit("*.json, *.sarif, composer.lock")), (Str::lit("jsonl"), Str::lit("*.jsonl")), (Str::lit("julia"), Str::lit("*.jl")), (Str::lit("jupyter"), Str::lit("*.ipynb, *.jpynb")), (Str::lit("k"), Str::lit("*.k")), (Str::lit("kconfig"), Str::lit("Kconfig, Kconfig.*")), (Str::lit("kotlin"), Str::lit("*.kt, *.kts")), (Str::lit("kt"), Str::lit("*.kt, *.kts")), (Str::lit("lean"), Str::lit("*.lean")), (Str::lit("less"), Str::lit("*.less")), (Str::lit("license"), Str::lit("*[.-]LICEN[CS]E*, AGPL-*[0-9]*, APACHE-*[0-9]*, BSD-*[0-9]*, CC-BY-*, COPYING, COPYING[.-]*, COPYRIGHT, COPYRIGHT[.-]*, EULA, EULA[.-]*, GFDL-*[0-9]*, GNU-*[0-9]*, GPL-*[0-9]*, LGPL-*[0-9]*, LICEN[CS]E, LICEN[CS]E[.-]*, MIT-*[0-9]*, MPL-*[0-9]*, NOTICE, NOTICE[.-]*, OFL-*[0-9]*, PATENTS, PATENTS[.-]*, UNLICEN[CS]E, UNLICEN[CS]E[.-]*, agpl[.-]*, gpl[.-]*, lgpl[.-]*, licen[cs]e, licen[cs]e.*")), (Str::lit("lilypond"), Str::lit("*.ily, *.ly")), (Str::lit("lisp"), Str::lit("*.el, *.jl, *.lisp, *.lsp")), (Str::lit("llvm"), Str::lit("*.ll")), (Str::lit("lock"), Str::lit("*.lock, .terraform.lock.hcl, gradle.lockfile, package-lock.json, pnpm-lock.yaml, pylock*.toml")), (Str::lit("log"), Str::lit("*.log")), (Str::lit("lua"), Str::lit("*.lua")), (Str::lit("lz4"), Str::lit("*.lz4")), (Str::lit("lzma"), Str::lit("*.lzma")), (Str::lit("m4"), Str::lit("*.ac, *.m4")), (Str::lit("make"), Str::lit("*.mak, *.mk, Makefile.*, [Gg][Nn][Uu]makefile, [Gg][Nn][Uu]makefile.am, [Gg][Nn][Uu]makefile.in, [Mm]akefile, [Mm]akefile.am, [Mm]akefile.in")), (Str::lit("mako"), Str::lit("*.mako, *.mao")), (Str::lit("man"), Str::lit("*.[0-9][cEFMmpSx], *.[0-9lnpx]")), (Str::lit("markdown"), Str::lit("*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn")), (Str::lit("matlab"), Str::lit("*.m")), (Str::lit("md"), Str::lit("*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn")), (Str::lit("meson"), Str::lit("meson.build, meson.options, meson_options.txt")), (Str::lit("metal"), Str::lit("*.metal")), (Str::lit("minified"), Str::lit("*.min.css, *.min.html, *.min.js")), (Str::lit("mint"), Str::lit("*.mint")), (Str::lit("mk"), Str::lit("mkfile")), (Str::lit("ml"), Str::lit("*.ml")), (Str::lit("mojo"), Str::lit("*.mojo")), (Str::lit("motoko"), Str::lit("*.mo")), (Str::lit("msbuild"), Str::lit("*.csproj, *.fsproj, *.proj, *.props, *.sln, *.slnf, *.slnx, *.targets, *.vcxproj")), (Str::lit("nim"), Str::lit("*.nim, *.nimble, *.nimf, *.nims")), (Str::lit("ninja"), Str::lit("*.ninja")), (Str::lit("nix"), Str::lit("*.nix")), (Str::lit("objc"), Str::lit("*.h, *.m")), (Str::lit("objcpp"), Str::lit("*.h, *.mm")), (Str::lit("ocaml"), Str::lit("*.ml, *.mli, *.mll, *.mly")), (Str::lit("org"), Str::lit("*.org, *.org_archive")), (Str::lit("pants"), Str::lit("BUILD")), (Str::lit("pascal"), Str::lit("*.dpr, *.inc, *.lpr, *.pas, *.pp")), (Str::lit("pdf"), Str::lit("*.pdf")), (Str::lit("perl"), Str::lit("*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t")), (Str::lit("php"), Str::lit("*.php, *.php3, *.php4, *.php5, *.php7, *.php8, *.pht, *.phtml")), (Str::lit("pkgbuild"), Str::lit("PKGBUILD")), (Str::lit("pl"), Str::lit("*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t")), (Str::lit("po"), Str::lit("*.po")), (Str::lit("pod"), Str::lit("*.pod")), (Str::lit("postscript"), Str::lit("*.eps, *.ps")), (Str::lit("powershell"), Str::lit("*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml")), (Str::lit("prolog"), Str::lit("*.P, *.pl, *.pro, *.prolog")), (Str::lit("proto"), Str::lit("*.proto")), (Str::lit("protobuf"), Str::lit("*.proto")), (Str::lit("ps"), Str::lit("*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml")), (Str::lit("puppet"), Str::lit("*.epp, *.erb, *.pp, *.rb")), (Str::lit("purs"), Str::lit("*.purs")), (Str::lit("pwsh"), Str::lit("*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml")), (Str::lit("py"), Str::lit("*.py, *.pyi")), (Str::lit("python"), Str::lit("*.py, *.pyi")), (Str::lit("qmake"), Str::lit("*.prf, *.pri, *.pro")), (Str::lit("qml"), Str::lit("*.qml")), (Str::lit("qrc"), Str::lit("*.qrc")), (Str::lit("qui"), Str::lit("*.ui")), (Str::lit("r"), Str::lit("*.R, *.Rmd, *.Rnw, *.r, *.rmd, *.rnw")), (Str::lit("racket"), Str::lit("*.rkt")), (Str::lit("raku"), Str::lit("*.p6, *.pl6, *.pm6, *.raku, *.rakudoc, *.rakumod, *.rakutest")), (Str::lit("rb"), Str::lit("*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru")), (Str::lit("rdoc"), Str::lit("*.rdoc")), (Str::lit("readme"), Str::lit("*README, README*")), (Str::lit("reasonml"), Str::lit("*.re, *.rei")), (Str::lit("red"), Str::lit("*.r, *.red, *.reds")), (Str::lit("rego"), Str::lit("*.rego")), (Str::lit("rescript"), Str::lit("*.res, *.resi")), (Str::lit("robot"), Str::lit("*.robot")), (Str::lit("rocq"), Str::lit("*.v")), (Str::lit("rs"), Str::lit("*.rs")), (Str::lit("rst"), Str::lit("*.rst")), (Str::lit("ruby"), Str::lit("*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru")), (Str::lit("rust"), Str::lit("*.rs")), (Str::lit("sass"), Str::lit("*.sass, *.scss")), (Str::lit("scala"), Str::lit("*.sbt, *.scala")), (Str::lit("scdoc"), Str::lit("*.scd, *.scdoc")), (Str::lit("scheme"), Str::lit("*.sc, *.scm, *.sld, *.ss")), (Str::lit("scss"), Str::lit("*.scss")), (Str::lit("seed7"), Str::lit("*.s7i, *.sd7")), (Str::lit("sh"), Str::lit("*.bash, *.bashrc, *.csh, *.cshrc, *.env, *.ksh, *.kshrc, *.sh, *.tcsh, *.zsh, .bash_login, .bash_logout, .bash_profile, .bashrc, .cshrc, .env, .kshrc, .login, .logout, .profile, .tcshrc, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, bash_login, bash_logout, bash_profile, bashrc, profile, zlogin, zlogout, zprofile, zshenv, zshrc")), (Str::lit("slim"), Str::lit("*.skim, *.slim, *.slime")), (Str::lit("smarty"), Str::lit("*.tpl")), (Str::lit("sml"), Str::lit("*.sig, *.sml")), (Str::lit("sol"), Str::lit("*.sol")), (Str::lit("solidity"), Str::lit("*.sol")), (Str::lit("soy"), Str::lit("*.soy")), (Str::lit("spark"), Str::lit("*.spark")), (Str::lit("spec"), Str::lit("*.spec")), (Str::lit("sql"), Str::lit("*.psql, *.sql")), (Str::lit("ssa"), Str::lit("*.ssa")), (Str::lit("stylus"), Str::lit("*.styl")), (Str::lit("sv"), Str::lit("*.h, *.sv, *.svh, *.v, *.vg")), (Str::lit("svelte"), Str::lit("*.svelte, *.svelte.ts")), (Str::lit("svg"), Str::lit("*.svg")), (Str::lit("swift"), Str::lit("*.swift")), (Str::lit("swig"), Str::lit("*.def, *.i")), (Str::lit("systemd"), Str::lit("*.automount, *.conf, *.device, *.link, *.mount, *.path, *.scope, *.service, *.slice, *.socket, *.swap, *.target, *.timer")), (Str::lit("taskpaper"), Str::lit("*.taskpaper")), (Str::lit("tcl"), Str::lit("*.tcl")), (Str::lit("tex"), Str::lit("*.bib, *.cls, *.dtx, *.ins, *.ltx, *.sty, *.tex")), (Str::lit("texinfo"), Str::lit("*.texi")), (Str::lit("textile"), Str::lit("*.textile")), (Str::lit("tf"), Str::lit("*.terraform.lock.hcl, *.terraformrc, *.tf, *.tf.json, *.tfrc, *.tfvars, *.tfvars.json, terraform.rc")), (Str::lit("thrift"), Str::lit("*.thrift")), (Str::lit("toit"), Str::lit("*.toit")), (Str::lit("toml"), Str::lit("*.toml, Cargo.lock")), (Str::lit("ts"), Str::lit("*.cts, *.mts, *.ts, *.tsx")), (Str::lit("twig"), Str::lit("*.twig")), (Str::lit("txt"), Str::lit("*.txt")), (Str::lit("typescript"), Str::lit("*.cts, *.mts, *.ts, *.tsx")), (Str::lit("typoscript"), Str::lit("*.ts, *.typoscript")), (Str::lit("typst"), Str::lit("*.typ")), (Str::lit("usd"), Str::lit("*.usd, *.usda, *.usdc")), (Str::lit("v"), Str::lit("*.v, *.vsh")), (Str::lit("vala"), Str::lit("*.vala")), (Str::lit("vb"), Str::lit("*.vb")), (Str::lit("vcl"), Str::lit("*.vcl")), (Str::lit("verilog"), Str::lit("*.sv, *.svh, *.v, *.vh")), (Str::lit("vhdl"), Str::lit("*.vhd, *.vhdl")), (Str::lit("vim"), Str::lit("*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc")), (Str::lit("vimscript"), Str::lit("*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc")), (Str::lit("vue"), Str::lit("*.vue")), (Str::lit("wasm"), Str::lit("*.wasm, *.wat")), (Str::lit("webidl"), Str::lit("*.idl, *.webidl, *.widl")), (Str::lit("wgsl"), Str::lit("*.wgsl")), (Str::lit("wiki"), Str::lit("*.mediawiki, *.wiki")), (Str::lit("xml"), Str::lit("*.dtd, *.rng, *.sch, *.xhtml, *.xjb, *.xml, *.xml.dist, *.xsd, *.xsl, *.xslt")), (Str::lit("xz"), Str::lit("*.txz, *.xz")), (Str::lit("yacc"), Str::lit("*.y")), (Str::lit("yaml"), Str::lit("*.yaml, *.yml")), (Str::lit("yang"), Str::lit("*.yang")), (Str::lit("yml"), Str::lit("*.yaml, *.yml")), (Str::lit("z"), Str::lit("*.Z")), (Str::lit("zig"), Str::lit("*.zig")), (Str::lit("zsh"), Str::lit("*.zsh, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, zlogin, zlogout, zprofile, zshenv, zshrc")), (Str::lit("zstd"), Str::lit("*.zst, *.zstd"))]
}

pub(crate) fn split_csv_globs(csv: &str) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut i: u64 = 0;
while i < csv.len() as u64 {
while i < csv.len() as u64 && (csv.as_bytes()[i as usize] == b' ' || csv.as_bytes()[i as usize] == b',') {
i += 1;
}
if i >= csv.len() as u64 {
break;
}
let start: u64 = i;
while i < csv.len() as u64 && csv.as_bytes()[i as usize] != b',' {
i += 1;
}
let mut end: u64 = i;
while end > start && csv.as_bytes()[(end - 1) as usize] == b' ' {
end -= 1;
}
if end > start {
out.push(Str::from(&csv[start as usize..end as usize]));
}
}
out
}

/// Initializes a mutable type table from all built-in ripgrep-compatible types.
pub fn type_defs_builtin() -> Vec<TypeDef> {
let pairs: [(Str, Str); 249] = builtin_type_pairs();
let mut out: Vec<TypeDef> = Vec::with_capacity(pairs.len());
for i in 0..pairs.len() as u64 {
let (name, globs) = &pairs[i as usize];
out.push(TypeDef { name: rt::owned(&name), globs: split_csv_globs(globs) });
}
out
}

pub(crate) fn find_type_def(defs: &[TypeDef], name: &str) -> Option<u64> {
for i in 0..defs.len() as u64 {
if defs[i as usize].name == *name {
return Some(i);
}
}
None
}

pub(crate) fn is_valid_type_name(name: &str) -> bool {
if name.is_empty() {
return false;
}
for i in 0..name.len() as u64 {
let c: u8 = name.as_bytes()[i as usize];
let ok: bool = (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || (c >= b'0' && c <= b'9') || c == b'_' || c == b'-';
if !ok {
return false;
}
}
true
}

/// Applies one `--type-add NAME:SPEC` rule (supporting `NAME:GLOB`, `NAME:!GLOB`, and
/// `NAME:include:OTHER`), matching `rg`'s error exit on malformed specs or unknown includes.
pub fn type_defs_add(defs: &mut Vec<TypeDef>, raw: &str) -> Result<(), Fault> {
let colon: u64 = rt::bytes::find_byte(raw.as_bytes(), 0, raw.len() as u64, b':');
if colon == 0 || colon + 1 >= raw.len() as u64 {
return Err(usage_err(rt::text(&[&"hgrep: invalid definition '", &raw, &"' (format is type:glob, e.g., html:*.html)"])));
}
let name = &raw[..colon as usize];
if !is_valid_type_name(name) {
return Err(usage_err(rt::text(&[&"hgrep: invalid type name '", &name, &"' in '", &raw, &"'"])));
}
let spec = &raw[(colon + 1) as usize..raw.len()];
let mut to_add: Vec<Str> = Vec::new();
if spec.starts_with("include:") {
let targets = &spec[8..spec.len()];
if targets.is_empty() {
return Err(usage_err(rt::text(&[&"hgrep: invalid definition '", &raw, &"' (empty include target)"])));
}
let mut pos: u64 = 0;
loop {
let comma: u64 = rt::bytes::find_byte(targets.as_bytes(), pos, targets.len() as u64, b',');
let part = &targets[pos as usize..comma as usize];
if part.is_empty() {
return Err(usage_err(rt::text(&[&"hgrep: invalid definition '", &raw, &"' (empty include target)"])));
}
match find_type_def(defs, part) {
Some(idx) => {
let mut cur: u64 = 0;
while cur < defs[idx as usize].globs.len() as u64 {
to_add.push(defs[idx as usize].globs[cur as usize].clone());
cur += 1;
}
},
None => return Err(usage_err(rt::text(&[&"hgrep: unrecognized file type: ", &part]))),
}
if comma >= targets.len() as u64 {
break;
}
pos = comma + 1;
}
} else {
validate_glob(spec)?;
to_add.push(rt::owned(&spec));
}
match find_type_def(defs, name) {
Some(idx) => {
for g in to_add.iter() {
defs[idx as usize].globs.push(rt::owned(&g));
}
Ok(())
},
None => {
defs.push(TypeDef { name: rt::owned(&name), globs: to_add });
Ok(())
},
}
}

/// Applies `--type-clear NAME`, removing all globs registered for `NAME` (no-op if absent).
pub fn type_defs_clear(defs: &mut Vec<TypeDef>, name: &str) {
if let Some(idx) = find_type_def(defs, name) {
let _removed: bool = match 'try_15: {
let _ = match remove_at(defs, idx) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(true)
} { Ok(v) => v, Err(NotFound {  }) => false, };
}
}

pub(crate) fn is_simple_ext_glob(pat: &str) -> bool {
if pat.len() < 3 || pat.as_bytes()[0] != b'*' || pat.as_bytes()[1] != b'.' {
return false;
}
for i in 2..pat.len() as u64 {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'*' || c == b'?' || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == b'/' || c == b'.' || c == b'\\' {
return false;
}
}
true
}

pub(crate) fn add_type_glob_list(pats: &[Str], exts: &mut Vec<Str>, globs: &mut Vec<heme_walk::Glob>, neg_globs: &mut Vec<heme_walk::Glob>) {
for pat in pats.iter() {
if pat.is_empty() {
continue;
}
if pat.as_bytes()[0] == b'!' {
if pat.len() > 1 {
neg_globs.push(heme_walk::Glob::parse(&Str::from(&pat[1..pat.len()])));
}
} else if is_simple_ext_glob(pat) {
exts.push(Str::from(&pat[2..pat.len()]));
} else {
globs.push(heme_walk::Glob::parse(pat));
}
}
}

pub(crate) fn def_has_neg_glob(pats: &[Str]) -> bool {
for pat in pats.iter() {
if pat.len() > 1 && pat.as_bytes()[0] == b'!' {
return true;
}
}
false
}

pub(crate) fn push_type_rule(tf: &mut TypeFilter, include: bool, exts: Vec<Str>, globs: Vec<heme_walk::Glob>, neg_globs: Vec<heme_walk::Glob>) {
if !exts.is_empty() || !globs.is_empty() {
tf.rules.push(TypeRule { include, exts, globs, neg_globs });
}
}

/// Registers a `-t`/`--type` (`include == true`) or `-T`/`--type-not` (`include == false`) rule
/// from the resolved `defs` table.
pub fn type_filter_add_from(defs: &[TypeDef], tf: &mut TypeFilter, name: &str, include: bool) -> Result<(), Fault> {
let mut exts: Vec<Str> = Vec::new();
let mut globs: Vec<heme_walk::Glob> = Vec::new();
let mut neg_globs: Vec<heme_walk::Glob> = Vec::new();
if name == "all" {
for i in 0..defs.len() as u64 {
let pats = &defs[i as usize].globs;
if def_has_neg_glob(pats) {
let mut d_exts: Vec<Str> = Vec::new();
let mut d_globs: Vec<heme_walk::Glob> = Vec::new();
let mut d_neg_globs: Vec<heme_walk::Glob> = Vec::new();
add_type_glob_list(pats, &mut d_exts, &mut d_globs, &mut d_neg_globs);
push_type_rule(tf, include, d_exts, d_globs, d_neg_globs);
} else {
add_type_glob_list(pats, &mut exts, &mut globs, &mut neg_globs);
}
}
push_type_rule(tf, include, exts, globs, neg_globs);
} else {
let idx: u64 = match find_type_def(defs, name) {
Some(k) => k,
None => return Err(usage_err(rt::text(&[&"hgrep: unrecognized file type: ", &name]))),
};
add_type_glob_list(&defs[idx as usize].globs, &mut exts, &mut globs, &mut neg_globs);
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
pub fn format_type_list_from(defs: &[TypeDef]) -> Str {
let mut names: Vec<Str> = Vec::with_capacity(defs.len());
for d in defs.iter() {
names.push(d.name.clone());
}
rt::vec_::sort(&mut names);
let mut out: Str = Str::with_capacity(4096);
for i in 0..names.len() as u64 {
if i > 0 {
rt::text::push_byte(&mut out, 10);
}
let nm = &names[i as usize];
out.push_str(nm);
out.push_str(": ");
if let Some(idx) = find_type_def(defs, nm) {
let mut gs: Vec<Str> = Vec::with_capacity(defs[idx as usize].globs.len());
for g in defs[idx as usize].globs.iter() {
gs.push(rt::owned(&g));
}
rt::vec_::sort(&mut gs);
for k in 0..gs.len() as u64 {
if k > 0 {
out.push_str(", ");
}
out.push_str(&gs[k as usize]);
}
}
}
out
}

/// Formats `--type-list` output sorted alphabetically (`name: glob1, glob2, ...`).
pub fn format_type_list() -> Str {
let pairs: [(Str, Str); 249] = builtin_type_pairs();
let mut out: Str = Str::with_capacity(4096);
for i in 0..pairs.len() as u64 {
if i > 0 {
rt::text::push_byte(&mut out, 10);
}
let (name, globs) = &pairs[i as usize];
out.push_str(name);
out.push_str(": ");
out.push_str(globs);
}
out
}

pub(crate) fn matches_type_set_bytes(name: &[u8], dot: u64, exts: &[Str], globs: &[heme_walk::Glob], neg_globs: &[heme_walk::Glob]) -> bool {
if !neg_globs.is_empty() {
let ns: Str = rt::text::from_utf8_lossy(name);
for i in 0..neg_globs.len() as u64 {
if neg_globs[i as usize].matches(&ns, heme_walk::EntryKind::File) {
return false;
}
}
}
if !exts.is_empty() {
if dot > 0 && dot < name.len() as u64 {
let elen: u64 = name.len() as u64 - dot;
for i in 0..exts.len() as u64 {
let e = &exts[i as usize];
if e.len() as u64 == elen {
let eq: bool = 'find_27: { for k in 0..elen {
if name[(dot + k) as usize] != e.as_bytes()[k as usize] {
break 'find_27 false;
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
}
if !globs.is_empty() {
let ns: Str = rt::text::from_utf8_lossy(name);
for i in 0..globs.len() as u64 {
if globs[i as usize].matches(&ns, heme_walk::EntryKind::File) {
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
let mut dot: u64 = name.len() as u64;
while dot > 0 && name[(dot - 1) as usize] != b'.' {
dot -= 1;
}
let mut i: u64 = tf.rules.len() as u64;
while i > 0 {
i -= 1;
if matches_type_set_bytes(name, dot, &tf.rules[i as usize].exts, &tf.rules[i as usize].globs, &tf.rules[i as usize].neg_globs) {
return tf.rules[i as usize].include;
}
}
!tf.has_inc
}
