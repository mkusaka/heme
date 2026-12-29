use std.str
use theme
use detect
use scan
use chrome
fn bt_lang_head(path: str,s: str) -> i64 { scan.detect_lang(path,Bytes.from_str(s)) }
fn bt_lang(path: str) -> i64 { bt_lang_head(path,"") }
fn bt_strip_str(s: str) -> str {
    var pending=0
    let b=scan.strip_into(Bytes.from_str(s),mut pending)
    b.to_str()
}

test "parse_lang_name takes canonical names and aliases, rejecting unknowns" {
    assert(detect.lookup(str.trim("rs"),1) == 1)
    assert(detect.lookup(str.trim(" Rust "),1) == 1)
    assert(detect.lookup(str.trim("python3"),1) == 5)
    assert(detect.lookup(str.trim("c++"),1) == 8)
    assert(detect.lookup(str.trim("shell script"),1) == 13)
    assert(detect.lookup(str.trim("gnumakefile"),1) == 20)
    assert(detect.lookup(str.trim("dotenv"),1) == 23)
    assert(detect.lookup(str.trim("txt"),1) == 0)
    assert(detect.lookup("klingon",1)==-1)
}

test "theme aliases map to their built-in ids" {
    assert(theme.lookup("monokai",1)==0)
    assert(theme.lookup("default",1)==0)
    assert(theme.lookup("dark",1)==0)
    assert(theme.lookup("LIGHT",1)==3)
    assert(theme.lookup("Monokai Extended",1)==0)
    assert(theme.lookup("monokai-extended",1)==0)
    assert(theme.lookup("dracula",1)==5)
    assert(theme.lookup("nord",1)==4)
    assert(theme.lookup("ansi",1)==10)
    assert(theme.lookup("ansi16",1)==10)
    assert(theme.lookup("1337",1)==11)
    assert(theme.lookup("leet",1)==11)
    assert(theme.lookup("tokyonight",1)==9)
    assert(theme.lookup("Tokyo Night",1)==9)
    assert(theme.lookup("one-half-dark",1)==1)
    assert(theme.lookup("one half light",1)==2)
    assert(theme.lookup("solarized",1)==6)
    assert(theme.lookup("solarized-light",1)==7)
    assert(theme.lookup("gruvbox",1)==8)
    assert(theme.lookup("github-light",1)==3)
}

test "special basenames are recognized without an extension" {
    assert(bt_lang("Dockerfile") == 18)
    assert(bt_lang("Dockerfile.prod") == 18)
    assert(bt_lang("/x/y/Makefile") == 20)
    assert(bt_lang("Cargo.lock") == 11)
    assert(bt_lang("package.blood") == 2)
    assert(bt_lang(".bashrc") == 13)
    assert(bt_lang(".env") == 23)
    assert(bt_lang("go.mod") == 6)
    assert(bt_lang("CMakeLists.txt") == 0)
}

test "all twenty-four registered extensions map to their language" {
    assert(bt_lang("a.txt") == 0)
    assert(bt_lang("a.rs") == 1)
    assert(bt_lang("a.blood") == 2)
    assert(bt_lang("a.ts") == 3)
    assert(bt_lang("a.js") == 4)
    assert(bt_lang("a.py") == 5)
    assert(bt_lang("a.go") == 6)
    assert(bt_lang("a.c") == 7)
    assert(bt_lang("a.cpp") == 8)
    assert(bt_lang("a.json") == 9)
    assert(bt_lang("a.yaml") == 10)
    assert(bt_lang("a.toml") == 11)
    assert(bt_lang("a.md") == 12)
    assert(bt_lang("a.sh") == 13)
    assert(bt_lang("a.sql") == 14)
    assert(bt_lang("a.html") == 15)
    assert(bt_lang("a.xml") == 16)
    assert(bt_lang("a.css") == 17)
    assert(bt_lang("a.dockerfile") == 18)
    assert(bt_lang("a.diff") == 19)
    assert(bt_lang("a.mk") == 20)
    assert(bt_lang("a.zig") == 21)
    assert(bt_lang("a.java") == 22)
    assert(bt_lang("a.ini") == 23)
    assert(bt_lang("A.RS") == 1)
}

test "shebangs pick the interpreter, and an extension wins over one" {
    assert(bt_lang_head("script", "#!/usr/bin/env sh -c 'node x'") == 13)
    assert(bt_lang_head("script", "#!/usr/bin/env -S sh -c 'node x'") == 13)
    assert(bt_lang_head("script", "#!/usr/bin/env -u NODE FOO=python /bin/zsh -c node") == 13)
    assert(bt_lang_head("script", "#!/opt/node/bin/dash -c python") == 13)
    assert(bt_lang_head("script", "#! /usr/bin/python3.12 -u") == 5)
    assert(bt_lang_head("script", "#!/bin/notsh node") == 0)
    assert(bt_lang_head("script", "#!/usr/bin/env pythonista") == 0)
    assert(bt_lang_head("script", "#!/usr/bin/env -S") == 0)
    assert(bt_lang_head("script", "#!/usr/bin/env python3") == 5)
    assert(bt_lang_head("script", "#!/bin/bash") == 13)
    assert(bt_lang_head("script", "#!/usr/bin/env node") == 4)
    assert(bt_lang_head("script", "#!/usr/bin/env ts-node") == 3)
    assert(bt_lang_head("script", "#!/usr/bin/env deno") == 4)
    assert(bt_lang_head("script.rs", "#!/bin/bash") == 1)
}

test "first-line heuristics recognize XML, HTML, diffs and JSON" {
    assert(bt_lang_head("stdin", "<?xml version=\"1.0\"?>") == 16)
    assert(bt_lang_head("stdin", "<!DOCTYPE html>") == 15)
    assert(bt_lang_head("stdin", "  <html lang=\"en\">") == 15)
    assert(bt_lang_head("stdin", "diff --git a/x b/x") == 19)
    assert(bt_lang_head("stdin", "--- a/x") == 19)
    assert(bt_lang_head("stdin", "{\"a\":1}") == 9)
    assert(bt_lang_head("stdin", "[1,2]") == 9)
    assert(bt_lang_head("stdin", "[dependencies]") == 0)
    assert(bt_lang_head("stdin", "plain words") == 0)
}

test "format_file_size rounds through B, KB, MB and GB" {
    assert(chrome.format_file_size(0) == "0 B")
    assert(chrome.format_file_size(61) == "61 B")
    assert(chrome.format_file_size(999) == "999 B")
    assert(chrome.format_file_size(1000) == "1.0 KB")
    assert(chrome.format_file_size(1048576) == "1048.6 KB")
    assert(chrome.format_file_size(1500000) == "1.5 MB")
    assert(chrome.format_file_size(2000000000) == "2.0 GB")
    assert(chrome.format_file_size(1049) == "1.0 KB")
    assert(chrome.format_file_size(1050) == "1.1 KB")
    assert(chrome.format_file_size(-1) == "18446744073.7 GB")
}

test "strip_ansi_into leaves plain text and removes CSI and OSC sequences" {
    assert(bt_strip_str("plain text\n") == "plain text\n")
    assert(bt_strip_str("\x1b[1;31mred\x1b[0m") == "red")
    assert(bt_strip_str("\x1b]8;;http://x\x07link\x1b]8;;\x07") == "link")
    assert(bt_strip_str("a\x1b[0mb\x1b[0mc") == "abc")
}

test "strip ANSI removes control strings, charset selection and truncated escapes" {
    assert(bt_strip_str("a\x1bPq\x07tail\x1b\\b\x1bXsos\x1b\\c\x1b^pm\x1b\\d\x1b_apc\x1b\\e") == "abcde")
    assert(bt_strip_str("a\x1b]0;title\x07b\x1b]0;title\x1b\\c") == "abc")
    assert(bt_strip_str("a\x1bc\x1b(0b\x1b☃\x1b[\x1b[31m!") == "ab☃!")
    assert(bt_strip_str("a\x1bPtail") == "a")
    assert(bt_strip_str("a\x1b_tail\x1b") == "a")
    assert(bt_strip_str("a\x1b") == "a")
    var pending=0
    let one=scan.strip_into(Bytes.from_str("a\x1bPpayload"),mut pending)
    let two=scan.strip_into(Bytes.from_str("still hidden\x1b\\b"),mut pending)
    assert(one.to_str()=="a" && two.to_str()=="b")
}
