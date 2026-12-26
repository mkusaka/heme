//! File types for `-t`, `-T`, `--type-add`, `--type-clear` and `--type-list`.
use crate::glob::{self, Glob};

#[rustfmt::skip]
const BUILTIN: [(&str, &str); 249] = [
    ("ada", "*.adb, *.ads"),
    ("agda", "*.agda, *.lagda"),
    ("aidl", "*.aidl"),
    ("alire", "alire.toml"),
    ("amake", "*.bp, *.mk"),
    ("asciidoc", "*.adoc, *.asc, *.asciidoc"),
    ("asm", "*.S, *.asm, *.s"),
    ("asp", "*.ascx, *.ascx.cs, *.ascx.vb, *.asp, *.aspx, *.aspx.cs, *.aspx.vb"),
    ("ats", "*.ats, *.dats, *.hats, *.sats"),
    ("avro", "*.avdl, *.avpr, *.avsc"),
    ("awk", "*.awk"),
    ("bat", "*.bat"),
    ("batch", "*.bat"),
    ("bazel", "*.BUILD, *.bazel, *.bazelrc, *.bzl, BUILD, MODULE.bazel, WORKSPACE, WORKSPACE.bazel, WORKSPACE.bzlmod"),
    ("bitbake", "*.bb, *.bbappend, *.bbclass, *.conf, *.inc"),
    ("blood", "*.blood"),
    ("boxlang", "*.bx, *.bxm, *.bxs"),
    ("brotli", "*.br"),
    ("buildstream", "*.bst"),
    ("bzip2", "*.bz2, *.tbz2"),
    ("c", "*.[chH], *.[chH].in, *.cats"),
    ("c3", "*.c3, *.c3i, *.c3t"),
    ("cabal", "*.cabal"),
    ("candid", "*.did"),
    ("carp", "*.carp"),
    ("cbor", "*.cbor"),
    ("ceylon", "*.ceylon"),
    ("cfg", "*.cfg, *.conf, *.config, *.ini"),
    ("cfml", "*.cfc, *.cfm"),
    ("clj", "*.clj, *.cljc, *.cljs, *.cljx"),
    ("clojure", "*.clj, *.cljc, *.cljs, *.cljx"),
    ("cmake", "*.cmake, CMakeLists.txt"),
    ("cmd", "*.bat, *.cmd"),
    ("cml", "*.cml"),
    ("coffeescript", "*.coffee"),
    ("config", "*.cfg, *.conf, *.config, *.ini"),
    ("container", "*Containerfile*, *Dockerfile*"),
    ("coq", "*.v"),
    ("cpp", "*.[ChH], *.[ChH].in, *.[ch]pp, *.[ch]pp.in, *.[ch]xx, *.[ch]xx.in, *.cc, *.cc.in, *.hh, *.hh.in, *.inl"),
    ("creole", "*.creole"),
    ("crystal", "*.cr, *.ecr, Projectfile, shard.yml"),
    ("cs", "*.cs"),
    ("csharp", "*.cs"),
    ("cshtml", "*.cshtml"),
    ("csproj", "*.csproj"),
    ("css", "*.css, *.scss"),
    ("csv", "*.csv"),
    ("cuda", "*.cu, *.cuh"),
    ("cython", "*.pxd, *.pxi, *.pyx"),
    ("d", "*.d"),
    ("dart", "*.dart"),
    ("devicetree", "*.dts, *.dtsi, *.dtso"),
    ("dhall", "*.dhall"),
    ("diff", "*.diff, *.patch"),
    ("dita", "*.dita, *.ditamap, *.ditaval"),
    ("docker", "*Dockerfile*"),
    ("dockercompose", "docker-compose.*.yml, docker-compose.yml"),
    ("dockerfile", "*Dockerfile*"),
    ("dts", "*.dts, *.dtsi"),
    ("dvc", "*.dvc, Dvcfile"),
    ("ebuild", "*.ebuild, *.eclass"),
    ("edn", "*.edn"),
    ("elisp", "*.el"),
    ("elixir", "*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd"),
    ("elm", "*.elm"),
    ("erb", "*.erb"),
    ("erl", "*.erl, *.hrl"),
    ("erlang", "*.erl, *.hrl"),
    ("ex", "*.eex, *.ex, *.exs, *.heex, *.leex, *.livemd"),
    ("fennel", "*.fnl"),
    ("fidl", "*.fidl"),
    ("fish", "*.fish"),
    ("flatbuffers", "*.fbs"),
    ("fortran", "*.F, *.F77, *.F90, *.F95, *.f, *.f77, *.f90, *.f95, *.pfo"),
    ("fsharp", "*.fs, *.fsi, *.fsx"),
    ("fut", "*.fut"),
    ("gap", "*.g, *.gap, *.gd, *.gi, *.tst"),
    ("gdscript", "*.gd"),
    ("gleam", "*.gleam"),
    ("glsl", "*.comp, *.frag, *.geom, *.glsl, *.tesc, *.tese, *.vert"),
    ("gn", "*.gn, *.gni"),
    ("go", "*.go"),
    ("gprbuild", "*.gpr"),
    ("gradle", "*.gradle, *.gradle.kts, gradle-wrapper.*, gradle.properties, gradlew, gradlew.bat"),
    ("graphql", "*.graphql, *.graphqls"),
    ("groovy", "*.gradle, *.groovy"),
    ("gzip", "*.gz, *.tgz"),
    ("h", "*.h, *.hh, *.hpp"),
    ("haml", "*.haml"),
    ("hare", "*.ha"),
    ("haskell", "*.c2hs, *.cpphs, *.hs, *.hsc, *.lhs"),
    ("hbs", "*.hbs"),
    ("hs", "*.hs, *.lhs"),
    ("html", "*.ejs, *.htm, *.html"),
    ("hurl", "*.hurl"),
    ("hy", "*.hy"),
    ("idris", "*.idr, *.lidr"),
    ("ini", "*.cfg, *.conf, *.config, *.ini"),
    ("janet", "*.janet"),
    ("java", "*.java, *.jsp, *.jspx, *.properties"),
    ("javascript", "*.cjs, *.js, *.jsx, *.mjs, *.vue"),
    ("jinja", "*.j2, *.jinja, *.jinja2"),
    ("jl", "*.jl"),
    ("js", "*.cjs, *.js, *.jsx, *.mjs, *.vue"),
    ("json", "*.json, *.sarif, composer.lock"),
    ("jsonl", "*.jsonl"),
    ("julia", "*.jl"),
    ("jupyter", "*.ipynb, *.jpynb"),
    ("k", "*.k"),
    ("kconfig", "Kconfig, Kconfig.*"),
    ("kotlin", "*.kt, *.kts"),
    ("kt", "*.kt, *.kts"),
    ("lean", "*.lean"),
    ("less", "*.less"),
    ("license", "*[.-]LICEN[CS]E*, AGPL-*[0-9]*, APACHE-*[0-9]*, BSD-*[0-9]*, CC-BY-*, COPYING, COPYING[.-]*, COPYRIGHT, COPYRIGHT[.-]*, EULA, EULA[.-]*, GFDL-*[0-9]*, GNU-*[0-9]*, GPL-*[0-9]*, LGPL-*[0-9]*, LICEN[CS]E, LICEN[CS]E[.-]*, MIT-*[0-9]*, MPL-*[0-9]*, NOTICE, NOTICE[.-]*, OFL-*[0-9]*, PATENTS, PATENTS[.-]*, UNLICEN[CS]E, UNLICEN[CS]E[.-]*, agpl[.-]*, gpl[.-]*, lgpl[.-]*, licen[cs]e, licen[cs]e.*"),
    ("lilypond", "*.ily, *.ly"),
    ("lisp", "*.el, *.jl, *.lisp, *.lsp"),
    ("llvm", "*.ll"),
    ("lock", "*.lock, .terraform.lock.hcl, gradle.lockfile, package-lock.json, pnpm-lock.yaml, pylock*.toml"),
    ("log", "*.log"),
    ("lua", "*.lua"),
    ("lz4", "*.lz4"),
    ("lzma", "*.lzma"),
    ("m4", "*.ac, *.m4"),
    ("make", "*.mak, *.mk, Makefile.*, [Gg][Nn][Uu]makefile, [Gg][Nn][Uu]makefile.am, [Gg][Nn][Uu]makefile.in, [Mm]akefile, [Mm]akefile.am, [Mm]akefile.in"),
    ("mako", "*.mako, *.mao"),
    ("man", "*.[0-9][cEFMmpSx], *.[0-9lnpx]"),
    ("markdown", "*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn"),
    ("matlab", "*.m"),
    ("md", "*.markdown, *.md, *.mdown, *.mdwn, *.mdx, *.mkd, *.mkdn"),
    ("meson", "meson.build, meson.options, meson_options.txt"),
    ("metal", "*.metal"),
    ("minified", "*.min.css, *.min.html, *.min.js"),
    ("mint", "*.mint"),
    ("mk", "mkfile"),
    ("ml", "*.ml"),
    ("mojo", "*.mojo"),
    ("motoko", "*.mo"),
    ("msbuild", "*.csproj, *.fsproj, *.proj, *.props, *.sln, *.slnf, *.slnx, *.targets, *.vcxproj"),
    ("nim", "*.nim, *.nimble, *.nimf, *.nims"),
    ("ninja", "*.ninja"),
    ("nix", "*.nix"),
    ("objc", "*.h, *.m"),
    ("objcpp", "*.h, *.mm"),
    ("ocaml", "*.ml, *.mli, *.mll, *.mly"),
    ("org", "*.org, *.org_archive"),
    ("pants", "BUILD"),
    ("pascal", "*.dpr, *.inc, *.lpr, *.pas, *.pp"),
    ("pdf", "*.pdf"),
    ("perl", "*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t"),
    ("php", "*.php, *.php3, *.php4, *.php5, *.php7, *.php8, *.pht, *.phtml"),
    ("pkgbuild", "PKGBUILD"),
    ("pl", "*.PL, *.perl, *.pl, *.plh, *.plx, *.pm, *.t"),
    ("po", "*.po"),
    ("pod", "*.pod"),
    ("postscript", "*.eps, *.ps"),
    ("powershell", "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml"),
    ("prolog", "*.P, *.pl, *.pro, *.prolog"),
    ("proto", "*.proto"),
    ("protobuf", "*.proto"),
    ("ps", "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml"),
    ("puppet", "*.epp, *.erb, *.pp, *.rb"),
    ("purs", "*.purs"),
    ("pwsh", "*.cdxml, *.ps1, *.ps1xml, *.psc1, *.psd1, *.psm1, *.psr, *.psrc, *.pssc, *.psxml"),
    ("py", "*.py, *.pyi"),
    ("python", "*.py, *.pyi"),
    ("qmake", "*.prf, *.pri, *.pro"),
    ("qml", "*.qml"),
    ("qrc", "*.qrc"),
    ("qui", "*.ui"),
    ("r", "*.R, *.Rmd, *.Rnw, *.r, *.rmd, *.rnw"),
    ("racket", "*.rkt"),
    ("raku", "*.p6, *.pl6, *.pm6, *.raku, *.rakudoc, *.rakumod, *.rakutest"),
    ("rb", "*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru"),
    ("rdoc", "*.rdoc"),
    ("readme", "*README, README*"),
    ("reasonml", "*.re, *.rei"),
    ("red", "*.r, *.red, *.reds"),
    ("rego", "*.rego"),
    ("rescript", "*.res, *.resi"),
    ("robot", "*.robot"),
    ("rocq", "*.v"),
    ("rs", "*.rs"),
    ("rst", "*.rst"),
    ("ruby", "*.gemspec, *.rake, *.rb, *.rbw, .irbrc, Gemfile, Rakefile, config.ru"),
    ("rust", "*.rs"),
    ("sass", "*.sass, *.scss"),
    ("scala", "*.sbt, *.scala"),
    ("scdoc", "*.scd, *.scdoc"),
    ("scheme", "*.sc, *.scm, *.sld, *.ss"),
    ("scss", "*.scss"),
    ("seed7", "*.s7i, *.sd7"),
    ("sh", "*.bash, *.bashrc, *.csh, *.cshrc, *.env, *.ksh, *.kshrc, *.sh, *.tcsh, *.zsh, .bash_login, .bash_logout, .bash_profile, .bashrc, .cshrc, .env, .kshrc, .login, .logout, .profile, .tcshrc, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, bash_login, bash_logout, bash_profile, bashrc, profile, zlogin, zlogout, zprofile, zshenv, zshrc"),
    ("slim", "*.skim, *.slim, *.slime"),
    ("smarty", "*.tpl"),
    ("sml", "*.sig, *.sml"),
    ("sol", "*.sol"),
    ("solidity", "*.sol"),
    ("soy", "*.soy"),
    ("spark", "*.spark"),
    ("spec", "*.spec"),
    ("sql", "*.psql, *.sql"),
    ("ssa", "*.ssa"),
    ("stylus", "*.styl"),
    ("sv", "*.h, *.sv, *.svh, *.v, *.vg"),
    ("svelte", "*.svelte, *.svelte.ts"),
    ("svg", "*.svg"),
    ("swift", "*.swift"),
    ("swig", "*.def, *.i"),
    ("systemd", "*.automount, *.conf, *.device, *.link, *.mount, *.path, *.scope, *.service, *.slice, *.socket, *.swap, *.target, *.timer"),
    ("taskpaper", "*.taskpaper"),
    ("tcl", "*.tcl"),
    ("tex", "*.bib, *.cls, *.dtx, *.ins, *.ltx, *.sty, *.tex"),
    ("texinfo", "*.texi"),
    ("textile", "*.textile"),
    ("tf", "*.terraform.lock.hcl, *.terraformrc, *.tf, *.tf.json, *.tfrc, *.tfvars, *.tfvars.json, terraform.rc"),
    ("thrift", "*.thrift"),
    ("toit", "*.toit"),
    ("toml", "*.toml, Cargo.lock"),
    ("ts", "*.cts, *.mts, *.ts, *.tsx"),
    ("twig", "*.twig"),
    ("txt", "*.txt"),
    ("typescript", "*.cts, *.mts, *.ts, *.tsx"),
    ("typoscript", "*.ts, *.typoscript"),
    ("typst", "*.typ"),
    ("usd", "*.usd, *.usda, *.usdc"),
    ("v", "*.v, *.vsh"),
    ("vala", "*.vala"),
    ("vb", "*.vb"),
    ("vcl", "*.vcl"),
    ("verilog", "*.sv, *.svh, *.v, *.vh"),
    ("vhdl", "*.vhd, *.vhdl"),
    ("vim", "*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc"),
    ("vimscript", "*.vim, .gvimrc, .vimrc, _gvimrc, _vimrc, gvimrc, vimrc"),
    ("vue", "*.vue"),
    ("wasm", "*.wasm, *.wat"),
    ("webidl", "*.idl, *.webidl, *.widl"),
    ("wgsl", "*.wgsl"),
    ("wiki", "*.mediawiki, *.wiki"),
    ("xml", "*.dtd, *.rng, *.sch, *.xhtml, *.xjb, *.xml, *.xml.dist, *.xsd, *.xsl, *.xslt"),
    ("xz", "*.txz, *.xz"),
    ("yacc", "*.y"),
    ("yaml", "*.yaml, *.yml"),
    ("yang", "*.yang"),
    ("yml", "*.yaml, *.yml"),
    ("z", "*.Z"),
    ("zig", "*.zig"),
    ("zsh", "*.zsh, .zlogin, .zlogout, .zprofile, .zshenv, .zshrc, zlogin, zlogout, zprofile, zshenv, zshrc"),
    ("zstd", "*.zst, *.zstd"),
];

#[derive(Clone)]
pub struct Defs(Vec<(String, Vec<String>)>);

#[derive(Clone, Default)]
pub struct Filter {
    rules: Vec<Rule>,
    pub has_include: bool,
    pub has_exclude: bool,
}

#[derive(Clone)]
struct Rule {
    include: bool,
    /// Extensions from plain `*.ext` globs.
    exts: Vec<Vec<u8>>,
    globs: Vec<Glob>,
    not: Vec<Glob>,
}

impl Defs {
    pub fn builtin() -> Defs {
        Defs(
            BUILTIN
                .iter()
                .map(|(n, g)| (n.to_string(), g.split(", ").map(str::to_string).collect()))
                .collect(),
        )
    }

    fn get(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|d| d.0 == name)
    }

    /// Applies `NAME:GLOB` or `NAME:include:OTHER,...`.
    pub fn add(&mut self, raw: &str) -> Result<(), String> {
        let bad = || format!("invalid definition '{raw}' (format is type:glob, e.g., html:*.html)");
        let (name, spec) = raw.split_once(':').ok_or_else(bad)?;
        if name.is_empty() || spec.is_empty() {
            return Err(bad());
        }
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(format!("invalid type name '{name}' in '{raw}'"));
        }
        let mut globs = vec![];
        if let Some(targets) = spec.strip_prefix("include:") {
            for t in targets.split(',') {
                if t.is_empty() {
                    return Err(format!("invalid definition '{raw}' (empty include target)"));
                }
                let i = self
                    .get(t)
                    .ok_or_else(|| format!("unrecognized file type: {t}"))?;
                globs.extend(self.0[i].1.iter().cloned());
            }
        } else {
            glob::validate(spec).map_err(|e| format!("error parsing glob '{spec}': {e}"))?;
            globs.push(spec.to_string());
        }
        match self.get(name) {
            Some(i) => self.0[i].1.extend(globs),
            None => self.0.push((name.to_string(), globs)),
        }
        Ok(())
    }

    pub fn clear(&mut self, name: &str) {
        if let Some(i) = self.get(name) {
            self.0.remove(i);
        }
    }

    pub fn list(&self) -> String {
        let mut rows: Vec<String> = vec![];
        let mut defs: Vec<_> = self.0.iter().collect();
        defs.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, globs) in defs {
            let mut g = globs.clone();
            g.sort();
            rows.push(format!("{name}: {}", g.join(", ")));
        }
        rows.join("\n")
    }
}

impl Rule {
    fn new<'a>(include: bool, globs: impl Iterator<Item = &'a String>) -> Rule {
        let mut r = Rule {
            include,
            exts: vec![],
            globs: vec![],
            not: vec![],
        };
        for g in globs {
            if let Some(n) = g.strip_prefix('!') {
                if !n.is_empty() {
                    r.not.push(Glob::parse(n.as_bytes(), false));
                }
            } else if let Some(e) = g.strip_prefix("*.")
                && !e.is_empty()
                && !e.contains(['*', '?', '[', ']', '{', '}', '/', '.', '\\'])
            {
                r.exts.push(e.as_bytes().to_vec());
            } else {
                r.globs.push(Glob::parse(g.as_bytes(), false));
            }
        }
        r
    }

    fn matches(&self, name: &[u8]) -> bool {
        if self.not.iter().any(|g| g.matches(name, 0, false)) {
            return false;
        }
        memchr::memrchr(b'.', name)
            .is_some_and(|d| self.exts.iter().any(|e| e[..] == name[d + 1..]))
            || self.globs.iter().any(|g| g.matches(name, 0, false))
    }
}

impl Filter {
    pub fn add(&mut self, defs: &Defs, name: &str, include: bool) -> Result<(), String> {
        let mut rules = vec![];
        if name == "all" {
            let negated = |g: &[String]| g.iter().any(|g| g.len() > 1 && g.starts_with('!'));
            rules.extend(
                defs.0
                    .iter()
                    .filter(|d| negated(&d.1))
                    .map(|d| Rule::new(include, d.1.iter())),
            );
            let rest = defs.0.iter().filter(|d| !negated(&d.1));
            rules.push(Rule::new(include, rest.flat_map(|d| d.1.iter())));
        } else {
            let i = defs
                .get(name)
                .ok_or_else(|| format!("unrecognized file type: {name}"))?;
            rules.push(Rule::new(include, defs.0[i].1.iter()));
        }
        self.rules.extend(
            rules
                .into_iter()
                .filter(|r| !r.exts.is_empty() || !r.globs.is_empty()),
        );
        if include {
            self.has_include = true;
        } else {
            self.has_exclude = true;
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.has_include || self.has_exclude
    }

    /// The last flag whose type matches `name` decides.
    pub fn allows(&self, name: &[u8]) -> bool {
        self.rules
            .iter()
            .rev()
            .find(|r| r.matches(name))
            .map_or(!self.has_include, |r| r.include)
    }
}
