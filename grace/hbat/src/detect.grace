use std.str
pub fn listing() {
    println("Plain Text:txt,text,log")
    println("Rust:rs")
    println("Blood:blood,b2")
    println("TypeScript:ts,tsx,mts,cts")
    println("JavaScript:js,jsx,mjs,cjs")
    println("Python:py,pyi,pyw")
    println("Go:go")
    println("C:c,h")
    println("C++:cpp,c++,cxx,cc,hpp,hxx,hh")
    println("JSON:json,jsonc,jsonl,ndjson")
    println("YAML:yaml,yml")
    println("TOML:toml")
    println("Markdown:md,markdown,mkd,mdx")
    println("Shell Script:sh,bash,zsh,ksh,dash,fish")
    println("SQL:sql,sqlite,postgres,psql,mysql")
    println("HTML:html,htm,xhtml,svelte,vue")
    println("XML:xml,svg,plist,xsl,xsd,csproj")
    println("CSS:css,scss,sass,less")
    println("Dockerfile:dockerfile,docker,containerfile")
    println("Diff:diff,patch,udiff")
    println("Makefile:makefile,make,mk,gnumakefile")
    println("Zig:zig,zon")
    println("Java:java")
    println("INI:ini,conf,cfg,config,properties,dotenv,env")
}
pub fn lookup(raw: str, mode: i64) -> i64 {
    let k = ","+str.to_lower(raw)+","
    if str.len(k) <= 2 || str.count_byte(k,44) != 2 { return -1 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",txt,text,log,plain,plaintext,",k) { return 0 }
    if (mode == 1 || mode == 4) && str.contains(",plain text,",k) { return 0 }
    if mode == 2 && str.contains(",go.sum,cmakelists.txt,",k) { return 0 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",rs,",k) { return 1 }
    if (mode == 1 || mode == 4) && str.contains(",rust,",k) { return 1 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",blood,b2,",k) { return 2 }
    if (mode == 1 || mode == 4) && str.contains(",blood,",k) { return 2 }
    if mode == 2 && str.contains(",package.blood,workspace.blood,",k) { return 2 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",ts,tsx,mts,cts,",k) { return 3 }
    if (mode == 1 || mode == 4) && str.contains(",typescript,",k) { return 3 }
    if mode == 3 && str.contains(",ts-node,tsx,",k) { return 3 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",js,jsx,mjs,cjs,",k) { return 4 }
    if (mode == 1 || mode == 4) && str.contains(",javascript,",k) { return 4 }
    if mode == 3 && str.contains(",node,nodejs,deno,bun,",k) { return 4 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",py,pyi,pyw,",k) { return 5 }
    if (mode == 1 || mode == 4) && str.contains(",python,python3,",k) { return 5 }
    if mode == 3 && str.contains(",python,",k) { return 5 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",go,",k) { return 6 }
    if (mode == 1 || mode == 4) && str.contains(",go,golang,",k) { return 6 }
    if mode == 2 && str.contains(",go.mod,",k) { return 6 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",c,h,",k) { return 7 }
    if (mode == 1 || mode == 4) && str.contains(",c,",k) { return 7 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",cpp,c++,cxx,cc,hpp,hxx,hh,",k) { return 8 }
    if (mode == 1 || mode == 4) && str.contains(",c++,",k) { return 8 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",json,jsonc,jsonl,ndjson,",k) { return 9 }
    if (mode == 1 || mode == 4) && str.contains(",json,",k) { return 9 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",yaml,yml,",k) { return 10 }
    if (mode == 1 || mode == 4) && str.contains(",yaml,",k) { return 10 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",toml,",k) { return 11 }
    if (mode == 1 || mode == 4) && str.contains(",toml,",k) { return 11 }
    if mode == 2 && str.contains(",cargo.lock,",k) { return 11 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",md,markdown,mkd,mdx,",k) { return 12 }
    if (mode == 1 || mode == 4) && str.contains(",markdown,",k) { return 12 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",sh,bash,zsh,ksh,dash,fish,",k) { return 13 }
    if (mode == 1 || mode == 4) && str.contains(",shell script,shell,bourne again shell (bash),",k) { return 13 }
    if mode == 2 && str.contains(",.bashrc,.zshrc,.profile,.bash_profile,.zprofile,",k) { return 13 }
    if mode == 3 && str.contains(",sh,bash,zsh,ksh,dash,fish,",k) { return 13 }
    if mode == 4 && str.contains(",console,",k) { return 13 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",sql,sqlite,postgres,psql,mysql,",k) { return 14 }
    if (mode == 1 || mode == 4) && str.contains(",sql,",k) { return 14 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",html,htm,xhtml,svelte,vue,",k) { return 15 }
    if (mode == 1 || mode == 4) && str.contains(",html,",k) { return 15 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",xml,svg,plist,xsl,xsd,csproj,",k) { return 16 }
    if (mode == 1 || mode == 4) && str.contains(",xml,",k) { return 16 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",css,scss,sass,less,",k) { return 17 }
    if (mode == 1 || mode == 4) && str.contains(",css,",k) { return 17 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",dockerfile,docker,containerfile,",k) { return 18 }
    if (mode == 1 || mode == 4) && str.contains(",dockerfile,",k) { return 18 }
    if mode == 2 && str.contains(",dockerfile,containerfile,",k) { return 18 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",diff,patch,udiff,",k) { return 19 }
    if (mode == 1 || mode == 4) && str.contains(",diff,",k) { return 19 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",makefile,make,mk,gnumakefile,",k) { return 20 }
    if (mode == 1 || mode == 4) && str.contains(",makefile,",k) { return 20 }
    if mode == 2 && str.contains(",makefile,gnumakefile,",k) { return 20 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",zig,zon,",k) { return 21 }
    if (mode == 1 || mode == 4) && str.contains(",zig,",k) { return 21 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",java,",k) { return 22 }
    if (mode == 1 || mode == 4) && str.contains(",java,",k) { return 22 }
    if (mode == 0 || mode == 1 || mode == 4) && str.contains(",ini,conf,cfg,config,properties,dotenv,env,",k) { return 23 }
    if (mode == 1 || mode == 4) && str.contains(",ini,",k) { return 23 }
    if mode == 2 && str.contains(",.gitignore,.gitattributes,.gitconfig,.editorconfig,.env,",k) { return 23 }
    -1
}
