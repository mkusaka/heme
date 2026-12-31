"""Parser and byte-range contracts for the standalone and compiler-backed paths."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
import bparse
import parser_inventory


def extract(src, node):
    return src.encode('utf-8')[node.start:node.end].decode('utf-8')


class SourceLocations(unittest.TestCase):
    def parse(self, body):
        self.src = '// 検証 🐉\r\nnamespace sample\r\nfn f() {\r\n' + body + '\r\n}\r\n'
        items, self.tokens = bparse.parse_src(self.src, strict=True)
        parser_inventory.inspect_nodes(items, self.src.encode('utf-8'))
        return items[0].body.stmts

    def check(self, node, expected):
        self.assertEqual(extract(self.src, node), expected)

    def test_bytes_are_from_file_not_decoded_newlines_or_stripped_comments(self):
        decl = '@inline\r\npub fn g(x: str) { x.len() };'
        src = '// λ・雷\r\nnamespace sample\r\n' + decl + ' // end\r\n'
        data = src.encode('utf-8')
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'demo.blood'
            path.write_bytes(data)
            items, toks = bparse.parse_file(path, strict=True)
            sigs, _ = bparse.parse_file(path, sig=True, strict=True)
        item = items[0]
        self.assertEqual(extract(src, item), decl)
        self.assertEqual(extract(src, item.params[0]), 'x: str')
        self.assertEqual(extract(src, item.attrs[0]), '@inline')
        self.assertEqual(extract(src, sigs[0]), decl)
        self.assertIsNone(sigs[0].body)
        self.assertEqual(item.line, 3)
        self.assertEqual((item.start, item.end), (toks[item.t0].start, toks[item.t1-1].end))
        self.assertEqual((toks[-1].start, toks[-1].end), (len(data), len(data)))
        self.assertEqual(extract(src, toks[0]), 'namespace')

    def test_impl_checked_caller_is_the_enclosing_marker(self):
        src = ('namespace probe\n'
               'impl Score for CopyMeter { fn score(x: Self) -> f32 { x.value } }\n'
               'impl ui.slab.App<ui.Msg> for Panel {}\n'
               'impl<T: P> std.Show<T> for props.Widget<T> {}\n'
               'impl<K,V> Pair<K,V> for Map<K, Vec<u64>> {}')
        for sig in (False, True):
            items, _ = bparse.parse_src(src, sig=sig, strict=True)
            self.assertEqual([bparse.impl_caller(i) for i in items], [
                'probe.Score_for_CopyMeter', 'probe.ui_slab_App_ui_Msg_for_Panel',
                'probe.Show_for_props_Widget', 'probe.Pair_for_Map_K_Vec_u64'])
            self.assertIsNone(bparse.impl_caller(items[0].fns[0]))
            self.assertEqual(extract(src, items[0]), src.splitlines()[1])
        plain = bparse.parse_src('impl std.Clone for Type {}', strict=True)[0][0]
        self.assertEqual(bparse.impl_caller(plain), 'Clone_for_Type')

    def test_impl_unrepresentable_headers_do_not_guess_a_caller(self):
        for ty in ('[u8]', 'dyn S', 'Wrap<dyn S>', 'buf<T>', '(u8,u8)', 'simd<u8,4>', 'view S'):
            with self.subTest(ty=ty):
                item = bparse.parse_src('impl Trait for ' + ty + ' {}', strict=True)[0][0]
                self.assertIsNone(bparse.impl_caller(item))
        transformed = bparse.Parser(bparse.lex('impl Show for S {}', origin=None)).items()[0]
        self.assertIsNone(bparse.impl_caller(transformed))
        self.assertIsNone(bparse.impl_caller(bparse.N('impl')))

    def test_strict_attributes_keep_assignment_and_keyed_arguments_distinct(self):
        src = ('// 値\r\nnamespace pkg\n'
               'pub shareable extern service Io {\n'
               '    @target(os = "macos") fn get(code: i32) -> i32 = "symbol";\n'
               '    @target(os: "macos"\n            os: "linux",) fn set() = "symbol2";\n'
               '}')
        for sig in (True, False):
            items = bparse.parse_src(src, sig=sig, strict=True)[0]
            parser_inventory.inspect_nodes(items, src.encode())
            first, second = items[0].fns
            arg, = first.attrs[0].args
            self.assertIsNone(arg.name)
            self.assertEqual(arg.e.k, 'assign')
            self.assertEqual(extract(src, arg.e), 'os = "macos"')
            self.assertEqual(extract(src, arg.e.l), 'os')
            self.assertEqual(extract(src, arg.e.r), '"macos"')
            self.assertEqual([(a.name, extract(src, a.e)) for a in second.attrs[0].args],
                             [('os', '"macos"'), ('os', '"linux"')])

    def test_strict_refuses_missing_attributes_and_dropped_contracts(self):
        for bad in ('@target(os = ) fn f() {}',
                    '@derive(Foo Bar) struct S {}',
                    '@budget(n: 0 x: 1) fn f() {}',
                    'fn f() requires { false } {}',
                    'fn f() requires |x| true {}',
                    'fn f() -> u32 ensures { r => r == 0 } ensures { r => r > 1 } { 0 }'):
            with self.subTest(code=bad), self.assertRaises(bparse.SyntaxErr):
                bparse.parse_src(bad, strict=True)
        src = 'fn f(x: u32) -> u32 requires x != 0 requires x < 5 ensures { r => r < 5 } { x }'
        f = bparse.parse_src(src, strict=True)[0][0]
        self.assertEqual([extract(src, e) for e in f.pre], ['x != 0', 'x < 5'])
        self.assertEqual(extract(src, f.post[1]), 'r < 5')

    def test_chained_calls_and_infix_subexpressions(self):
        text = 'mod.make<Vec<Vec<str>>>(f("😀")).items[2].convert()?.len() + a * -b'
        expr = self.parse('let x = ' + text + '; // comment')[0].e
        self.check(expr, text)
        self.check(expr.a, text.split(' + ')[0])
        self.check(expr.b, 'a * -b')
        self.check(expr.b.b, '-b')
        self.check(expr.b.b.e, 'b')
        q = expr.a.f.e
        self.check(q, 'mod.make<Vec<Vec<str>>>(f("😀")).items[2].convert()?')
        self.check(q.e.f.e.i, '2')
        base = q.e.f.e.e.e
        self.check(base, 'mod.make<Vec<Vec<str>>>(f("😀"))')
        self.check(base.args[0].e, 'f("😀")')
        self.check(base.f, 'mod.make')
        self.assertEqual((base.start, base.end),
                         (self.tokens[base.t0].start, self.tokens[base.t1-1].end))

    def test_compiler_parentheses_do_not_erase_lexical_ranges(self):
        expr = self.parse('((f(x))) + t.0.1')[0].e
        self.check(expr.a.e.e, 'f(x)')
        lo, hi = bparse.fact_span(expr.a.e.e)
        self.assertEqual(self.src.encode()[lo:hi], b'((f(x)))')
        self.check(expr.b, 't.0.1')
        self.check(expr.b.e, 't.0')
        self.assertIsNone(bparse.fact_span(bparse.N('name', v='synth')))

    def test_let_and_cleanup_fact_ranges_include_the_continuation(self):
        body = ('let x = f("値");\r\n'
                'defer { cleanup(x) };\r\n'
                'errdefer { fail_cleanup(x) };\r\n'
                'let (a, b) = pair(x);\r\n'
                'assert a == b; // tail')
        statements = self.parse(body)
        data = self.src.encode()
        self.assertEqual(len(statements), 5)
        close = data.rindex(b'}')
        for st, text in zip(statements[:4], body.split('\r\n')):
            self.check(st, text)
            self.assertEqual(bparse.fact_span(st), (st.start, close))
            self.assertLess(st.end, close)
        assertion = statements[-1]
        self.check(assertion, 'assert a == b;')
        self.assertEqual(bparse.fact_span(assertion), (assertion.start, assertion.end-1))
        self.assertEqual(bparse.fact_span(statements[0].e),
                         (statements[0].e.start, statements[0].e.end))

    def test_let_continuations_stay_in_their_native_lexical_block(self):
        body = 'let a = f() { x => let y = g(x); y }; a = h(a);'
        outer, assign = self.parse(body)
        inner = outer.e.args[0].e.body.stmts[0]
        data = self.src.encode()
        self.check(inner, 'let y = g(x);')
        self.assertEqual(bparse.fact_span(inner), (inner.start, data.index(b'}')))
        self.assertEqual(bparse.fact_span(outer), (outer.start, data.rindex(b'}')))
        self.check(assign, 'a = h(a);')
        self.assertEqual(bparse.fact_span(assign), (assign.start, assign.end-1))

    def test_inventory_rejects_corrupt_compiler_only_ranges(self):
        let = self.parse('let a = "値"; a')[0]
        data = self.src.encode()
        for bad in (None, True, let.start, data.index('値'.encode()) + 1, len(data) + 1):
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, 'compiler range'):
                let.fact_end = bad
                parser_inventory.inspect_nodes([let], data)

    def test_strict_test_and_prop_callers_preserve_literal_interpolation(self):
        src = (r'test "日本語 $x ${f("x")} $$ \x41 \u{+1f680} \\ \n" {}' + '\n'
               r'prop "$x"() {}' + '\n' + r'test r#"$x \n"# {}')
        items, _ = bparse.parse_src(src, strict=True)
        self.assertEqual(items[0].name, '日本語 $x ${f("x")} $ A 🚀 \\ \n')
        self.assertEqual(items[1].name, '$x')
        self.assertEqual(items[2].name, r'$x \n')
        for title in ('""', 'name', r'"\x80"', r'"\u{dfff}"', r'"\u{110000}"', r'"\$"'):
            with self.subTest(title=title), self.assertRaises(bparse.SyntaxErr):
                bparse.parse_src('test ' + title + ' {}', strict=True)

    def test_nested_interpolation_is_absolute_and_trivia_safe(self):
        text = '''"""冗長 $$ $name
    ${combine("内${g("字")}", '}', r#" } "#, // }
        h())}
    """'''
        expr = self.parse(text)[0].e
        self.check(expr, text)
        bare, call = [value for kind, value in expr.parts if kind == 'e']
        self.check(bare, '$name')
        self.assertEqual(bare.v, 'name')
        self.check(call, text[text.index('combine'):text.index(')}\n    """')+1])
        self.check(call.args[0].e.parts[1][1], 'g("字")')
        self.check(call.args[1].e, "'}'")
        self.check(call.args[2].e, 'r#" } "#')
        self.check(call.args[3].e, 'h()')
        self.assertEqual(call.args[3].e.line, 6)

    def test_byte_string_dollars_inside_interpolation_are_not_nested_holes(self):
        text = '"${f(b"${", b"}")}"'
        expr = self.parse(text)[0].e
        call = expr.parts[1][1]
        self.check(call, text[3:-2])
        self.assertEqual(call.args[0].e.v, '${')
        self.check(call.args[1].e, 'b"}"')

    def test_incomplete_interpolation_is_not_a_partial_success(self):
        for text in ('"${f(x) extra}"', '"${f(x)"', '"${}"'):
            with self.subTest(text=text), self.assertRaises(bparse.SyntaxErr):
                self.parse(text)

    def test_patterns_shorthands_and_arm_bodies(self):
        expr = self.parse('match x { .Some { field: (a, true), b } => { use(a) }, '
                          '.Empty | .Other => return 3 }')[0].e
        left, right = expr.arms
        self.check(left.pat, '.Some { field: (a, true), b }')
        self.check(left.pat.fields[0][1].ps[1].e, 'true')
        self.check(left.pat.fields[1][1], 'b')
        self.check(left.body, '{ use(a) }')
        self.check(right.pat, '.Empty | .Other')
        self.check(right.pat.ps[1], '.Other')
        self.check(right.body, 'return 3')
        self.check(right, '.Empty | .Other => return 3')

    def test_grouped_pattern_and_record_rest(self):
        expr = self.parse('match x { .Pair { a\n b: (v)\n .., } => v, (z,) => z }')[0].e
        pat = expr.arms[0].pat
        self.assertTrue(pat.rest)
        lo, hi = pat.rest_span
        self.assertEqual(self.src.encode()[lo:hi], b'..')
        self.assertEqual(pat.fields[1][1].k, 'pbind')
        self.check(pat.fields[1][1], '(v)')
        self.assertEqual(expr.arms[1].pat.k, 'ptup')
        for bad in ('.Pair { .., a }', '(a, ..)'):
            with self.subTest(pattern=bad), self.assertRaises(bparse.SyntaxErr):
                self.parse('match x { ' + bad + ' => 1 }')

    def test_closure_argument_includes_braces_and_call_extends_through_it(self):
        expr = self.parse('items.map() { a => f(a) }')[0].e
        arg = expr.args[0]
        self.check(expr, 'items.map() { a => f(a) }')
        self.check(arg, '{ a => f(a) }')
        self.check(arg.e.body, '{ a => f(a) }')
        self.check(arg.e.body.stmts[0].e, 'f(a)')

    def test_typed_comprehension_and_for_loop(self):
        stmts = self.parse('let xs = [v.1 for v: (u64, Row) in move rows if ok(v)]\n'
                           'for view in xs { show(view) }\n'
                           '[n for n: u32 in 0..=max()]')
        comp = stmts[0].e
        self.assertEqual((comp.mode, comp.vty[0]), ('move', 'tup'))
        self.check(comp.pat, 'v')
        self.check(comp.src, 'rows')
        self.check(comp.g, 'ok(v)')
        self.check(stmts[1].pat, 'view')
        self.assertEqual(stmts[1].pat.name, 'view')
        rng = stmts[2].e
        self.assertEqual(rng.vty, ('path', 'u32', []))
        self.assertTrue(rng.src.inc)
        self.check(rng.src, '0..=max()')
        self.check(rng.src.b, 'max()')

    def test_contextual_words_and_multiline_shorthand(self):
        stmts = self.parse('let x = Row {\n a\n b\n c: use(fail)\n}\n'
                           'fail.contains("no")\ntry == 3\nfail .Problem')
        self.check(stmts[0].e.fields[0][1], 'a')
        self.check(stmts[0].e.fields[1][1], 'b')
        self.check(stmts[0].e.fields[2][1].args[0].e, 'fail')
        self.assertEqual(stmts[1].e.f.e.k, 'name')
        self.assertEqual(stmts[2].e.a.v, 'try')
        self.assertEqual(stmts[3].e.k, 'fail')
        default = bparse.parse_src('fn f() { Row { a\n b: 1 } }')[0][0]
        self.assertIsNone(default.body.stmts[0].e.fields[0][1])

    def test_rewritten_sources_cannot_match_compiler_offsets(self):
        source = ('@deriver(build)\ntrait T {}\nfn build() {\n quote { $x }\n}\n'
                  'fn g() { "${h()}" }')
        items, toks = bparse.parse_src(source)
        self.assertIsNone(bparse.fact_span(items[-1].body.stmts[0].e.parts[1][1]))
        self.assertIsNone(toks[-1].end)
        with tempfile.TemporaryDirectory() as tmp:
            std = Path(tmp) / 'std'
            (std / 'rt').mkdir(parents=True)
            (std / 'rt' / 'buf.blood').touch()
            path = std / 'foo.blood'
            path.write_text('fn f() { std.rt.read() }')
            with patch.dict(bparse.HOMES, {str(std) + '/': ({'read': 'std.read'}, {})}):
                rewritten = bparse.parse_file(path)[0][0]
                original = bparse.parse_file(path, strict=True)[0][0]
            self.assertIsNone(bparse.fact_span(rewritten.body.stmts[0].e))
            self.assertEqual(extract(path.read_text(), original.body.stmts[0].e), 'std.rt.read()')

    def test_unsupported_forms_are_never_silently_removed_in_strict_mode(self):
        for text in ('@deriver(build) trait T {}', 'fn f() { quote { 1 } }',
                     '@novel fn f() {}', 'unknown thing {}'):
            with self.subTest(text=text), self.assertRaises(bparse.UnsupportedSyntax):
                bparse.parse_src(text, strict=True)
        with self.assertRaises(bparse.UnsupportedSyntax):
            bparse.parse_src('unknown thing {}', sig=True, strict=True)


class Templates(unittest.TestCase):
    def test_quote_bodies_are_structured_and_splices_are_positioned(self):
        src = ('// 文\r\n@deriver(tool.build) pub trait Bridge { fn f() -> str }\n'
               'fn build() { quote { f($text, $(g(n)), "${$x}") } }')
        items, _ = bparse.parse_template_source(src)
        kinds, _ = parser_inventory.inspect_nodes(items, src.encode())
        self.assertEqual((kinds['quote'], kinds['splice']), (1, 3))
        self.assertEqual(extract(src, items[0].attrs[0]), '@deriver(tool.build)')
        quote = items[1].body.stmts[0].e
        self.assertEqual(extract(src, quote), 'quote { f($text, $(g(n)), "${$x}") }')
        a, b, c = quote.body.stmts[0].e.args
        self.assertEqual(extract(src, a.e), '$text')
        self.assertEqual(extract(src, a.e.e), 'text')
        self.assertEqual(extract(src, b.e), '$(g(n))')
        self.assertEqual(extract(src, b.e.e), 'g(n)')
        self.assertEqual(extract(src, c.e.parts[1][1]), '$x')
        with self.assertRaises(bparse.UnsupportedSyntax):
            bparse.parse_src(src, strict=True)

    def test_invalid_or_unsupported_templates_fail_closed(self):
        for src in ('@deriver(f) fn f() {}', '@deriver(f()) trait T {}',
                    'fn f() { $x }', 'fn f() { quote { $(g($y)) } }',
                    'fn f() { quote { ..$xs } }', 'fn f() { quote { $ } }',
                    'fn f() { quote { $(x } }', '@unknown trait T {}'):
            with self.subTest(source=src), self.assertRaises(bparse.SyntaxErr):
                bparse.parse_template_source(src)


class Inventory(unittest.TestCase):
    def test_inventory_exit_status_reports_unsupported_and_omits_manifests(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'src').mkdir()
            (root / 'src' / 'package.blood').write_text('!not a source!')
            (root / 'src' / 'ok.blood').write_text(
                '@derive(abi.C, Copy) struct X {}\nfn f() { [i for i: u64 in 0..2] }')
            cmd = [sys.executable, '-B', str(TOOLS / 'parser_inventory.py'),
                   '--root', tmp, 'src', 'src']
            ok = subprocess.run(cmd, text=True, capture_output=True)
            self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
            stats = json.loads(ok.stdout)
            self.assertEqual((stats['files'], stats['parsed'], stats['typed_comprehensions']),
                             (1, 1, 1))
            self.assertEqual(stats['derive_uses'], {'abi.C': 1, 'Copy': 1})
            (root / 'src' / 'no.blood').write_text('\nfn f() { quote { $x } }')
            bad = subprocess.run(cmd, text=True, capture_output=True)
            self.assertEqual(bad.returncode, 1, bad.stdout + bad.stderr)
            failed = json.loads(bad.stdout)
            self.assertEqual((failed['files'], failed['parsed']), (2, 1))
            self.assertEqual(failed['errors'][0]['path'], 'src/no.blood')
            self.assertEqual(failed['errors'][0]['line'], 2)
            self.assertEqual(failed['errors'][0]['kind'], 'UnsupportedSyntax')
            self.assertNotEqual(stats['manifest_sha256'], failed['manifest_sha256'])
            templates = subprocess.run(cmd + ['--include-templates'], text=True, capture_output=True)
            self.assertEqual(templates.returncode, 1, templates.stdout + templates.stderr)
            all_syntax = json.loads(templates.stdout)
            self.assertEqual(all_syntax['parsed'], 2)
            self.assertEqual(all_syntax['errors'], [])
            blocked, = all_syntax['compiler_expansion_required']
            self.assertEqual((blocked['path'], blocked['quotes'], blocked['splices']),
                             ('src/no.blood', 1, 1))


if __name__ == '__main__':
    unittest.main()
