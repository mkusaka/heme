use super::*;

// SQL drop-in coverage: scalar, date/time, JSON1, and change counters.
pub fn drop_script(sql: &str) -> Result<Str, Error> {
    let fd = fs::open("/out", OpenHow::Truncate).map_err(|_| Error::Io)?;
    let raw = fd.raw;
    if let Err(e) = 'try_1: {
        let _ = match execute_script("/db", sql, false, raw) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(())
    } {
        close_quiet(Fd { raw });
        return Err(e);
    }
    close_quiet(Fd { raw });
    let bytes = fs::read("/out").map_err(|_| Error::Io)?;
    Ok(bytes_to_str(&bytes).unwrap_or_default())
}

pub fn drop_script_seeded(sql: &str) -> Result<Str, Error> {
    let _capture = heme_rt::sys::stdio::Capture::provide();
    let _clock = heme_rt::sys::clock::Fixed::provide();
    let _random = heme_rt::sys::random::Fixed::provide();
    stdout::clear_stdout();
    execute_script_stdio("/db", sql, false, "")?;
    bytes_to_str(&stdout::stdout_bytes()).map_err(|_| Error::Corrupt)
}

pub fn drop_sql(sql: &str) -> Result<Str, Error> {
    drop_script(sql)
}

/// Runs each `(name, sql, want)` row against a fresh in-memory database, stopping at the first
/// failure (output mismatch or engine error) and reporting the failing row name.
pub fn check_dropin(cases: &[(Str, Str, Str)]) -> Result<(), Error> {
    for (name, sql, want) in cases.iter() {
        {
            let _fs = MemRoot::new();

            let got = match drop_script(sql) {
                Ok(v) => v,
                Err(e) => {
                    panic!("{}", Str::from(format!("{name}: {}", format!("{:?}", e))));
                    return Err(e);
                }
            };
            assert_eq!(got.as_str(), want.as_str(), "{}", name);
        }
    }
    Ok(())
}

/// Scalar function drop-in probes.
pub static DROPIN_SCALAR: std::sync::LazyLock<[(Str, Str, Str); 54]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("drop probe 0"),
                Str::lit(
                    "SELECT substr('abcdef',2,3), substr('abcdef',-2,2), substr('abcdef',0,3), substr('abcdef',2,-3), substr('abcdef',-1,-3), substr('abcdef',2,-1), substr(12345,2,3), substr(NULL,1,2)",
                ),
                Str::lit("bcd\tef\tab\ta\tcde\ta\t234\t\n"),
            ),
            (
                Str::lit("drop probe 1"),
                Str::lit(
                    "SELECT substr(X'41424344',2,2), instr('abcdef','cd'), instr('abcdef','zz'), instr('aXbXc','X'), instr('abc',''), instr('abc',NULL)",
                ),
                Str::lit("BC\t3\t0\t2\t1\t\n"),
            ),
            (
                Str::lit("drop probe 2"),
                Str::lit(
                    "SELECT replace('abcabc','ab','X'), replace('abc','','X'), replace(12321,'2','9'), replace('abc',NULL,'x')",
                ),
                Str::lit("XcXc\tabc\t19391\t\n"),
            ),
            (
                Str::lit("drop probe 3"),
                Str::lit(
                    "SELECT trim('  hi  '), trim('xxhixx','x'), ltrim('  hi '), rtrim(' hi  '), trim('abc',''), trim('abc',NULL)",
                ),
                Str::lit("hi\thi\thi \t hi\tabc\t\n"),
            ),
            (
                Str::lit("drop probe 4"),
                Str::lit(
                    "SELECT round(2.675,2), round(123.456,-1), round(2.5), round(-2.5), round(1.2345,3), round(1.2345,100), round(NULL,2)",
                ),
                Str::lit("2.67\t123.0\t3.0\t-3.0\t1.234\t1.2345\t\n"),
            ),
            (
                Str::lit("drop probe 5"),
                Str::lit(
                    "SELECT sign(-5), sign(0), sign(5.5), sign('abc'), sign('12abc'), sign(''), sign(' 3 '), sign(NULL), sign('+3')",
                ),
                Str::lit("-1\t0\t1\t\t\t\t1\t\t1\n"),
            ),
            (
                Str::lit("drop probe 6"),
                Str::lit(
                    "SELECT quote(NULL), quote(1), quote(-0.0), quote(1.5), quote('a''b'), quote(X'AB00'), quote(12.0)",
                ),
                Str::lit("NULL\t1\t0.0\t1.5\t'a''b'\tX'AB00'\t12.0\n"),
            ),
            (
                Str::lit("drop probe 7"),
                Str::lit(
                    "SELECT hex(unhex('4142')), hex(unhex('41-42','-')), quote(unhex('4z12','z')), quote(unhex('41z','z ')), hex(unhex('41','4')), quote(unhex('41')), quote(unhex('41 42')), quote(unhex('','-'))",
                ),
                Str::lit("4142\t4142\tNULL\tX'41'\t41\tX'41'\tNULL\tX''\n"),
            ),
            (
                Str::lit("drop probe 8"),
                Str::lit(
                    "SELECT quote(zeroblob(3)), quote(zeroblob(-2)), quote(zeroblob(NULL)), quote(zeroblob(1.9)), quote(zeroblob(3.9))",
                ),
                Str::lit("X'000000'\tX''\tX''\tX'00'\tX'000000'\n"),
            ),
            (
                Str::lit("drop probe 9"),
                Str::lit(
                    "SELECT concat('a',1,NULL,'b'), concat(NULL,NULL), quote(concat(NULL,NULL)), concat_ws('-','a',NULL,2), quote(concat_ws(NULL,'a','b'))",
                ),
                Str::lit("a1b\t\t''\ta-2\tNULL\n"),
            ),
            (
                Str::lit("drop probe 10"),
                Str::lit(
                    "SELECT unicode('A'), unicode('é'), quote(unicode('')), quote(unicode(NULL)), length('héllo'), octet_length('héllo')",
                ),
                Str::lit("65\t233\tNULL\tNULL\t5\t6\n"),
            ),
            (
                Str::lit("drop probe 11"),
                Str::lit(
                    "SELECT glob('a*','abc'), glob('a?c','abc'), glob('a[bc]c','abc'), glob('a[^b]c','abc'), glob('A*','abc'), glob(NULL,'a'), glob('*','')",
                ),
                Str::lit("1\t1\t1\t0\t0\t\t1\n"),
            ),
            (
                Str::lit("drop probe 12"),
                Str::lit(
                    "SELECT like('a%','abc'), like('a_c','abc'), like('A%','abc'), like('a%','abc',NULL), like('a\\%b','a%b','\\')",
                ),
                Str::lit("1\t1\t1\t\t1\n"),
            ),
            (
                Str::lit("drop probe 13"),
                Str::lit("SELECT sqlite_version() LIKE '3.%'"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("drop probe 14"),
                Str::lit(
                    "SELECT abs(-5), abs(-5.5), abs('abc'), abs(NULL), sqrt(9), sqrt('4'), quote(sqrt(-1)), ceil(1.2), ceil(-1.2), ceiling(2.0), floor(1.9), floor(-1.1), trunc(2.9), trunc(-2.9)",
                ),
                Str::lit("5\t5.5\t0.0\t\t3.0\t2.0\tNULL\t2.0\t-1.0\t2.0\t1.0\t-2.0\t2.0\t-2.0\n"),
            ),
            (
                Str::lit("drop probe 15"),
                Str::lit(
                    "SELECT quote(exp(1)), quote(log(100)), quote(log(2,8)), quote(ln(1)), quote(log10(1000)), quote(log2(8)), quote(mod(5,2)), quote(mod(-5,2)), quote(mod(5.5,2)), quote(mod(1,0))",
                ),
                Str::lit("2.7182818284590451\t2.0\t3.0\t0.0\t3.0\t3.0\t1.0\t-1.0\t1.5\tNULL\n"),
            ),
            (
                Str::lit("drop probe 16"),
                Str::lit(
                    "SELECT quote(pi()), quote(atan2(1,1)), quote(acos(1)), quote(asin(1)), quote(atan(1)), quote(cos(0)), quote(sin(0)), quote(tan(0))",
                ),
                Str::lit(
                    "3.1415926535897931\t0.78539816339744828\t0.0\t1.5707963267948966\t0.78539816339744828\t1.0\t0.0\t0.0\n",
                ),
            ),
            (
                Str::lit("drop probe 17"),
                Str::lit(
                    "SELECT quote(degrees(pi())), quote(radians(180)), quote(pow(2,10)), quote(power(9,0.5)), quote(acos(2)), quote(ln(-1))",
                ),
                Str::lit("180.0\t3.1415926535897931\t1024.0\t3.0\tNULL\tNULL\n"),
            ),
            (
                Str::lit("drop probe 18"),
                Str::lit("SELECT printf('%d %i %u %x %X %o', 42, -42, -1, 255, 255, 8)"),
                Str::lit("42 -42 18446744073709551615 ff FF 10\n"),
            ),
            (
                Str::lit("drop probe 19"),
                Str::lit(
                    "SELECT printf('%08.2f|%-5d|%+d|% d|%05d|%#x|%#o|%10.4s|', -3.14159, 42, 42, 42, 42, 255, 8, 'abcdef')",
                ),
                Str::lit("-0003.14|42   |+42| 42|00042|0xff|010|      abcd|\n"),
            ),
            (
                Str::lit("drop probe 20"),
                Str::lit(
                    "SELECT printf('%.0f %.0f %.0f %.0e %e %g %G', 2.5, 3.5, -2.5, 1234.5, 1.2345e3, 1234.5, 0.00001234)",
                ),
                Str::lit("3 4 -3 1e+03 1.234500e+03 1234.5 1.234E-05\n"),
            ),
            (
                Str::lit("drop probe 21"),
                Str::lit("SELECT printf('%g %g %G %#g', 1234567, 1234.5, 0.00001234, 1.0)"),
                Str::lit("1.23457e+06 1234.5 1.234E-05 1.00000\n"),
            ),
            (
                Str::lit("drop probe 22"),
                Str::lit("SELECT printf('%s|%s|%s|%c|%c|%c|', 'hi', NULL, 12.5, 65, 'xyz', NULL)"),
                Str::lit("hi||12.5|6|x|\n"),
            ),
            (
                Str::lit("drop probe 23"),
                Str::lit(
                    "SELECT quote(printf('')), quote(printf('%.0s','abc')), printf('%%'), printf('%q|%Q|%w', 'a''b', 'x''y', 'a\"b')",
                ),
                Str::lit("''\t''\t%\ta''b|'x''y'|a\"\"b\n"),
            ),
            (
                Str::lit("drop probe 24"),
                Str::lit(
                    "SELECT printf('%Q %Q %q %q', NULL, 42, NULL, 12.5), printf('%J', 2451545.0)",
                ),
                Str::lit("NULL '42' (NULL) 12.5\t\n"),
            ),
            (
                Str::lit("drop probe 25"),
                Str::lit(
                    "SELECT format('%s=%d', 'x', 7), printf('%*.*f', 8, 2, 3.14159), printf('%-8s|', 'ab')",
                ),
                Str::lit("x=7\t    3.14\tab      |\n"),
            ),
            (
                Str::lit("drop probe 26"),
                Str::lit(
                    "SELECT date('2024-02-29'), time('2024-02-29 12:34:56'), datetime('2024-02-29 12:34:56.789'), julianday('2000-01-01'), unixepoch('2000-01-01')",
                ),
                Str::lit("2024-02-29\t12:34:56\t2024-02-29 12:34:56\t2451544.5\t946684800\n"),
            ),
            (
                Str::lit("drop probe 27"),
                Str::lit(
                    "SELECT date('2024-01-31','+1 month'), date('2024-02-29','+1 year'), date('2024-01-01','start of month'), date('2024-01-15','start of year'), date('2024-01-15','weekday 0'), date('2024-01-15','weekday 6')",
                ),
                Str::lit(
                    "2024-03-02\t2025-03-01\t2024-01-01\t2024-01-01\t2024-01-21\t2024-01-20\n",
                ),
            ),
            (
                Str::lit("drop probe 28"),
                Str::lit(
                    "SELECT date('2024-01-01','+0.5 years'), datetime('2024-01-01','+0.5 years'), date('2024-01-01','+0.5 months'), datetime('2024-01-01','+0.5 months'), datetime('2024-01-01','+1.5 years')",
                ),
                Str::lit(
                    "2024-07-01\t2024-07-01 12:00:00\t2024-01-16\t2024-01-16 00:00:00\t2025-07-02 12:00:00\n",
                ),
            ),
            (
                Str::lit("drop probe 29"),
                Str::lit(
                    "SELECT datetime('2024-01-01 10:00:00','+1 day','-2 hours','+30 minutes','+15 seconds'), date('2024-01-01','+1 day','+1 day'), date('2024-01-01','-40 days')",
                ),
                Str::lit("2024-01-02 08:30:15\t2024-01-03\t2023-11-22\n"),
            ),
            (
                Str::lit("drop probe 30"),
                Str::lit(
                    "SELECT date('2024-01-01T00:00:00Z'), datetime('2024-01-01T02:00:00+02:00'), datetime('12:00'), date('12:00'), time('24:00'), date('2024-02-30'), date('2024-13-01'), date('2024-01-32'), quote(date('24-01-01'))",
                ),
                Str::lit(
                    "2024-01-01\t2024-01-01 00:00:00\t2000-01-01 12:00:00\t2000-01-01\t00:00:00\t2024-03-01\t\t\tNULL\n",
                ),
            ),
            (
                Str::lit("drop probe 31"),
                Str::lit(
                    "SELECT datetime('2024-01-01 23:59:59.5','+1 second'), time('2024-01-01 12:34:56.789','subsec'), datetime('2024-01-01 12:34:56.789','subsec'), unixepoch('1969-12-31 23:59:59.5'), unixepoch('1969-12-31 23:59:59.5','subsec')",
                ),
                Str::lit("2024-01-02 00:00:00\t12:34:56.789\t2024-01-01 12:34:56.789\t-1\t-0.5\n"),
            ),
            (
                Str::lit("drop probe 32"),
                Str::lit(
                    "SELECT unixepoch('2000-01-01','subsec'), datetime(2451545), datetime('2451545'), datetime(0), quote(datetime('1700000000')), datetime('1700000000','unixepoch'), quote(datetime(-1,'auto')), datetime(1700000000,'auto')",
                ),
                Str::lit(
                    "946684800.0\t2000-01-01 12:00:00\t2000-01-01 12:00:00\t-4713-11-24 12:00:00\tNULL\t2023-11-14 22:13:20\t'1969-12-31 23:59:59'\t2023-11-14 22:13:20\n",
                ),
            ),
            (
                Str::lit("drop probe 33"),
                Str::lit(
                    "SELECT date('now') LIKE '20__-__-__', length(time('now'))=8, length(datetime('now'))=19, date('2024-01-01',NULL), quote(date(NULL))",
                ),
                Str::lit("1\t1\t1\t\tNULL\n"),
            ),
            (
                Str::lit("drop probe 34"),
                Str::lit(
                    "SELECT strftime('%Y-%m-%d %H:%M:%S', '2024-02-29 12:34:56'), strftime('%f|%j|%w|%u', '2024-02-29 12:34:56.789'), strftime('%W|%U|%V|%G|%g', '2024-01-01 00:00:00'), strftime('%W|%U|%V|%G|%g', '2023-01-01 00:00:00')",
                ),
                Str::lit(
                    "2024-02-29 12:34:56\t56.789|060|4|4\t01|00|01|2024|24\t00|01|52|2022|22\n",
                ),
            ),
            (
                Str::lit("drop probe 35"),
                Str::lit(
                    "SELECT strftime('%s', '2024-01-01 00:00:00'), strftime('%J', '2000-01-01'), strftime('%e|%I|%k|%l|%p|%P|%R|%T|%F', '2024-02-09 00:05:06'), quote(strftime('%Q','2024-01-01')), quote(strftime(NULL,'2024-01-01'))",
                ),
                Str::lit(
                    "1704067200\t2451544.5\t 9|12| 0|12|AM|am|00:05|00:05:06|2024-02-09\tNULL\tNULL\n",
                ),
            ),
            (
                Str::lit("drop probe 36"),
                Str::lit(
                    "SELECT timediff('2024-01-02 00:00:00','2024-01-01 00:00:00'), timediff('2024-01-01 00:00:00','2024-01-02 00:00:00')",
                ),
                Str::lit("+0000-00-01 00:00:00.000\t-0000-00-01 00:00:00.000\n"),
            ),
            (
                Str::lit("drop probe 37"),
                Str::lit(
                    "SELECT json(' { \"b\" : 2, \"a\" : [ 1 , true , null ] } '), json('{\"a\":\"\\u00e9\\n\"}'), json('1'), json('\"x\"')",
                ),
                Str::lit("{\"b\":2,\"a\":[1,true,null]}\t{\"a\":\"\\u00e9\\n\"}\t1\t\"x\"\n"),
            ),
            (
                Str::lit("drop probe 38"),
                Str::lit(
                    "SELECT json_valid('{\"a\":1}'), json_valid('{\"a\":}'), json_valid(NULL), json_valid(x'7b7d'), json_valid(x'00')",
                ),
                Str::lit("1\t0\t\t1\t0\n"),
            ),
            (
                Str::lit("drop probe 39"),
                Str::lit(
                    "SELECT json_type('{\"a\":1,\"b\":1.5,\"c\":\"x\",\"d\":true,\"e\":false,\"f\":null,\"g\":[],\"h\":{}}'), json_type('{\"a\":1}','$.a'), json_type('{\"a\":1}','$.z'), json_type(NULL)",
                ),
                Str::lit("object\tinteger\t\t\n"),
            ),
            (
                Str::lit("drop probe 40"),
                Str::lit(
                    "SELECT json_array(1,2.5,'x',NULL), json_array(), json_object('a',1,'b','x','a',2), json_object()",
                ),
                Str::lit("[1,2.5,\"x\",null]\t[]\t{\"a\":1,\"b\":\"x\",\"a\":2}\t{}\n"),
            ),
            (
                Str::lit("drop probe 41"),
                Str::lit(
                    "SELECT json_quote(NULL), json_quote(42), json_quote(1.0), json_quote(1.5), json_quote('a\"b' || char(92) || 'c'), json_quote(char(1)), json_quote(1e20), json_quote(1e-7)",
                ),
                Str::lit("null\t42\t1.0\t1.5\t\"a\\\"b\\\\c\"\t\"\\u0001\"\t1.0e+20\t1.0e-07\n"),
            ),
            (
                Str::lit("drop probe 42"),
                Str::lit(
                    "SELECT json_array_length('[1,2,3]'), json_array_length('{\"a\":[1,2]}','$.a'), json_array_length('{\"a\":1}'), json_array_length('{\"a\":1}','$.z'), json_array_length(NULL), json_array_length('123')",
                ),
                Str::lit("3\t2\t0\t\t\t0\n"),
            ),
            (
                Str::lit("drop probe 43"),
                Str::lit(
                    "SELECT json_extract('{\"a\":1,\"b\":1.0,\"c\":\"hi\",\"d\":true,\"e\":false,\"f\":null,\"g\":{\"x\":[1,2]},\"a.b\":3,\"q\\\"k\":4}','$.a'), json_extract('{\"b\":1.0}','$.b'), json_extract('{\"c\":\"hi\"}','$.c'), json_extract('{\"d\":true}','$.d'), json_extract('{\"e\":false}','$.e'), json_extract('{\"f\":null}','$.f'), json_extract('{\"g\":{\"x\":[1,2]}}','$.g')",
                ),
                Str::lit("1\t1.0\thi\t1\t0\t\t{\"x\":[1,2]}\n"),
            ),
            (
                Str::lit("drop probe 44"),
                Str::lit(
                    "SELECT json_extract('{\"a\":1,\"b\":\"x\",\"c\":[1,2]}','$.a','$.b','$.c','$.z')",
                ),
                Str::lit("[1,\"x\",[1,2],null]\n"),
            ),
            (
                Str::lit("drop probe 45"),
                Str::lit(
                    "SELECT json_extract('[10,20,30]','$[#-1]'), json_extract('[10,20,30]','$[#-2]'), json_extract('{\"a.b\":7,\"q\\\"k\":8}','$.\"a.b\"'), json_extract('{\"a.b\":7,\"q\\\"k\":8}','$.\"q\\\"k\"')",
                ),
                Str::lit("30\t20\t7\t8\n"),
            ),
            (
                Str::lit("drop probe 46"),
                Str::lit(
                    "SELECT json_extract('{\"a\":1,\"a\":2}','$.a'), json_type('{\"a\":1,\"a\":2}','$.a'), json_set('{\"a\":1,\"a\":2}','$.a',9)",
                ),
                Str::lit("1\tinteger\t{\"a\":9,\"a\":2}\n"),
            ),
            (
                Str::lit("drop probe 47"),
                Str::lit(
                    "SELECT json_set('{\"a\":1}','$.b.c',2,'$.d[0]',3,'$.e[#]',4), json_set('[1,2]','$[#]',3), json_set('[1,2]','$[5]',9), json_set('{\"a\":1}','$.a',5), json_insert('{\"a\":1}','$.a',9,'$.b',2), json_replace('{\"a\":1}','$.a',5,'$.b',2)",
                ),
                Str::lit(
                    "{\"a\":1,\"b\":{\"c\":2},\"d\":[3],\"e\":[4]}\t[1,2,3]\t[1,2]\t{\"a\":5}\t{\"a\":1,\"b\":2}\t{\"a\":5}\n",
                ),
            ),
            (
                Str::lit("drop probe 48"),
                Str::lit(
                    "SELECT json_set('{\"a\":1}','$',json('{\"b\":2}')), json_set('{\"a\":1}','$.a',json('[1,2]'))",
                ),
                Str::lit("{\"b\":2}\t{\"a\":[1,2]}\n"),
            ),
            (
                Str::lit("drop probe 49"),
                Str::lit(
                    "SELECT json_remove('[1,2,3]','$[1]','$[1]'), json_remove('{\"a\":1,\"b\":2}','$.a','$.z'), quote(json_remove('{\"a\":1}','$'))",
                ),
                Str::lit("[1]\t{\"b\":2}\tNULL\n"),
            ),
            (
                Str::lit("drop probe 50"),
                Str::lit(
                    "SELECT json_patch('{\"a\":1,\"b\":2}','{\"b\":null,\"c\":3}'), json_patch('{\"a\":1}','{\"a\":{\"b\":null}}'), json_patch('[1,2]','{\"a\":1}'), json_patch('{\"a\":[1,2]}','{\"a\":[3]}'), json_patch('{\"a\":1}','2')",
                ),
                Str::lit("{\"a\":1,\"c\":3}\t{\"a\":{}}\t{\"a\":1}\t{\"a\":[3]}\t2\n"),
            ),
            (
                Str::lit("drop probe 51"),
                Str::lit(
                    "SELECT '{\"a\":1,\"b\":\"x\",\"c\":null,\"d\":[1,2],\"e\":{\"f\":true}}'->'$.a', '{\"a\":1,\"b\":\"x\",\"c\":null,\"d\":[1,2],\"e\":{\"f\":true}}'->>'$.a', '{\"a\":1,\"b\":\"x\"}'->'$.b', '{\"a\":1,\"b\":\"x\"}'->>'$.b', '{\"a\":1}'->'a', '{\"a\":1}'->>'a', '{\"c\":null}'->>'c', '{\"d\":[1,2]}'->'$.d', '{\"d\":[1,2]}'->>'$.d', '{\"e\":{\"f\":true}}'->'$.e'->>'$.f', quote('{\"a\":1}'->'$.z')",
                ),
                Str::lit("1\t1\t\"x\"\tx\t1\t1\t\t[1,2]\t[1,2]\t1\tNULL\n"),
            ),
            (
                Str::lit("drop probe 52"),
                Str::lit(
                    "SELECT '[10,20,30]'->1, '[10,20,30]'->-1, '[10,20,30]'->>'1', '[10,20,30]'->>'-1', '[10,20,30]'->99, quote('[10,20,30]'->99), '{\"a\":1}'->'a', '{\"a\":1}'->>'a'",
                ),
                Str::lit("20\t30\t\t\t\tNULL\t1\t1\n"),
            ),
            (
                Str::lit("drop probe 53"),
                Str::lit("SELECT '{\"a\":{\"b\":2}}'->'$.a'->>'$.b', '{\"a\":1}'->'$.a' || 'x'"),
                Str::lit("2\t1x\n"),
            ),
        ]
    },
);

#[test]
fn dropin_scalar_probes_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_SCALAR))?;
    Ok(())
}

#[test]
fn unhex_matches_sqlite_3_55_0_skip_characters_and_nul_handling() -> TestResult {
    check_dropin(&[
        (
            Str::lit("whole characters"),
            Str::lit(
                "SELECT quote(unhex('41é雪😀42','😀é雪')), quote(unhex('41ê42','éª')), quote(unhex('4é1','é'))",
            ),
            Str::lit("X'4142'\tNULL\tNULL\n"),
        ),
        (
            Str::lit("embedded NUL"),
            Str::lit(
                "SELECT quote(unhex('41-42',char(0)||'-')), quote(unhex('41'||char(0)||'42',char(0))), quote(unhex(X'340031',X'00'))",
            ),
            Str::lit("X'4142'\tX'41'\tNULL\n"),
        ),
        (
            Str::lit("blob separators"),
            Str::lit(
                "SELECT quote(unhex(X'3431C3A93432',X'00C3A9')), quote(unhex(X'3431A93432','é')), quote(unhex('41©42',X'A9'))",
            ),
            Str::lit("X'4142'\tNULL\tX'4142'\n"),
        ),
        (
            Str::lit("malformed UTF-8"),
            Str::lit(
                "SELECT quote(unhex(X'3431C33432',X'FF')), quote(unhex(X'3431FF3432','�')), quote(unhex('41é42',X'C3'))",
            ),
            Str::lit("X'4142'\tX'4142'\tNULL\n"),
        ),
        (
            Str::lit("empty and NULL"),
            Str::lit(
                "SELECT quote(unhex('41','')), quote(unhex('41-42','')), quote(unhex('41',NULL)), quote(unhex(NULL,'-'))",
            ),
            Str::lit("X'41'\tNULL\tNULL\tNULL\n"),
        ),
    ])?;
    Ok(())
}

#[test]
fn dropin_change_counters_through_dml_statements() -> TestResult {
    {
        let _fs = MemRoot::new();

        let s = "CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT UNIQUE, n INT DEFAULT 1); INSERT INTO t(v) VALUES('a'); SELECT changes(), total_changes(), last_insert_rowid(); INSERT INTO t(v) VALUES('b'),('c'); SELECT changes(), total_changes(), last_insert_rowid(); UPDATE t SET n=n+1 WHERE id<3; SELECT changes(), total_changes(), last_insert_rowid(); DELETE FROM t WHERE v='c'; SELECT changes(), total_changes(), last_insert_rowid(); INSERT OR IGNORE INTO t(id,v) VALUES(1,'zz'); SELECT changes(), total_changes(), last_insert_rowid(); INSERT OR REPLACE INTO t(v) VALUES('a'); SELECT changes(), total_changes(), last_insert_rowid(); SELECT changes(), total_changes(), last_insert_rowid(), count(*) FROM t; SELECT changes(), total_changes(), last_insert_rowid();";
        let got = drop_sql(s)?;
        let want = "1\t1\t1\n2\t3\t3\n2\t5\t3\n1\t6\t3\n0\t6\t3\n1\t7\t3\n1\t7\t3\t2\n1\t7\t3\n";
        assert_eq!(&*got, &*want);
        Ok(())
    }
}

/// Date and time scalar SQL drop-in queries.
pub static DROPIN_DATE: std::sync::LazyLock<[(Str, Str, Str); 19]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("dropin date q0"),
                Str::lit(
                    "SELECT quote(date('2024-02-29')), quote(date('2024-2-9')), quote(date('2024-02-30')), quote(date('2023-02-29')), quote(date(' 2024-01-01 ')), quote(date('2024-01-01T12:34:56Z')), quote(date('2024-01-01t12:34:56.789+05:30'))",
                ),
                Str::lit(
                    "'2024-02-29'\tNULL\t'2024-03-01'\t'2023-03-01'\tNULL\t'2024-01-01'\tNULL\n",
                ),
            ),
            (
                Str::lit("dropin date q1"),
                Str::lit(
                    "SELECT quote(time('12:34')), quote(time('12:34:56.9999')), quote(time('12:34Z')), quote(time('12:34+01:00')), quote(time('2000-01-01 12:34:56.12')), quote(time('2000-01-01 12:34:56.129')), quote(time('2000-01-01 12:34:56.1299'))",
                ),
                Str::lit(
                    "'12:34:00'\t'12:34:56'\t'12:34:00'\t'11:34:00'\t'12:34:56'\t'12:34:56'\t'12:34:56'\n",
                ),
            ),
            (
                Str::lit("dropin date q2"),
                Str::lit(
                    "SELECT quote(datetime('2024-01-01 12:34:56.789')), quote(datetime('2024-01-01T12:34:56')), quote(datetime('2024-01-01 12:34:56+02:15')), quote(datetime('2024-01-01 12:34:56-02:15')), quote(datetime('2024-01-01 12:34:56.9999')), quote(datetime('2024-01-01 12:34:56.0001'))",
                ),
                Str::lit(
                    "'2024-01-01 12:34:56'\t'2024-01-01 12:34:56'\t'2024-01-01 10:19:56'\t'2024-01-01 14:49:56'\t'2024-01-01 12:34:56'\t'2024-01-01 12:34:56'\n",
                ),
            ),
            (
                Str::lit("dropin date q3"),
                Str::lit(
                    "SELECT quote(date(0)), quote(date(2440587.5)), quote(date(2451545.0)), quote(datetime(0)), quote(datetime(2440587.5)), quote(datetime(2451545)), quote(unixepoch(2440587.5)), quote(unixepoch(1704067200)), quote(date(1704067200,'unixepoch')), quote(datetime(1704067200,'unixepoch')), quote(julianday('2000-01-01 12:00:00'))",
                ),
                Str::lit(
                    "'-4713-11-24'\t'1970-01-01'\t'2000-01-01'\t'-4713-11-24 12:00:00'\t'1970-01-01 00:00:00'\t'2000-01-01 12:00:00'\t0\tNULL\t'2024-01-01'\t'2024-01-01 00:00:00'\t2451545.0\n",
                ),
            ),
            (
                Str::lit("dropin date q4"),
                Str::lit(
                    "SELECT quote(date('2024-01-31','+1 month')), quote(date('2024-01-31','+1.5 months')), quote(date('2024-01-31','+0.5 months')), quote(date('2024-01-31','+1 year')), quote(date('2024-02-29','+1 year')), quote(date('2024-01-01','+0.5 years')), quote(date('2024-01-01','-1 day')), quote(datetime('2024-01-01 00:00:00','+25 hours')), quote(datetime('2024-01-01 00:00:00','-90 minutes')), quote(datetime('2024-01-01 00:00:00','+1.0005 seconds'))",
                ),
                Str::lit(
                    "'2024-03-02'\t'2024-03-17'\t'2024-02-15'\t'2025-01-31'\t'2025-03-01'\t'2024-07-01'\t'2023-12-31'\t'2024-01-02 01:00:00'\t'2023-12-31 22:30:00'\t'2024-01-01 00:00:01'\n",
                ),
            ),
            (
                Str::lit("dropin date q5"),
                Str::lit(
                    "SELECT quote(date('2024-05-15','start of month')), quote(date('2024-05-15','start of year')), quote(datetime('2024-05-15 13:45:01.234','start of day')), quote(date('2024-05-15','weekday 0')), quote(date('2024-05-15','weekday 1')), quote(date('2024-05-15','weekday 6')), quote(date('2024-05-15','+1 day','weekday 0')), quote(date('2024-05-15','weekday 7')), quote(datetime('2024-05-15 13:00','weekday 6'))",
                ),
                Str::lit(
                    "'2024-05-01'\t'2024-01-01'\t'2024-05-15 00:00:00'\t'2024-05-19'\t'2024-05-20'\t'2024-05-18'\t'2024-05-19'\tNULL\t'2024-05-18 13:00:00'\n",
                ),
            ),
            (
                Str::lit("dropin date q6"),
                Str::lit(
                    "SELECT quote(datetime('2024-01-01 12:34:56','subsec')), quote(time('12:34:56','subsec')), quote(datetime('2024-01-01 12:34:56.12','subsec')), quote(datetime('2024-01-01 12:34:56','subsec','+1 second')), quote(julianday('2024-01-01 12:34:56','subsec'))",
                ),
                Str::lit(
                    "'2024-01-01 12:34:56.000'\t'12:34:56.000'\t'2024-01-01 12:34:56.120'\t'2024-01-01 12:34:57.000'\t2460311.0242592595\n",
                ),
            ),
            (
                Str::lit("dropin date q7"),
                Str::lit(
                    "SELECT quote(date('2024-01-01','bogus')), quote(date('bogus')), quote(date(NULL)), quote(date('2024-01-01',NULL)), quote(date('2024-01-01','localtime','utc')), quote(unixepoch('2024-01-01')), quote(unixepoch('2024-01-01','subsec')), quote(unixepoch('2024-01-01 00:00:00.5'))",
                ),
                Str::lit(
                    "NULL\tNULL\tNULL\tNULL\t'2024-01-01'\t1704067200\t1704067200.0\t1704067200\n",
                ),
            ),
            (
                Str::lit("dropin date q8"),
                Str::lit(
                    "SELECT quote(timediff('2024-01-02 00:00:00','2024-01-01 00:00:00')), quote(timediff('2024-01-01 00:00:00','2024-01-02 00:00:00')), quote(timediff('2024-03-01','2024-01-01')), quote(timediff('2025-01-01','2024-01-01')), quote(timediff('2024-01-01 01:02:03.004','2024-01-01 00:00:00')), quote(timediff('2024-02-01','2024-01-31')), quote(timediff('2024-01-02 10:00:00','2024-01-01 12:00:00')), quote(timediff('2024-03-31','2024-01-31')), quote(timediff('2024-02-29','2024-01-31')), quote(timediff('2024-01-01','2024-01-01')), quote(timediff(NULL,'2024-01-01'))",
                ),
                Str::lit(
                    "'+0000-00-01 00:00:00.000'\t'-0000-00-01 00:00:00.000'\t'+0000-02-00 00:00:00.000'\t'+0001-00-00 00:00:00.000'\t'+0000-00-00 01:02:03.004'\t'+0000-00-01 00:00:00.000'\t'+0000-00-00 22:00:00.000'\t'+0000-02-00 00:00:00.000'\t'+0000-00-29 00:00:00.000'\t'+0000-00-00 00:00:00.000'\tNULL\n",
                ),
            ),
            (
                Str::lit("dropin date q9"),
                Str::lit(
                    "SELECT quote(strftime('%Y-%m-%d %H:%M:%S', '2024-02-29 23:59:59')), quote(strftime('%f','2024-01-01 12:34:56.789')), quote(strftime('%j','2024-03-01')), quote(strftime('%j','2024-12-31')), quote(strftime('%w %u','2024-01-07')), quote(strftime('%W %U','2024-01-01')), quote(strftime('%W %U','2024-01-07')), quote(strftime('%e %k %l %I %p %P','2024-01-01 00:05:00')), quote(strftime('%e %k %l %I %p %P','2024-01-01 13:05:00')), quote(strftime('%R %T %F','2024-01-01 13:05:06'))",
                ),
                Str::lit(
                    "'2024-02-29 23:59:59'\t'56.789'\t'061'\t'366'\t'0 7'\t'01 00'\t'01 01'\t' 1  0 12 12 AM am'\t' 1 13  1 01 PM pm'\t'13:05 13:05:06 2024-01-01'\n",
                ),
            ),
            (
                Str::lit("dropin date q10"),
                Str::lit(
                    "SELECT quote(strftime('%V %G %g','2021-01-01')), quote(strftime('%V %G %g','2020-12-31')), quote(strftime('%V %G %g','2016-01-01')), quote(strftime('%V %G %g','2015-12-31')), quote(strftime('%J','2000-01-01 12:00:00')), quote(strftime('%J','1970-01-01')), quote(strftime('%s','1969-12-31 23:59:59')), quote(strftime('%s','2024-01-01 00:00:00.999')), quote(strftime('%','2024-01-01')), quote(strftime('%Q','2024-01-01')), quote(strftime(NULL,'2024-01-01')), quote(strftime('%Y',NULL))",
                ),
                Str::lit(
                    "'53 2020 20'\t'53 2020 20'\t'53 2015 15'\t'53 2015 15'\t'2451545'\t'2440587.5'\t'-1'\t'1704067200'\tNULL\tNULL\tNULL\tNULL\n",
                ),
            ),
            (
                Str::lit("dropin date q11"),
                Str::lit(
                    "SELECT quote(datetime('0000-01-01')), quote(date('0000-02-29')), quote(date('9999-12-31')), quote(date('10000-01-01')), quote(datetime('1969-12-31 23:59:59.5')), quote(unixepoch('1969-12-31 23:59:59.5','subsec')), quote(datetime(-0.5)), quote(date(-1e10))",
                ),
                Str::lit(
                    "'0000-01-01 00:00:00'\t'0000-02-29'\t'9999-12-31'\tNULL\t'1969-12-31 23:59:59'\t-0.5\tNULL\tNULL\n",
                ),
            ),
            (
                Str::lit("dropin date q12"),
                Str::lit(
                    "SELECT quote(date('2024-01-01 24:00:30.5')), quote(time('24:00:30.5')), quote(datetime('2024-01-01 24:00','+1 second')), quote(strftime('%Y-%m-%d %H:%M:%S %j','2024-01-01 24:00')), quote(date('2024-01-31 24:00','start of month')), quote(date('2024-12-31 24:00','start of year')), quote(date('2024-01-01 24:00','start of day'))",
                ),
                Str::lit(
                    "NULL\tNULL\t'2024-01-02 00:00:01'\t'2024-01-02 00:00:00 002'\t'2024-02-01'\t'2025-01-01'\t'2024-01-02'\n",
                ),
            ),
            (
                Str::lit("dropin date q13"),
                Str::lit(
                    "SELECT date('2024-01-01','+1 hour'), date('2024-01-01','+1.9 hours'), date('2024-01-01','+1.999 seconds'), quote(datetime('2024-01-01 00:00:00.999','+0.001 seconds')), quote(datetime('2024-01-01 00:00:00.999','-0.001 seconds')), quote(date('2024-01-01','+1e2 days')), quote(date('2024-01-01','+1. day'))",
                ),
                Str::lit(
                    "2024-01-01\t2024-01-01\t2024-01-01\t'2024-01-01 00:00:01'\t'2024-01-01 00:00:00'\t'2024-04-10'\t'2024-01-02'\n",
                ),
            ),
            (
                Str::lit("dropin date p2 0"),
                Str::lit(
                    "SELECT quote(date(' 2024-01-01')), quote(date('2024-01-01 ')), quote(date('2024-01-01  ')), quote(date('2024-01-01T12:34:56z')), quote(date('2024-01-01t12:34:56')), quote(date('2024-01-01T12:34:56Z')), quote(datetime('2024-01-01 12:34:56z')), quote(datetime(' 2024-01-01 12:34:56')), quote(datetime('2024-01-01 12:34:56 '))",
                ),
                Str::lit(
                    "NULL\t'2024-01-01'\t'2024-01-01'\t'2024-01-01'\tNULL\t'2024-01-01'\t'2024-01-01 12:34:56'\tNULL\t'2024-01-01 12:34:56'\n",
                ),
            ),
            (
                Str::lit("dropin date p2 1"),
                Str::lit(
                    "SELECT quote(time('12:34:56.9')), quote(datetime('2024-01-01 12:34:56.9999','subsec')), quote(datetime('2024-01-01 12:34:56.0009','subsec')), quote(datetime('2024-01-01 12:34:56.9995')), quote(datetime('2024-01-01 12:34:59.9999'))",
                ),
                Str::lit(
                    "'12:34:56'\t'2024-01-01 12:34:56.999'\t'2024-01-01 12:34:56.001'\t'2024-01-01 12:34:56'\t'2024-01-01 12:34:59'\n",
                ),
            ),
            (
                Str::lit("dropin date p2 2"),
                Str::lit(
                    "SELECT quote(date(-0.0001)), quote(date(-0.0)), quote(date(0)), quote(date(0.0001)), quote(datetime(-0.5)), quote(datetime(-1)), quote(datetime(5373484.499)), quote(datetime(5373484.5)), quote(datetime(5373484.6)), quote(date(5373484.5)), quote(date(5373484.4999))",
                ),
                Str::lit(
                    "NULL\t'-4713-11-24'\t'-4713-11-24'\t'-4713-11-24'\tNULL\tNULL\t'9999-12-31 23:58:33'\tNULL\tNULL\tNULL\t'9999-12-31'\n",
                ),
            ),
            (
                Str::lit("dropin date p2 3"),
                Str::lit(
                    "SELECT quote(date('2024-01-01','+1e2 days')), quote(date('2024-01-01','+1E2 days')), quote(date('2024-01-01','+.5 days')), quote(date('2024-01-01','+1e-2 days')), quote(date('2024-01-01','+e2 days')), quote(date('2024-01-01','+1e days')), quote(date('2024-01-01','+1e+ days')), quote(date('2024-01-01','+1.5e1 days'))",
                ),
                Str::lit(
                    "'2024-04-10'\t'2024-04-10'\t'2024-01-01'\t'2024-01-01'\tNULL\tNULL\tNULL\t'2024-01-16'\n",
                ),
            ),
            (
                Str::lit("dropin date p2 4"),
                Str::lit(
                    "SELECT quote(datetime('2024-01-01 12:34:56.5','+0.0 seconds','subsec')), quote(time('2024-01-01 12:34:56.5','+0 seconds','subsec'))",
                ),
                Str::lit("'2024-01-01 12:34:56.500'\t'12:34:56.500'\n"),
            ),
        ]
    },
);

#[test]
fn dropin_date_and_time_queries_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_DATE))?;
    Ok(())
}

/// JSON1 SQL drop-in queries.
pub static DROPIN_JSON: std::sync::LazyLock<[(Str, Str, Str); 17]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("dropin json q0"),
                Str::lit(
                    "SELECT json('{\"a\":1,\"b\":[true,false,null],\"c\":{\"d\":\"x\"}}'), json(' [ 1 , 2 ] '), json('\"a\\nb\"'), json('1e10'), json('-0'), json('1.2300')",
                ),
                Str::lit(
                    "{\"a\":1,\"b\":[true,false,null],\"c\":{\"d\":\"x\"}}\t[1,2]\t\"a\\nb\"\t1e10\t-0\t1.2300\n",
                ),
            ),
            (
                Str::lit("dropin json q2"),
                Str::lit("SELECT json('{\"a\":1,}')"),
                Str::lit("{\"a\":1}\n"),
            ),
            (
                Str::lit("dropin json q3"),
                Str::lit("SELECT json('{a:1}')"),
                Str::lit("{\"a\":1}\n"),
            ),
            (
                Str::lit("dropin json q6"),
                Str::lit(
                    "SELECT json_valid(''), json_valid(' '), json_valid('null'), json_valid('true'), json_valid('1'), json_valid('1.'), json_valid('+1'), json_valid('NaN'), json_valid('Infinity'), json_valid('0x10'), json_valid('\"\\u0000\"')",
                ),
                Str::lit("0\t0\t1\t1\t1\t0\t0\t0\t0\t0\t1\n"),
            ),
            (
                Str::lit("dropin json q7"),
                Str::lit(
                    "SELECT json_extract('{\"a\":{\"b\":[1,2,{\"c\":3}]}}','$.a.b[2].c'), json_extract('{\"a\":{\"b\":[1,2,{\"c\":3}]}}','$.a.b[2]'), json_extract('[0,1,2]','$[0]'), json_extract('[0,1,2]','$[#]'), json_extract('[0,1,2]','$[#-0]'), json_extract('[0,1,2]','$[#-4]'), json_extract('{\"a\":1}','$.a[0]'), json_extract('{\"a\":1}','$[0]')",
                ),
                Str::lit("3\t{\"c\":3}\t0\t\t\t\t\t\n"),
            ),
            (
                Str::lit("dropin json q8"),
                Str::lit(
                    "SELECT json_extract('{\"\":\"empty\",\"a b\":2,\"a.b\":3,\"a\\\"b\":4,\"a\\\\b\":5}','$.\"\"'), json_extract('{\"\":\"empty\",\"a b\":2,\"a.b\":3,\"a\\\"b\":4,\"a\\\\b\":5}','$.\"a b\"'), json_extract('{\"\":\"empty\",\"a b\":2,\"a.b\":3,\"a\\\"b\":4,\"a\\\\b\":5}','$.\"a.b\"'), json_extract('{\"\":\"empty\",\"a b\":2,\"a.b\":3,\"a\\\"b\":4,\"a\\\\b\":5}','$.\"a\\\"b\"'), json_extract('{\"\":\"empty\",\"a b\":2,\"a.b\":3,\"a\\\"b\":4,\"a\\\\b\":5}','$.\"a\\\\b\"')",
                ),
                Str::lit("empty\t2\t3\t4\t5\n"),
            ),
            (
                Str::lit("dropin json q10"),
                Str::lit(
                    "SELECT json_set('{\"a\":1}','$.a.b',2), json_set('[1,2]','$[0]',9,'$[1]',8), json_set('[1,2]','$[2]',3), json_set('[1,2]','$[#]',3), json_set('[1,2]','$[#-1]',7), json_insert('[1,2]','$[0]',9), json_insert('[1,2]','$[2]',3), json_replace('[1,2]','$[0]',9), json_replace('{\"a\":1}','$.a',9), json_replace('{\"a\":1}','$.z',9)",
                ),
                Str::lit(
                    "{\"a\":1}\t[9,8]\t[1,2,3]\t[1,2,3]\t[1,7]\t[1,2]\t[1,2,3]\t[9,2]\t{\"a\":9}\t{\"a\":1}\n",
                ),
            ),
            (
                Str::lit("dropin json q11"),
                Str::lit(
                    "SELECT json_remove('{\"a\":1,\"a\":2}','$.a'), json_set('{\"a\":1,\"a\":2}','$.a',9), json_insert('{\"a\":1,\"a\":2}','$.a',9), json_replace('{\"a\":1,\"a\":2}','$.a',9), json_extract('{\"a\":1,\"a\":2}','$.a')",
                ),
                Str::lit("{\"a\":2}\t{\"a\":9,\"a\":2}\t{\"a\":1,\"a\":2}\t{\"a\":9,\"a\":2}\t1\n"),
            ),
            (
                Str::lit("dropin json q12"),
                Str::lit(
                    "SELECT json_patch('{\"a\":{\"b\":1,\"c\":2}}','{\"a\":{\"b\":null,\"d\":3}}'), json_patch('{\"a\":1}','{\"a\":{\"b\":2}}'), json_patch('{\"a\":{\"b\":2}}','{\"a\":1}'), json_patch('{\"a\":[1,2]}','{\"a\":{\"b\":3}}'), json_patch('{\"a\":{\"b\":3}}','{\"a\":[1,2]}'), json_patch('[1,2]','[3]'), json_patch('{\"a\":1}','[1]'), json_patch('{\"a\":1}','{\"b\":null}')",
                ),
                Str::lit(
                    "{\"a\":{\"c\":2,\"d\":3}}\t{\"a\":{\"b\":2}}\t{\"a\":1}\t{\"a\":{\"b\":3}}\t{\"a\":[1,2]}\t[3]\t[1]\t{\"a\":1}\n",
                ),
            ),
            (
                Str::lit("dropin json q13"),
                Str::lit(
                    "SELECT json_quote('a\\nb\\t\"c\\\\'), json_quote('null'), json_quote('true'), json_quote(char(0)||'x'), json_quote(0.0), json_quote(-0.0), json_quote(1e300), json_quote(1e-300), json_quote(9223372036854775807)",
                ),
                Str::lit(
                    "\"a\\\\nb\\\\t\\\"c\\\\\\\\\"\t\"null\"\t\"true\"\t\"\\u0000x\"\t0.0\t0.0\t1.0e+300\t1.0e-300\t9223372036854775807\n",
                ),
            ),
            (
                Str::lit("dropin json q14"),
                Str::lit(
                    "SELECT json_array_length('[]'), json_array_length('{}'), json_array_length('{\"a\":[1,2,3]}','$.a'), json_array_length('[1,2,3]','$[1]'), json_array_length('{\"a\":1}','$.a'), json_array_length('{\"a\":1}','$.z'), json_type('{\"a\":[1]}','$.a'), json_type('[1]','$[0]'), json_type('{\"a\":1}','$.z')",
                ),
                Str::lit("0\t0\t3\t0\t0\t\tarray\tinteger\t\n"),
            ),
            (
                Str::lit("dropin json q16"),
                Str::lit(
                    "SELECT '[1,2]'->'$', '[1,2]'->'$[#]', '[1,2]'->'$[#-1]', '{\"a\":1}'->'$', '{\"a\":1}'->'$.a', '{\"a\":1}'->>'$.a', '1'->'$', '\"x\"'->'$', 'true'->'$', 'null'->'$', quote('null'->'$'), '{\"a\":[10,20]}'->'$.a'->1, '{\"a\":[10,20]}'->>'$.a'->1",
                ),
                Str::lit("[1,2]\t\t2\t{\"a\":1}\t1\t1\t1\t\"x\"\ttrue\tnull\t'null'\t20\t20\n"),
            ),
            (
                Str::lit("dropin json q17"),
                Str::lit(
                    "SELECT json_error_position('{\"a\":1}'), json_error_position('{\"a\":}'), json_error_position('[1,2'), json_error_position('  x')",
                ),
                Str::lit("0\t6\t5\t3\n"),
            ),
            (
                Str::lit("dropin json q18"),
                Str::lit(
                    "SELECT json_extract('{\"a\":1}','$', '$'), json_extract('[1,2]','$[0]','$[1]'), json_extract('{\"a\":1}','$.a','$.b'), json_extract('{\"a\":1}','$')",
                ),
                Str::lit("[{\"a\":1},{\"a\":1}]\t[1,2]\t[1,null]\t{\"a\":1}\n"),
            ),
            (
                Str::lit("dropin json q19"),
                Str::lit(
                    "SELECT json_type('1'), json_type('1.5'), json_type('\"x\"'), json_type('true'), json_type('false'), json_type('null'), json_type('[]'), json_type('{}'), json_array_length('1'), json_array_length('\"x\"'), json_array_length('null')",
                ),
                Str::lit("integer\treal\ttext\ttrue\tfalse\tnull\tarray\tobject\t0\t0\t0\n"),
            ),
            (
                Str::lit("dropin json q20"),
                Str::lit(
                    "SELECT json_patch('{\"a\":1}','{\"a\":null,\"b\":null}'), json_patch('{\"a\":{\"x\":1}}','{\"a\":{\"x\":null,\"y\":2}}'), json_patch('{\"a\":1}','{}'), json_patch('{}','{\"a\":1}'), json_patch(NULL,'{}'), json_patch('{}',NULL)",
                ),
                Str::lit("{}\t{\"a\":{\"y\":2}}\t{\"a\":1}\t{\"a\":1}\t\t\n"),
            ),
            (
                Str::lit("dropin json q21"),
                Str::lit(
                    "SELECT json_remove('{\"a\":1,\"b\":2}','$.a','$.b','$.z'), json_remove('[1,2,3]','$[#-1]','$[0]'), json_remove('[1,2,3]','$[5]'), json_remove('{\"a\":1}','$.a','$.a'), json_remove('{\"a\":1}','$','$.a')",
                ),
                Str::lit("{}\t[2]\t[1,2,3]\t{}\t\n"),
            ),
        ]
    },
);

#[test]
fn dropin_json1_queries_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_JSON))?;
    Ok(())
}

/// JSON5 SQL drop-in queries.
pub static DROPIN_JSON5: std::sync::LazyLock<[(Str, Str, Str); 60]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("dropin json5 extra 2"),
                Str::lit("SELECT json('[1,2,]')"),
                Str::lit("[1,2]\n"),
            ),
            (
                Str::lit("dropin json5 extra 6"),
                Str::lit("SELECT json('{a:1, b:2}')"),
                Str::lit("{\"a\":1,\"b\":2}\n"),
            ),
            (
                Str::lit("dropin json5 extra 7"),
                Str::lit("SELECT json('[+1,-.5,0x10,Infinity,-Infinity,NaN,10]')"),
                Str::lit("[1,-0.5,16,9e999,-9e999,null,10]\n"),
            ),
            (
                Str::lit("dropin json5 extra 8"),
                Str::lit("SELECT json('[1., .5, +0, -0.0, 1e2]')"),
                Str::lit("[1.0,0.5,0,-0.0,1e2]\n"),
            ),
            (
                Str::lit("dropin json5 extra 9"),
                Str::lit("SELECT json('{a:\"x\", b:true, c:null}')"),
                Str::lit("{\"a\":\"x\",\"b\":true,\"c\":null}\n"),
            ),
            (
                Str::lit("dropin json5 extra 12"),
                Str::lit("SELECT json('\"\\\\x41\"')"),
                Str::lit("\"\\\\x41\"\n"),
            ),
            (
                Str::lit("dropin json5 extra 13"),
                Str::lit("SELECT json('{/*c*/a:1}')"),
                Str::lit("{\"a\":1}\n"),
            ),
            (
                Str::lit("dropin json5 extra 14"),
                Str::lit("SELECT json('{a:1, /*c*/ b:2}')"),
                Str::lit("{\"a\":1,\"b\":2}\n"),
            ),
            (
                Str::lit("dropin json5 extra 15"),
                Str::lit("SELECT json_valid('{a:1}')"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 16"),
                Str::lit("SELECT json_valid('{a:1}',1)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 17"),
                Str::lit("SELECT json_valid('{a:1}',2)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 18"),
                Str::lit("SELECT json_valid('{\"a\":1,}',1)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 19"),
                Str::lit("SELECT json_valid('{\"a\":1,}',2)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 21"),
                Str::lit("SELECT json_valid('[[1]]',4)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 22"),
                Str::lit("SELECT json_valid('{\"a\":1}',4)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 23"),
                Str::lit("SELECT json_valid('{\"a\":1}',8)"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 24"),
                Str::lit("SELECT json_valid('{\"a\":1}',9)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 25"),
                Str::lit("SELECT json_valid('{\"a\":1}',10)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 26"),
                Str::lit("SELECT json_valid('{\"a\":1,}',6)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 27"),
                Str::lit("SELECT json_valid(NULL)"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 28"),
                Str::lit("SELECT json_valid(NULL,1)"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 29"),
                Str::lit("SELECT json_valid(123)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 30"),
                Str::lit("SELECT json_valid(123,1)"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 31"),
                Str::lit("SELECT json_valid(x'7b7d')"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 32"),
                Str::lit("SELECT json('\"\\\\x6a\\\\x4A\"')"),
                Str::lit("\"\\\\x6a\\\\x4A\"\n"),
            ),
            (
                Str::lit("dropin json5 extra 35"),
                Str::lit("SELECT json_error_position('{\"a\":1}')"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 36"),
                Str::lit("SELECT json_error_position('{\"a\":}')"),
                Str::lit("6\n"),
            ),
            (
                Str::lit("dropin json5 extra 37"),
                Str::lit("SELECT json_error_position('[1,2')"),
                Str::lit("5\n"),
            ),
            (
                Str::lit("dropin json5 extra 38"),
                Str::lit("SELECT json_error_position('  x')"),
                Str::lit("3\n"),
            ),
            (
                Str::lit("dropin json5 extra 39"),
                Str::lit("SELECT json_error_position('')"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 40"),
                Str::lit("SELECT json_error_position(NULL)"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 41"),
                Str::lit("SELECT json_error_position(' [1,] ')"),
                Str::lit("0\n"),
            ),
            (
                Str::lit("dropin json5 extra 42"),
                Str::lit("SELECT json_extract('[1,2]','$[#]')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 43"),
                Str::lit("SELECT json_extract('[1,2]','$[#-0]')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 44"),
                Str::lit("SELECT json_extract('[1,2]','$[#-00]')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 45"),
                Str::lit("SELECT json_extract('[1,2]','$[01]')"),
                Str::lit("2\n"),
            ),
            (
                Str::lit("dropin json5 extra 46"),
                Str::lit("SELECT json_extract('[1,2]','$[00]')"),
                Str::lit("1\n"),
            ),
            (
                Str::lit("dropin json5 extra 47"),
                Str::lit("SELECT json_extract('{\"a\":1}','$[#]')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 48"),
                Str::lit("SELECT json_extract('{\"a\":1}','$[#-0]')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 49"),
                Str::lit("SELECT json_set('[1,2]','$[#-0]',9)"),
                Str::lit("[1,2,9]\n"),
            ),
            (
                Str::lit("dropin json5 extra 50"),
                Str::lit("SELECT json_set('[1,2]','$[#]',9)"),
                Str::lit("[1,2,9]\n"),
            ),
            (
                Str::lit("dropin json5 extra 51"),
                Str::lit("SELECT json_extract('{\"a b\":7}','$.a b')"),
                Str::lit("7\n"),
            ),
            (
                Str::lit("dropin json5 extra 52"),
                Str::lit("SELECT json_extract('{\"a\":1}','$.\"\\\\u0061\"')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 extra 53"),
                Str::lit("SELECT json_extract('{\"a\":1}','$.\"\\\\x61\"')"),
                Str::lit("\n"),
            ),
            (
                Str::lit("dropin json5 str 0"),
                Str::lit("SELECT json('{''a'':1}')"),
                Str::lit("{\"a\":1}\n"),
            ),
            (
                Str::lit("dropin json5 str 1"),
                Str::lit("SELECT json('{''a'':''x''}')"),
                Str::lit("{\"a\":\"x\"}\n"),
            ),
            (
                Str::lit("dropin json5 str 2"),
                Str::lit("SELECT json('{''a'':''it\\''s''}')"),
                Str::lit("{\"a\":\"it's\"}\n"),
            ),
            (
                Str::lit("dropin json5 str 3"),
                Str::lit("SELECT json('''line\nbreak''')"),
                Str::lit("\"line\\nbreak\"\n"),
            ),
            (
                Str::lit("dropin json5 str 4"),
                Str::lit("SELECT json('''\\u0041''')"),
                Str::lit("\"\\u0041\"\n"),
            ),
            (
                Str::lit("dropin json5 str 5"),
                Str::lit("SELECT json('''\\x61''')"),
                Str::lit("\"\\u0061\"\n"),
            ),
            (
                Str::lit("dropin json5 str 6"),
                Str::lit("SELECT json('''é''')"),
                Str::lit("\"é\"\n"),
            ),
            (
                Str::lit("dropin json5 str 7"),
                Str::lit("SELECT json('\"A\"')"),
                Str::lit("\"A\"\n"),
            ),
            (
                Str::lit("dropin json5 str 8"),
                Str::lit("SELECT json('// c\n[1]')"),
                Str::lit("[1]\n"),
            ),
            (
                Str::lit("dropin json5 str 9"),
                Str::lit("SELECT json('[1] // end')"),
                Str::lit("[1]\n"),
            ),
            (
                Str::lit("dropin json5 str 10"),
                Str::lit("SELECT json('{a:1/*x*/, b:2}')"),
                Str::lit("{\"a\":1,\"b\":2}\n"),
            ),
            (
                Str::lit("dropin json5 str 13"),
                Str::lit("SELECT json('{unquoted_key:1, key2:2, _y:3}')"),
                Str::lit("{\"unquoted_key\":1,\"key2\":2,\"_y\":3}\n"),
            ),
            (
                Str::lit("dropin json5 val 14"),
                Str::lit(
                    "SELECT json_valid('{''a'':1}'), json_valid('{''a'':1}',1), json_valid('{''a'':1}',2)",
                ),
                Str::lit("0\t0\t1\n"),
            ),
            (
                Str::lit("dropin json5 val 15"),
                Str::lit(
                    "SELECT json_valid('{''a'':1,}'), json_valid('{''a'':1,}',1), json_valid('{''a'':1,}',2)",
                ),
                Str::lit("0\t0\t1\n"),
            ),
            (
                Str::lit("dropin json5 val 16"),
                Str::lit(
                    "SELECT json_valid('{\"a\":1,}'), json_valid('{\"a\":1,}',1), json_valid('{\"a\":1,}',2)",
                ),
                Str::lit("0\t0\t1\n"),
            ),
            (
                Str::lit("dropin json5 val 17"),
                Str::lit(
                    "SELECT json_valid('''x'''), json_valid('''x''',1), json_valid('''x''',2)",
                ),
                Str::lit("0\t0\t1\n"),
            ),
        ]
    },
);

#[test]
fn dropin_json5_queries_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_JSON5))?;
    Ok(())
}

/// Trigger, core scalar, blob, glob, printf, and current-time SQL drop-in scripts.
pub static DROPIN_CORE: std::sync::LazyLock<[(Str, Str, Str); 24]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("dropin trigger trig2"),
                Str::lit(
                    "CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT);\nCREATE TABLE log(k TEXT, c INT, tc INT, ri INT);\nCREATE TRIGGER tr AFTER INSERT ON t BEGIN\n  INSERT INTO log VALUES('after outer', changes(), total_changes(), last_insert_rowid());\n  INSERT INTO t(id,v) VALUES(100+new.id, 'nested');\n  INSERT INTO log VALUES('after nested ins', changes(), total_changes(), last_insert_rowid());\n  UPDATE t SET v=upper(v) WHERE id=100+new.id;\n  INSERT INTO log VALUES('after nested upd', changes(), total_changes(), last_insert_rowid());\n  DELETE FROM t WHERE id=100+new.id;\n  INSERT INTO log VALUES('after nested del', changes(), total_changes(), last_insert_rowid());\nEND;\nINSERT INTO t(id,v) VALUES(5,'a');\nSELECT 'post1', changes(), total_changes(), last_insert_rowid();\nSELECT k,c,tc,ri FROM log;\nINSERT INTO t(v) VALUES('b'),('c');\nSELECT 'post2', changes(), total_changes(), last_insert_rowid();\nSELECT k,c,tc,ri FROM log WHERE rowid>4;\n",
                ),
                Str::lit(
                    "post1\t1\t8\t5\nafter outer\t0\t0\t5\nafter nested ins\t1\t2\t105\nafter nested upd\t1\t4\t2\nafter nested del\t1\t6\t3\npost2\t2\t24\t7\nafter outer\t1\t8\t6\nafter nested ins\t1\t10\t106\nafter nested upd\t1\t12\t6\nafter nested del\t1\t14\t7\nafter outer\t1\t15\t7\nafter nested ins\t1\t17\t107\nafter nested upd\t1\t19\t10\nafter nested del\t1\t21\t11\n",
                ),
            ),
            (
                Str::lit("dropin trigger trig3"),
                Str::lit(
                    "CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT);\nCREATE TABLE log(k TEXT, c INT, tc INT, ri INT);\nINSERT INTO t(id,v) VALUES(1,'a'),(2,'b'),(3,'c');\nSELECT 'after multi', changes(), total_changes(), last_insert_rowid();\nCREATE TRIGGER ad AFTER DELETE ON t BEGIN\n  INSERT INTO log VALUES('start del', changes(), total_changes(), last_insert_rowid());\n  INSERT INTO t(id,v) VALUES(50,'x');\n  INSERT INTO log VALUES('after ins', changes(), total_changes(), last_insert_rowid());\nEND;\nDELETE FROM t WHERE id=1;\nSELECT 'post delete', changes(), total_changes(), last_insert_rowid();\nSELECT * FROM log;\nCREATE TRIGGER au AFTER UPDATE ON t BEGIN\n  INSERT INTO t(id,v) VALUES(60,'y');\nEND;\nUPDATE t SET v=v||'!' WHERE id=2;\nSELECT 'post update', changes(), total_changes(), last_insert_rowid();\nCREATE TRIGGER bi BEFORE INSERT ON t BEGIN\n  INSERT INTO log VALUES('before ins', changes(), total_changes(), last_insert_rowid());\nEND;\nINSERT INTO t(id,v) VALUES(70,'z');\nSELECT 'post before+after', changes(), total_changes(), last_insert_rowid();\nSELECT * FROM log WHERE k='before ins';\n",
                ),
                Str::lit(
                    "after multi\t3\t3\t3\npost delete\t1\t7\t3\nstart del\t3\t3\t3\nafter ins\t1\t5\t50\npost update\t1\t9\t3\npost before+after\t1\t11\t70\nbefore ins\t1\t9\t3\n",
                ),
            ),
            (
                Str::lit("dropin core q0"),
                Str::lit(
                    "SELECT substr('abcdef',1,3), substr('abcdef',0,3), substr('abcdef',-3), substr('abcdef',2,-2), substr('abcdef',-2,-2), substr('abcdef',0), substr('abcdef',1,0), substr('abcdef',9,2), substr(x'414243',2,1), substr('abc',1,100)",
                ),
                Str::lit("abc\tab\tdef\ta\tcd\tabcdef\t\t\tB\tabc\n"),
            ),
            (
                Str::lit("dropin core q1"),
                Str::lit(
                    "SELECT length('abc'), length('éx'), length(123), length(1.0), length(x'00ff'), length(''), octet_length('éx'), octet_length(123), octet_length(x'00ff'), octet_length(NULL), length(NULL)",
                ),
                Str::lit("3\t2\t3\t3\t2\t0\t3\t3\t2\t\t\n"),
            ),
            (
                Str::lit("dropin core q2"),
                Str::lit(
                    "SELECT instr('abcabc','bc'), instr('abc','x'), instr('abc',''), instr(x'414243',x'4243'), instr(123,2), instr('abc',x'62'), instr(NULL,'a'), instr('abc',NULL)",
                ),
                Str::lit("2\t0\t1\t2\t2\t2\t\t\n"),
            ),
            (
                Str::lit("dropin core q3"),
                Str::lit(
                    "SELECT replace('abcabc','b','X'), replace('abc','','X'), replace('abc','b',''), replace(NULL,'a','b'), replace('abc','a',NULL), replace(123,2,9)",
                ),
                Str::lit("aXcaXc\tabc\tac\t\t\t193\n"),
            ),
            (
                Str::lit("dropin core q4"),
                Str::lit(
                    "SELECT quote(trim('  x  ')), quote(trim('xxaxx','x')), quote(trim('abc','cba')), quote(ltrim('  x  ')), quote(rtrim('  x  ')), quote(trim(NULL,'x')), quote(trim('x',NULL)), quote(trim('abc',''))",
                ),
                Str::lit("'x'\t'a'\t''\t'x  '\t'  x'\tNULL\tNULL\t'abc'\n"),
            ),
            (
                Str::lit("dropin core q5"),
                Str::lit(
                    "SELECT unicode('éx'), unicode(''), unicode(NULL), unicode(x'41'), char(65,66,233), char(0x1f600), char(-1), char(NULL), typeof(char(NULL)), hex(char(0))",
                ),
                Str::lit("233\t\t\t65\tABé\t😀\t�\t\ttext\t00\n"),
            ),
            (
                Str::lit("dropin core q6"),
                Str::lit(
                    "SELECT hex('abc'), hex(x'00ff'), hex(123), hex(1.5), hex(NULL), quote('a''b'), quote(x'41'), quote(NULL), quote(1.0), quote(1e20), quote(1e-7), quote(-0.0)",
                ),
                Str::lit(
                    "616263\t00FF\t313233\t312E35\t\t'a''b'\tX'41'\tNULL\t1.0\t1.0e+20\t1.0e-07\t0.0\n",
                ),
            ),
            (
                Str::lit("dropin core q8"),
                Str::lit(
                    "SELECT sign(-5), sign(0), sign(5), sign(-1.5), sign('2.5'), sign('x'), sign(NULL), abs(-5), abs(-1.5), abs('-3.0'), abs(NULL)",
                ),
                Str::lit("-1\t0\t1\t-1\t1\t\t\t5\t1.5\t3.0\t\n"),
            ),
            (
                Str::lit("dropin core q9"),
                Str::lit(
                    "SELECT round(1.5), round(2.5), round(-1.5), round(1.234,2), round(1.235,2), round(1234,-2), round(1.5,0), round(NULL), round('2.675',2), round(1.234,40), round(1.234,-5)",
                ),
                Str::lit("2.0\t3.0\t-2.0\t1.23\t1.24\t1234.0\t2.0\t\t2.67\t1.234\t1.0\n"),
            ),
            (
                Str::lit("dropin core q11"),
                Str::lit(
                    "SELECT glob('a*','abc'), glob('a?c','abc'), glob('a[bd]c','abc'), glob('a[!b]c','abc'), glob('a*c','ab'), glob('A*','abc'), glob(NULL,'a'), like('a%','abc')",
                ),
                Str::lit("1\t1\t1\t1\t0\t0\t\t1\n"),
            ),
            (
                Str::lit("dropin core q12"),
                Str::lit(
                    "SELECT 'ABC' LIKE 'a%', 'abc' LIKE 'A%', 'a_c' LIKE 'a\\_c' ESCAPE '\\', 'a%c' LIKE 'a\\%c' ESCAPE '\\', 'a_c' LIKE 'a!_c' ESCAPE '!', 'abc' LIKE 'a%c', 'abc' LIKE 'a_c', 'abc' LIKE NULL, NULL LIKE '%', 'abc' NOT LIKE 'a%'",
                ),
                Str::lit("1\t1\t1\t1\t1\t1\t1\t\t\t0\n"),
            ),
            (
                Str::lit("dropin core q14"),
                Str::lit(
                    "SELECT printf('%d|%i|%u|%x|%X|%o|%c|%s|%%', -5, 7, 255, 255, 255, 8, 65, 'hi'), printf('%5d|%-5d|%05d|%+d|% d', 42, 42, 42, 42, 42), printf('%.3s|%5.2s|%-5s|', 'abcdef','abcdef','x'), printf('%f|%.2f|%8.2f|%e|%E|%g|%G', 3.14159, 1.235, -3.14, 1234.5, 0.00012, 1234.5, 0.0000123)",
                ),
                Str::lit(
                    "-5|7|255|ff|FF|10|6|hi|%\t   42|42   |00042|+42| 42\tabc|   ab|x    |\t3.141590|1.24|   -3.14|1.234500e+03|1.200000E-04|1234.5|1.23E-05\n",
                ),
            ),
            (
                Str::lit("dropin core q15"),
                Str::lit(
                    "SELECT printf('%08.2f|%+.2f|% .2f|%-8.2f|', -3.14159, 3.14159, 3.14159, 3.14159), printf('%d|%d|%d', 9223372036854775807, -9223372036854775808, '123abc'), printf('%s|%s', NULL, 12.5), printf('%c|%c', 0, 'éx')",
                ),
                Str::lit(
                    "-0003.14|+3.14| 3.14|3.14    |\t9223372036854775807|-9223372036854775808|123\t|12.5\t0|é\n",
                ),
            ),
            (
                Str::lit("dropin core q16"),
                Str::lit(
                    "SELECT printf('%z|%q|%Q|%w', 'a''b', 'a''b', 'a''b', 'a''b'), format('%d-%s', 5, 'x'), printf('')",
                ),
                Str::lit("a'b|a''b|'a''b'|a'b\t5-x\t\n"),
            ),
            (
                Str::lit("dropin core q19"),
                Str::lit(
                    "SELECT likely(5), unlikely(5), likelihood(5,0.5), likelihood(5,0.0), likelihood(NULL,0.5)",
                ),
                Str::lit("5\t5\t5\t5\t\n"),
            ),
            (
                Str::lit("dropin core q21"),
                Str::lit(
                    "SELECT min(1,2,3), max(1,2,3), min(1,NULL), max(NULL,1), min('a',1), max('a',1), min(1,'a',NULL), max(3,2,1)",
                ),
                Str::lit("1\t3\t\t\t1\ta\t\t3\n"),
            ),
            (
                Str::lit("dropin core q22"),
                Str::lit(
                    "SELECT typeof(cast('12abc' as integer)), cast('12abc' as integer), cast('  -4.5x' as real), cast('12.0' as numeric), typeof(cast('12.0' as numeric)), cast(12 as text), cast(12 as blob), cast(x'31' as integer), cast(NULL as integer), cast('99999999999999999999' as integer)",
                ),
                Str::lit("integer\t12\t-4.5\t12\tinteger\t12\t12\t1\t\t9223372036854775807\n"),
            ),
            (
                Str::lit("dropin core q24"),
                Str::lit(
                    "SELECT unicode(char(0x80)), hex(cast(1.0 as blob)), typeof(cast(1.0 as text)), cast(1.0 as text), cast(1.5 as text), cast(-0.0 as text)",
                ),
                Str::lit("128\t312E30\ttext\t1.0\t1.5\t0.0\n"),
            ),
            (
                Str::lit("dropin zeroblob sizes"),
                Str::lit(
                    "SELECT length(zeroblob(0)), length(zeroblob(-1)), hex(zeroblob(3)), quote(zeroblob(-1))",
                ),
                Str::lit("0\t0\t000000\tX''\n"),
            ),
            (
                Str::lit("dropin glob bracket sets and like function"),
                Str::lit(
                    "SELECT glob('a*','abc'), glob('a*','Abc'), glob('a[^b]c','abc'), glob('a[!b]c','abc'), glob('a[b-d]c','acc'), glob('a[b-d]c','aec'), glob(NULL,'a'), glob('a',NULL), like('a%','abc'), like('a%','Abc'), like(NULL,'a'), like('a',NULL)",
                ),
                Str::lit("1\t0\t0\t1\t1\t0\t\t\t1\t1\t\t\n"),
            ),
            (
                Str::lit("dropin printf percent z q Q w"),
                Str::lit(
                    "SELECT printf('%z|%q|%Q|%w', 'a''b', 'a''b', 'a''b', 'a''b'), printf('[%5z]|[%-5z]|[%.2z]', 'abc', 'abc', 'abc'), quote(printf('%z', NULL)), quote(printf('X%zY', NULL)), quote(printf('X%qY', NULL)), quote(printf('X%QY', NULL)), quote(printf('X%wY', NULL))",
                ),
                Str::lit(
                    "a'b|a''b|'a''b'|a'b\t[  abc]|[abc  ]|[ab]\t''\t'XY'\t'X(NULL)Y'\t'XNULLY'\t'X(NULL)Y'\n",
                ),
            ),
            (
                Str::lit("dropin current date time timestamp and defaults"),
                Str::lit(
                    "SELECT CURRENT_DATE = date('now'), CURRENT_TIME = time('now'), CURRENT_TIMESTAMP = datetime('now'), CURRENT_DATE = CURRENT_DATE, CURRENT_TIMESTAMP = CURRENT_TIMESTAMP, length(CURRENT_DATE), length(CURRENT_TIME), length(CURRENT_TIMESTAMP), substr(CURRENT_TIMESTAMP, 5, 1), substr(CURRENT_TIMESTAMP, 11, 1); CREATE TABLE d(id INT, a DEFAULT CURRENT_DATE, b DEFAULT CURRENT_TIME, c DEFAULT CURRENT_TIMESTAMP); INSERT INTO d(id) VALUES(1); SELECT a = date('now'), b = time('now'), c = datetime('now'), typeof(a), typeof(b), typeof(c), length(a), length(b), length(c) FROM d;",
                ),
                Str::lit("1\t1\t1\t1\t1\t10\t8\t19\t-\t \n1\t1\t1\ttext\ttext\ttext\t10\t8\t19\n"),
            ),
        ]
    },
);

#[test]
fn dropin_core_and_trigger_scripts_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_CORE))?;
    let _fs = MemRoot::new();
    assert_eq!(
        &*drop_script_seeded(
            "SELECT length(randomblob(0)), length(randomblob(-1)), length(randomblob(NULL)), typeof(randomblob(0)), length(randomblob(4)), typeof(random())"
        )?,
        "1\t1\t1\tblob\t4\tinteger\n"
    );
    Ok(())
}

#[test]
fn dropin_changes_api_outcomes_and_getters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let created = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT UNIQUE)")?;
        assert!(
            created.changes == 0 && created.total_changes == 0 && created.last_insert_rowid == 0
        );
        assert!(
            Database::changes(db) == 0
                && Database::total_changes(db) == 0
                && Database::last_insert_rowid(db) == 0
        );
        let ins = db.exec("INSERT INTO t(v) VALUES('a')")?;
        assert!(ins.changes == 1 && ins.total_changes == 1 && ins.last_insert_rowid == 1);
        assert!(
            Database::changes(db) == 1
                && Database::total_changes(db) == 1
                && Database::last_insert_rowid(db) == 1
        );
        let rows = db.query("SELECT changes(), total_changes(), last_insert_rowid()")?;
        assert!(
            rows.outcome.changes == 1
                && rows.outcome.total_changes == 1
                && rows.outcome.last_insert_rowid == 1
        );
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(a) if *a == 1));
        assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Int(b) if *b == 1));
        assert!(matches!(&rows.rows[0].vals[2], OwnedVal::Int(c) if *c == 1));
        let multi = db.exec("INSERT INTO t(v) VALUES('b'),('c')")?;
        assert!(multi.changes == 2 && multi.total_changes == 3 && multi.last_insert_rowid == 3);
        let ddl = db.exec("CREATE TABLE u(x)")?;
        assert!(ddl.changes == 2 && ddl.total_changes == 3 && ddl.last_insert_rowid == 3);
        let upd = db.exec("UPDATE t SET v = upper(v) WHERE id < 3")?;
        assert!(upd.changes == 2 && upd.total_changes == 5 && upd.last_insert_rowid == 3);
        let del = db.exec("DELETE FROM t WHERE v = 'c'")?;
        assert!(del.changes == 1 && del.total_changes == 6 && del.last_insert_rowid == 3);
        let ignored = db.exec("INSERT OR IGNORE INTO t(id, v) VALUES(1, 'z')")?;
        assert!(
            ignored.changes == 0 && ignored.total_changes == 6 && ignored.last_insert_rowid == 3
        );
        let failed = db.exec("INSERT INTO t(v) VALUES('A')");
        assert!(matches!(failed, Err(Error::Constraint)));
        assert!(
            Database::changes(db) == 0
                && Database::total_changes(db) == 6
                && Database::last_insert_rowid(db) == 3
        );
        let after = db.query("SELECT changes(), total_changes(), last_insert_rowid()")?;
        assert!(matches!(&after.rows[0].vals[0], OwnedVal::Int(a) if *a == 0));
        assert!(matches!(&after.rows[0].vals[1], OwnedVal::Int(b) if *b == 6));
        assert!(matches!(&after.rows[0].vals[2], OwnedVal::Int(c) if *c == 3));
        let replaced = db.exec("INSERT OR REPLACE INTO t(v) VALUES('B')")?;
        assert!(
            replaced.changes == 1 && replaced.total_changes == 7 && replaced.last_insert_rowid == 3
        );
        let _ = db.exec(
            "BEGIN; INSERT INTO t(v) VALUES('d'); UPDATE t SET v = v || '!' WHERE id = 3; ROLLBACK",
        )?;
        assert!(
            Database::changes(db) == 1
                && Database::total_changes(db) == 9
                && Database::last_insert_rowid(db) == 4
        );
        Ok(())
    }
}

#[test]
fn dropin_json_malformed_input_and_flags_fail_as_sql_errors() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert!(matches!(
            drop_script("SELECT json('{')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_extract('{','$')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_extract('{}','$.a.')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_set('{}','$.a')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_quote(x'41')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_array(x'41')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_object(NULL, 1)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_valid('{}', 0)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_valid('{}', 16)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json_valid('{}', NULL)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_script("SELECT json('// comment only')"),
            Err(Error::Sql(..))
        ));
        assert_eq!(
            &*drop_sql(
                "SELECT json_valid('{'), json_valid('{\"a\":1}', 1), json_valid('{a:1}', 2), json_error_position('{\"a\":}')"
            )?,
            "0\t1\t1\t6\n"
        );
        Ok(())
    }
}

#[test]
fn json_accepts_json_text_in_blobs_and_rejects_malformed_blobs() -> TestResult {
    // Avoid 8-byte `{...}` objects: SQLite 3.45+ treats them as JSONB headers,
    // and bsqlite parses BLOBs as JSON text only.
    let ddl = "CREATE TABLE docs(raw BLOB);";
    let ins = "INSERT INTO docs VALUES(CAST('  { \"name\" : \"x\" , \"n\" : 42 }  ' AS BLOB));";
    let cases: [(Str, Str, Str); 5] = [
        (
            Str::lit("cast object"),
            Str::lit("SELECT json(CAST('{\"name\": \"x\"}' AS BLOB))"),
            Str::lit("{\"name\":\"x\"}\n"),
        ),
        (
            Str::lit("two computed blobs preserve subtype"),
            Str::lit("SELECT json_array(json(unhex('5B312C325D')), json(unhex('5B332C345D')))"),
            Str::lit("[[1,2],[3,4]]\n"),
        ),
        (
            Str::lit("json5 blob"),
            Str::lit("SELECT json(CAST('{unquoted: 1, items: [2, 3,]}' AS BLOB))"),
            Str::lit("{\"unquoted\":1,\"items\":[2,3]}\n"),
        ),
        (
            Str::lit("raw high byte literal"),
            Str::lit("SELECT hex(json(X'22FF22')), typeof(json(X'22FF22'))"),
            Str::lit("22FF22\ttext\n"),
        ),
        (
            Str::lit("inline table blob row"),
            Str::from(format!("{ddl} {ins} SELECT json(raw) FROM docs;")),
            Str::lit("{\"name\":\"x\",\"n\":42}\n"),
        ),
    ];
    check_dropin(&cases)?;
    {
        let _fs = MemRoot::new();

        let db = Database::open_memory_rw()?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let rows = db.query_params(
            "SELECT json(?1)",
            &[OwnedVal::blob(b"{\"bound\": [1, 2, 3]}")],
        )?;
        assert_eq!(rows.rows.len() as u64, 1);
        let Some(cell) = rows.cell(0, 0) else {
            assert!(false);
            return Ok(());
        };
        match cell.clone() {
            OwnedVal::Text(b) => {
                assert_eq!(&*str_from_utf8(&b)?, "{\"bound\":[1,2,3]}");
            }
            _ => {
                assert!(false);
            }
        }
        assert!(matches!(
            drop_script("SELECT json(X'')"),
            Err(Error::Sql(..))
        ));
        let trailing = "SELECT json(CAST('{\"name\": \"x\"} extra' AS BLOB))";
        assert!(matches!(drop_script(trailing), Err(Error::Sql(..))));
        Ok(())
    }
}

/// Additional SQL drop-in regression scripts.
pub static DROPIN_EXTRA: std::sync::LazyLock<[(Str, Str, Str); 10]> = std::sync::LazyLock::new(
    || {
        [
            (
                Str::lit("dropin zeroblob and unhex"),
                Str::lit(
                    "SELECT hex(zeroblob(3)), length(zeroblob(4)), hex(zeroblob(0)), length(zeroblob(-1)), length(zeroblob(NULL)), quote(zeroblob(2)), hex(unhex('4142')), unhex('4'), unhex('4g'), quote(unhex('')), unhex(NULL), unhex('61', '2')",
                ),
                Str::lit("000000\t4\t\t0\t0\tX'0000'\t4142\t\t\tX''\t\ta\n"),
            ),
            (
                Str::lit("dropin extra2 0"),
                Str::lit(
                    "SELECT concat('a','b',NULL,1,1.5,x'4142'), concat('x'), concat_ws('-','a',NULL,'b',1), concat_ws(NULL,'a','b'), concat_ws('-',NULL), concat_ws('-', 'a'), concat_ws('', 'a','b'), quote(concat_ws('-',NULL,NULL))",
                ),
                Str::lit("ab11.5AB\tx\ta-b-1\t\t\ta\tab\t''\n"),
            ),
            (
                Str::lit("dropin extra2 1"),
                Str::lit(
                    "SELECT min(1,2,3), max(1,2,3), min(1,NULL), max(NULL,1), min('a',1), max('a',1), min('b','a','c'), max('b','a','c'), min('A','a'), max('A','a'), min(NULL), max(NULL), min(1)",
                ),
                Str::lit("1\t3\t\t\t1\ta\ta\tc\tA\ta\t\t\t1\n"),
            ),
            (
                Str::lit("dropin extra2 2"),
                Str::lit(
                    "SELECT format('%d %s %f', 3, 'x', 1.5), format('%.0f %.5f', 2.5, 1), format('%08.3d', -7), format('%+08.2f', 3.5), format('%-08d', 7), format('%#x %#o', 15, 9), format('%*.*f', 8, 2, 3.14159), format('%.*s', 2, 'abcdef')",
                ),
                Str::lit(
                    "3 x 1.500000\t3 1.00000\t-0000007\t+0003.50\t00000007\t0xf 011\t    3.14\tab\n",
                ),
            ),
            (
                Str::lit("dropin extra2 3"),
                Str::lit(
                    "SELECT format('%e %E %g %G', 0.0, 0.0, 0.0, 0.0), format('%e %g', 1e-5, 1e-5), format('%g %g %g', 1e-4, 1e6, 1e5), format('%#g %#.3g', 1.0, 1.5), format('%f', 1e20), format('%d', 9223372036854775807), format('%x', -1), format('%o', -1), format('%u', -1)",
                ),
                Str::lit(
                    "0.000000e+00 0.000000E+00 0 0\t1.000000e-05 1e-05\t0.0001 1e+06 100000\t1.00000 1.50\t100000000000000000000.000000\t9223372036854775807\tffffffffffffffff\t1777777777777777777777\t18446744073709551615\n",
                ),
            ),
            (
                Str::lit("dropin extra2 4"),
                Str::lit(
                    "SELECT date('2024-01-01','auto'), datetime(1704067200,'auto'), datetime(2440587.5,'auto'), date(1704067200,'auto'), unixepoch('2024-01-01','auto'), unixepoch(2440587.5,'auto'), date('2024-01-01','unixepoch')",
                ),
                Str::lit(
                    "2024-01-01\t2024-01-01 00:00:00\t1970-01-01 00:00:00\t2024-01-01\t1704067200\t0\t\n",
                ),
            ),
            (
                Str::lit("dropin extra2 5"),
                Str::lit(
                    "SELECT timediff('2024-01-31','2024-02-29'), timediff('2024-02-29','2024-03-31'), timediff('2023-01-31','2023-02-28'), timediff('2023-02-28','2023-03-31'), timediff('2024-01-01 23:59:59.999','2024-01-02 00:00:00.001'), timediff('2000-01-01','1999-01-01')",
                ),
                Str::lit(
                    "-0000-00-29 00:00:00.000\t-0000-01-02 00:00:00.000\t-0000-00-28 00:00:00.000\t-0000-01-03 00:00:00.000\t-0000-00-00 00:00:00.002\t+0001-00-00 00:00:00.000\n",
                ),
            ),
            (
                Str::lit("dropin extra2 6"),
                Str::lit(
                    "CREATE TABLE sd(id INT, ts TEXT DEFAULT (CURRENT_TIMESTAMP), n INT DEFAULT 3); INSERT INTO sd(id) VALUES(1); SELECT typeof(ts), length(ts), n FROM sd;",
                ),
                Str::lit("text\t19\t3\n"),
            ),
            (
                Str::lit("dropin extra2 7"),
                Str::lit(
                    "SELECT json_type('{\"a\":1}','$'), json_valid('{\"a\":1}',4), json_valid(x'7b7d',1), json_quote(-0.0), json_quote(0.0), json_quote(1e300)",
                ),
                Str::lit("object\t0\t1\t0.0\t0.0\t1.0e+300\n"),
            ),
            (
                Str::lit("dropin extra2 8"),
                Str::lit(
                    "SELECT json_array_length('[]'), json_extract('{\"a\":1}','$'), json_set('1','$',2), quote(json_set('1','$.a',2)), json_insert('{}','$.a',1), json_replace('{}','$.a',1), quote(json_replace('{}','$.a',1))",
                ),
                Str::lit("0\t{\"a\":1}\t2\t'1'\t{\"a\":1}\t{}\t'{}'\n"),
            ),
        ]
    },
);

#[test]
fn dropin_extra_scripts_match_sqlite_output() -> TestResult {
    check_dropin(&(*DROPIN_EXTRA))?;
    Ok(())
}

#[test]
fn dropin_audit_a1_without_rowid_last_rowid() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE r(id INTEGER PRIMARY KEY, v); INSERT INTO r(v) VALUES('a'); CREATE TABLE w(k TEXT PRIMARY KEY, v) WITHOUT ROWID; INSERT INTO w VALUES('k','z'); SELECT changes(), total_changes(), last_insert_rowid();",
        )?;
        assert_eq!(&*got, "1\t2\t1\n");
        Ok(())
    }
}

pub fn dropin_finish(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still_live) => {
            release_statement(still_live);
            Err(Error::Usage)
        }
    }
}

pub fn dropin_finish_quiet(st: Statement, db: &mut Database) {
    match Statement::finish(st, db) {
        StatementEnd::Closed => {}
        StatementEnd::Failed(_) => {}
        StatementEnd::WrongOwner(still_live) => release_statement(still_live),
    }
}

pub fn dropin_cell_int(value: &OwnedVal) -> Result<i64, Error> {
    if let OwnedVal::Int(n) = value {
        return Ok(*n);
    }
    Err(Error::Corrupt)
}

pub fn dropin_integer(st: &Statement, col: u32) -> Result<i64, Error> {
    dropin_cell_int(st.column(col)?)
}

#[test]
fn dropin_audit_a2_prepared_dml_counters_publish_on_completion() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v)")?;
        let _ = db.exec("INSERT INTO t(v) VALUES('a')")?;
        let mut st = db.prepare("INSERT INTO t(v) VALUES('b'),('c') RETURNING v")?;
        let run = 'try_2: {
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            assert!(
                Database::changes(db) == 1
                    && Database::total_changes(db) == 1
                    && Database::last_insert_rowid(db) == 1
            );
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Row
            );
            assert!(Database::changes(db) == 1 && Database::total_changes(db) == 1);
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) == StepResult::Done
            );
            assert!(
                Database::changes(db) == 2
                    && Database::total_changes(db) == 3
                    && Database::last_insert_rowid(db) == 3
            );
            Ok(())
        };
        if let Err(e) = run {
            dropin_finish_quiet(st, db);
            return Err(e.into());
        }
        dropin_finish(st, db)?;
        let mut bad = db.prepare("INSERT INTO t(id, v) VALUES(1, 'dup')")?;
        assert!(matches!(bad.step(db), Err(Error::Constraint)));
        assert!(
            Database::changes(db) == 0
                && Database::total_changes(db) == 3
                && Database::last_insert_rowid(db) == 3
        );
        dropin_finish_quiet(bad, db);
        Ok(())
    }
}

#[test]
fn dropin_audit_a3_or_fail_and_raise_fail_preserve_prefix_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT UNIQUE)")?;
        let _ = db.exec("INSERT INTO t(v) VALUES('a')")?;
        let failed = db.exec("INSERT OR FAIL INTO t(v) VALUES('b'),('a'),('c')");
        assert!(matches!(failed, Err(Error::Constraint)));
        let rows =
            db.query("SELECT changes(), total_changes(), last_insert_rowid(), count(*) FROM t")?;
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Int(a) if *a == 1));
        assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Int(b) if *b == 2));
        assert!(matches!(&rows.rows[0].vals[2], OwnedVal::Int(c) if *c == 2));
        assert!(matches!(&rows.rows[0].vals[3], OwnedVal::Int(d) if *d == 2));
        let aborted = db.exec("INSERT INTO t(v) VALUES('d'),('a'),('e')");
        assert!(matches!(aborted, Err(Error::Constraint)));
        assert!(Database::changes(db) == 0 && Database::total_changes(db) == 2);
        assert_eq!(connection_count(db)?, 2);
        let _ = db.exec("CREATE TABLE tr(id INTEGER PRIMARY KEY, v); CREATE TRIGGER tx BEFORE INSERT ON tr WHEN new.v='bad' BEGIN SELECT RAISE(FAIL,'no'); END; INSERT INTO tr(id,v) VALUES(1,'x')")?;
        let raised = db.exec("INSERT OR FAIL INTO tr(id,v) VALUES(2,'y'),(3,'bad'),(4,'z')");
        assert!(matches!(raised, Err(Error::Constraint)));
        let out =
            db.query("SELECT changes(), total_changes(), last_insert_rowid(), count(*) FROM tr")?;
        assert!(matches!(&out.rows[0].vals[0], OwnedVal::Int(a) if *a == 1));
        assert!(matches!(&out.rows[0].vals[1], OwnedVal::Int(b) if *b == 4));
        assert!(matches!(&out.rows[0].vals[2], OwnedVal::Int(c) if *c == 2));
        assert!(matches!(&out.rows[0].vals[3], OwnedVal::Int(d) if *d == 2));
        Ok(())
    }
}

pub fn connection_count(db: &mut Database) -> Result<i64, Error> {
    let rows = db.query("SELECT count(*) FROM t")?;
    let OwnedVal::Int(n) = &rows.rows[0].vals[0] else {
        return Err(Error::Corrupt);
    };
    Ok(*n)
}

#[test]
fn dropin_audit_a4_trigger_statements_local_changes_and_restore() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v); CREATE TABLE log(k, c, tc, l); CREATE TRIGGER tr AFTER INSERT ON t BEGIN INSERT INTO log VALUES('a', changes(), total_changes(), last_insert_rowid()); INSERT INTO log VALUES('b', changes(), total_changes(), last_insert_rowid()); END; INSERT INTO t(id, v) VALUES(5,'x'); SELECT 'post', changes(), total_changes(), last_insert_rowid(); SELECT k, c, tc, l FROM log;",
        )?;
        assert_eq!(&*got, "post\t1\t3\t5\na\t0\t0\t5\nb\t1\t1\t1\n");
        Ok(())
    }
}

#[test]
fn dropin_audit_a5_live_counters_in_dml_returning_and_triggers() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v); INSERT INTO t(v) VALUES('a'); SELECT 'pre', changes(), total_changes(), last_insert_rowid(); INSERT INTO t(v) VALUES('b') RETURNING 'ret', id, changes(), total_changes(), last_insert_rowid(); SELECT 'post', changes(), total_changes(), last_insert_rowid(); INSERT INTO t(v) VALUES('c'),('d') RETURNING 'multi', id, changes(), total_changes(), last_insert_rowid(); SELECT 'post2', changes(), total_changes(), last_insert_rowid(); SELECT 'expr', changes(), total_changes(); INSERT INTO t(v) VALUES('e'||changes()||'-'||total_changes()); SELECT 'insval', changes(), total_changes(), last_insert_rowid(); UPDATE t SET v='u'||changes()||'-'||total_changes() WHERE id=1; SELECT 'updval', changes(), total_changes(), last_insert_rowid(), v FROM t WHERE id=1; CREATE TABLE trig_t(id INTEGER PRIMARY KEY, v); CREATE TABLE trig_log(k, c, tc, l); CREATE TRIGGER tr AFTER INSERT ON trig_t BEGIN INSERT INTO trig_log VALUES('a', changes(), total_changes(), last_insert_rowid()); INSERT INTO trig_log VALUES('b', changes(), total_changes(), last_insert_rowid()); END; INSERT INTO trig_t(id, v) VALUES(5,'x'); SELECT 'trigpost', changes(), total_changes(), last_insert_rowid(); SELECT k, c, tc, l FROM trig_log;",
        )?;
        let want = "pre\t1\t1\t1\nret\t2\t1\t1\t2\npost\t1\t2\t2\nmulti\t3\t1\t2\t3\nmulti\t4\t1\t2\t4\npost2\t2\t4\t4\nexpr\t2\t4\ninsval\t1\t5\t5\nupdval\t1\t6\t5\tu1-5\ntrigpost\t1\t9\t5\na\t1\t6\t5\nb\t1\t7\t1\n";
        assert_eq!(&*got, &*want);
        Ok(())
    }
}

#[test]
fn dropin_audit_a5_prepared_and_cached_reads_see_live_state() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ =
            db.exec("CREATE TABLE t(id INTEGER PRIMARY KEY, v); INSERT INTO t(v) VALUES('a')")?;
        let mut st = db.prepare("SELECT changes(), total_changes(), last_insert_rowid(), CURRENT_TIMESTAMP FROM t WHERE id=1")?;
        let run = 'try_3: {
            let _ = match db.exec("UPDATE t SET v='b' WHERE id=1") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match dropin_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            assert_eq!(
                match dropin_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                2
            );
            assert_eq!(
                match dropin_integer(&st, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            match st.reset(db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let _ = match db.exec("INSERT INTO t(v) VALUES('c')") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) == StepResult::Row
            );
            assert_eq!(
                match dropin_integer(&st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                1
            );
            assert_eq!(
                match dropin_integer(&st, 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                3
            );
            assert_eq!(
                match dropin_integer(&st, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
                2
            );
            Ok(())
        };
        dropin_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        let first = db.query_params(
            "SELECT CURRENT_TIMESTAMP, ?1 FROM t WHERE rowid = ?1",
            &[OwnedVal::Int(1)],
        )?;
        db.set_clock_wall_ns(1704067200 * 1_000_000_000);
        let second = db.query_params(
            "SELECT CURRENT_TIMESTAMP, ?1 FROM t WHERE rowid = ?1",
            &[OwnedVal::Int(1)],
        )?;
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        let again = db.query_params(
            "SELECT CURRENT_TIMESTAMP, ?1 FROM t WHERE rowid = ?1",
            &[OwnedVal::Int(1)],
        )?;
        assert!(
            matches!(&first.rows[0].vals[0], OwnedVal::Text(a) if dropin_text_is(a, b"2024-01-02 03:04:05"))
        );
        assert!(
            matches!(&second.rows[0].vals[0], OwnedVal::Text(b) if dropin_text_is(b, b"2024-01-01 00:00:00"))
        );
        assert!(
            matches!(&again.rows[0].vals[0], OwnedVal::Text(c) if dropin_text_is(c, b"2024-01-02 03:04:05"))
        );
        Ok(())
    }
}

pub fn dropin_text_is(b: &Vec<u8>, want: &[u8]) -> bool {
    if b.len() != want.len() {
        return false;
    }
    for i in 0..want.len() as u64 {
        if b[i as usize] != want[i as usize] {
            return false;
        }
    }
    true
}

#[test]
fn dropin_audit_b7_b8_json_depth_budget_hex_and_arrow_real() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "SELECT quote(json('0xffffffffffffffff')), quote(json('0x10000000000000000')), quote(json('-0x10000000000000000')), quote(json_valid('\"\\''\"',1)), quote(json_valid('\"\\''\"',2)), quote(json_valid('/*x',2)), quote(json_extract('[1,2]','$[99999999999999999999999]')), json_set('[1,2]','$[99999999999999999999999]',9), quote(json_extract('{\"a\":1}','$[#-99999999999999999999]')); SELECT quote('[10,20,30]' -> 1.5), quote('{\"1.5\":\"x\"}' -> 1.5), quote('{\"1.5\":\"x\"}' ->> 1.5), quote('{\"1.5\":\"x\"}' -> '1.5');",
        )?;
        assert_eq!(
            &*got,
            "'18446744073709551615'\t'9.0e999'\t'-9.0e999'\t0\t1\t0\tNULL\t[1,2]\tNULL\nNULL\t'\"x\"'\t'x'\t'\"x\"'\n"
        );
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(db.query("SELECT json('/*x')"), Err(Error::Sql(_))));
        let mut path = Bytes::new();
        path.extend_from_slice("$".as_bytes());
        for _ in 0u64..257 {
            path.extend_from_slice(".a".as_bytes());
        }
        let mut sql = Bytes::new();
        sql.extend_from_slice("SELECT json_extract('{a:1}', '".as_bytes());
        sql.extend_from_slice(&path);
        sql.extend_from_slice("')".as_bytes());
        assert!(matches!(
            db.query(&bytes_to_str(&sql).unwrap_or_default()),
            Err(_)
        ));
        assert!(matches!(
            db.query("SELECT json_extract('{\"a\":1}', '$.\"\\u12\"')"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}

#[test]
fn dropin_audit_c11_alter_current_default_empty_vs_nonempty() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        let _ = db.exec("CREATE TABLE e(a); ALTER TABLE e ADD x TEXT DEFAULT CURRENT_TIME; INSERT INTO e(a) VALUES('q')")?;
        let rows = db.query("SELECT typeof(x), length(x), x FROM e")?;
        assert!(matches!(&rows.rows[0].vals[0], OwnedVal::Text(a) if dropin_text_is(a, b"text")));
        assert!(matches!(&rows.rows[0].vals[1], OwnedVal::Int(b) if *b == 8));
        assert!(
            matches!(&rows.rows[0].vals[2], OwnedVal::Text(c) if dropin_text_is(c, b"03:04:05"))
        );
        let _ = db.exec("CREATE TABLE ne(a); INSERT INTO ne VALUES(1)")?;
        assert!(matches!(
            db.exec("ALTER TABLE ne ADD y DEFAULT CURRENT_DATE"),
            Err(_)
        ));
        assert_eq!(connection_count_ne(db)?, 1);
        Ok(())
    }
}

pub fn connection_count_ne(db: &mut Database) -> Result<i64, Error> {
    let rows = db.query("SELECT count(*) FROM ne")?;
    let OwnedVal::Int(n) = &rows.rows[0].vals[0] else {
        return Err(Error::Corrupt);
    };
    Ok(*n)
}

#[test]
fn dropin_audit_c12_date_bounds_and_negative_years() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "SELECT date(0), datetime(0), date('0000-01-01','-1 year'), date('0000-01-01','+1 year'), quote(date('2024-01-01','+1e20 days')), quote(date('2024-01-01','+200000000000 years')), date('2024-01-01','+1000000 days'); SELECT quote(julianday('5373484.5')), quote(julianday('5373484')), quote(julianday('0000-01-01'));",
        )?;
        assert_eq!(
            &*got,
            "-4713-11-24\t-4713-11-24 12:00:00\t-0001-01-01\t0001-01-01\tNULL\tNULL\t4761-11-28\nNULL\t5373484.0\t1721059.5\n"
        );
        Ok(())
    }
}

#[test]
fn dropin_audit_c13_clock_zone_defaults_and_zero_arg_date_funcs() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(1704164645 * 1_000_000_000);
        db.set_zone_offset_s(3600);
        let rows = db.query("SELECT CURRENT_DATE, CURRENT_TIME, CURRENT_TIMESTAMP, date('now'), datetime('now'), date(), time(), datetime(), julianday(), unixepoch(), datetime(1704067200,'unixepoch','localtime'), datetime('2024-01-01 00:00:00','utc')")?;
        let v = &rows.rows[0].vals;
        assert!(matches!(&v[0], OwnedVal::Text(a) if dropin_text_is(a, b"2024-01-02")));
        assert!(matches!(&v[1], OwnedVal::Text(b) if dropin_text_is(b, b"03:04:05")));
        assert!(matches!(&v[2], OwnedVal::Text(c) if dropin_text_is(c, b"2024-01-02 03:04:05")));
        assert!(matches!(&v[3], OwnedVal::Text(d) if dropin_text_is(d, b"2024-01-02")));
        assert!(matches!(&v[4], OwnedVal::Text(e) if dropin_text_is(e, b"2024-01-02 03:04:05")));
        assert!(matches!(&v[5], OwnedVal::Text(f) if dropin_text_is(f, b"2024-01-02")));
        assert!(matches!(&v[6], OwnedVal::Text(g) if dropin_text_is(g, b"03:04:05")));
        assert!(matches!(&v[7], OwnedVal::Text(h) if dropin_text_is(h, b"2024-01-02 03:04:05")));
        match &v[8] {
            OwnedVal::Real(j) => {
                assert!(*j > 0.0);
            }
            _ => return Err(Error::Corrupt.into()),
        }
        assert!(matches!(&v[9], OwnedVal::Int(k) if *k == 1704164645));
        assert!(matches!(&v[10], OwnedVal::Text(l) if dropin_text_is(l, b"2024-01-01 01:00:00")));
        assert!(matches!(&v[11], OwnedVal::Text(m) if dropin_text_is(m, b"2023-12-31 23:00:00")));
        let _ = db.exec("CREATE TABLE d(a DEFAULT CURRENT_DATE, b DEFAULT CURRENT_TIME, c DEFAULT CURRENT_TIMESTAMP); INSERT INTO d(rowid) VALUES(1)")?;
        let got = db.query("SELECT a, b, c FROM d")?;
        assert!(
            matches!(&got.rows[0].vals[0], OwnedVal::Text(a) if dropin_text_is(a, b"2024-01-02"))
        );
        assert!(
            matches!(&got.rows[0].vals[1], OwnedVal::Text(b) if dropin_text_is(b, b"03:04:05"))
        );
        assert!(
            matches!(&got.rows[0].vals[2], OwnedVal::Text(c) if dropin_text_is(c, b"2024-01-02 03:04:05"))
        );
        Ok(())
    }
}

#[test]
fn empty_blob_substrings_and_two_argument_logarithms_match_sqlite_3_55() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql("SELECT quote(substr(x'', 1)), log(0.5, 8), quote(log(2, '8x'))")?,
            "X''\t-3.0\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn printf_counts_radix_prefixes_in_the_width_and_uses_the_last_sign_flag() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql("SELECT printf('%#05x|%#05X|%#05o|%#-08x|%#05x',1,15,1,15,0)")?,
            "0x001|0X00F|00001|0x00000f|00000\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT printf('%#05.5x|%#05.6o|%#05.2X|%#05.0o|%-05.2d|%-05.2f',1,1,1,0,1,1)"
            )?,
            "0x00001|0000001|0X001|00000|00001|1.00 \n"
        );
        assert_eq!(
            &*drop_sql("SELECT printf('%+ d|% +i|%+ u|%+ 05d|% +05.2i|%05.2d',5,5,5,5,-5,3)")?,
            " 5|+5|5| 0005|-0005|00003\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT format('%+ .0f|% +.0e|%+ .3g|%#.0e|%#.0f|%#.0f|%#+.0f',1,1,1,1,1,-0.1,-0.1)"
            )?,
            " 1|+1e+00| 1|1.e+00|1.|0.|-0.\n"
        );
        Ok(())
    }
}

#[test]
fn printf_separates_significant_digits_from_fractional_padding() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql("SELECT format('%.20f|%.20e|%#.20g|%.20g',1.5,1.1,1.5,1.2345678901234567)")?,
            "1.50000000000000000000|1.10000000000000000000e+00|1.5000000000000000000|1.234567890123457\n"
        );
        assert_eq!(
            &*drop_sql("SELECT printf('%#.2f|%.2e|%.2g|%.2f',-0.0001,9.999,99.99,1.005)")?,
            "0.00|1.00e+01|1e+02|1.00\n"
        );
        assert_eq!(
            &*drop_sql("SELECT printf('%0e|%0g',1e999,-1e999), length(printf('%0f',1e999))")?,
            "9.000000e+999|-9e+999\t1007\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT length(printf('%.1000f',1.5)), printf('%!.17g',49.47), printf('%.20f',1e-20)"
            )?,
            "1002\t49.47\t0.00000000000000000001\n"
        );
        Ok(())
    }
}

#[test]
fn dropin_audit_d14_printf_bounds_and_specials() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "SELECT printf('%.0e %.1e %.0f', 1.5, 1.5, 2.5), printf('%*.*f', 8, 2, 3.14159), printf('%f %e %g', 1e999, -1e999, 1e999);",
        )?;
        assert_eq!(&*got, "2e+00 1.5e+00 3\t    3.14\tInf -Inf Inf\n");
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.exec("SELECT printf('%*d', -9223372036854775808, 1)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.exec("SELECT printf('%.*f', 67108864, 1.0)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.exec("SELECT printf('%.*f', 67108865, 1.0)"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            db.exec("SELECT printf('%9999999999d', 1)"),
            Err(Error::ResourceLimit)
        ));
        let mut buf = Bytes::new();
        let e4 = FloatFormat {
            conv: b'e',
            precision: MAX_BUFFERED_RECORD - 5,
            alt: false,
            alt2: false,
        };
        assert!(matches!(
            render_float(e4, 1.0, &mut buf),
            Err(Error::ResourceLimit)
        ));
        let e5 = FloatFormat {
            conv: b'e',
            precision: MAX_BUFFERED_RECORD - 6,
            alt: false,
            alt2: false,
        };
        assert!(matches!(
            render_float(e5, 1.0e100, &mut buf),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            render_float(e5, 1.0e-100, &mut buf),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(buf.len() as u64, 0);
        // Non-empty output buffers count toward MAX_BUFFERED_RECORD (e5 + 1.0 is exact cap).
        buf.push(b'x');
        assert!(matches!(
            render_float(e5, 1.0, &mut buf),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(buf.len() as u64, 1);
        Ok(())
    }
}

#[test]
fn dropin_audit_d15_quote_replace_concat_output_bounds() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.exec("SELECT quote(zeroblob(33554433))"),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn dropin_audit_d16_substr_extreme_bounds() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "SELECT substr('abcdef',3,-1), substr('abcdef',6,-2), substr('abcdef',-2,-2), substr('abcdef',-1,-3), quote(substr('abcdef',0,-2)), substr('abcdef',2,-9223372036854775808), quote(substr('abcdef',9223372036854775807,-9223372036854775808));",
        )?;
        assert_eq!(&*got, "b\tde\tcd\tcde\t''\ta\t'abcdef'\n");
        Ok(())
    }
}

#[test]
fn dropin_audit_d17_arities_and_utf_8_glob_brackets() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(db.exec("SELECT soundex('a','b')"), Err(_)));
        assert!(matches!(db.exec("SELECT like('x')"), Err(_)));
        assert!(matches!(db.exec("SELECT glob('x')"), Err(_)));
        let got = drop_script(
            "SELECT glob('[^a]','é'), glob('[é]','é'), glob('[α-ω]','β'), glob('[α-ω]','a'), glob('[]a]',']'), glob('[]a]','a'), glob('[]a]','b'), soundex('Robert'), like('a%','abc');",
        )?;
        assert_eq!(&*got, "1\t1\t1\t0\t1\t1\t0\tR163\t1\n");
        Ok(())
    }
}

#[test]
fn dropin_audit_b9_d17_json_path_escapes_and_glob_step_budget() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        assert!(matches!(
            db.query("SELECT json_extract('{\"a\":1}', '$.\"\\x4\"')"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.exec("SELECT glob(printf('%50001s', ''), 'x')"),
            Err(Error::ResourceLimit)
        ));
        let got = drop_script(
            "SELECT glob('a%c', 'abbbc'), glob('a*c', 'ac'), glob('*', ''), glob('', '');",
        )?;
        assert_eq!(&*got, "0\t1\t1\t1\n");
        Ok(())
    }
}

#[test]
fn dropin_p2_zero_row_and_multi_row_trigger_changes() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v); CREATE TABLE log(k, c); CREATE TRIGGER tr AFTER INSERT ON t BEGIN DELETE FROM t WHERE id=999; INSERT INTO log VALUES('after-del', changes()); END; INSERT INTO t VALUES(1,'a'); SELECT * FROM log; CREATE TABLE m(id INTEGER PRIMARY KEY, v); DROP TRIGGER tr; CREATE TRIGGER trm AFTER INSERT ON m BEGIN UPDATE m SET v=v||'x' WHERE id>0; INSERT INTO log VALUES('after-upd', changes()); END; INSERT INTO m VALUES(1,'a'),(2,'b'); SELECT * FROM log; SELECT id, v FROM m ORDER BY id;",
        )?;
        assert_eq!(
            &*got,
            "after-del\t0\nafter-del\t0\nafter-upd\t1\nafter-upd\t2\n1\taxx\n2\tbx\n"
        );
        Ok(())
    }
}

#[test]
fn dropin_p2_multi_tuple_insert_sees_updated_last_rowid() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v); INSERT INTO t VALUES(1, 'a'), (last_insert_rowid() + 1, 'b'); SELECT id, v, changes(), total_changes(), last_insert_rowid() FROM t ORDER BY id;",
        )?;
        assert_eq!(&*got, "1\ta\t2\t2\t2\n2\tb\t2\t2\t2\n");
        Ok(())
    }
}

#[test]
fn dropin_p2_execute_one_ddl_outcome_carries_counters() -> TestResult {
    {
        let _fs = MemRoot::new();

        let s = write_session("/db", "")?;
        let mut s_scope = Scoped::new(s, close_session);
        let s = &mut *s_scope;
        let mut out = Output::memory();
        let _ = execute_one(
            s,
            "CREATE TABLE t(id INTEGER PRIMARY KEY, v)",
            false,
            &mut out,
        )?;
        let ins = execute_one(s, "INSERT INTO t(v) VALUES('a')", false, &mut out)?;
        let ddl = execute_one(s, "CREATE TABLE u(x)", false, &mut out)?;
        let ctl = execute_one(s, "BEGIN", false, &mut out)?;
        assert!(ins.changes == 1 && ins.total_changes == 1 && ins.last_insert_rowid == 1);
        assert!(ddl.changes == 1 && ddl.total_changes == 1 && ddl.last_insert_rowid == 1);
        assert!(ctl.changes == 1 && ctl.total_changes == 1 && ctl.last_insert_rowid == 1);
        let _ = execute_one(s, "ROLLBACK", false, &mut out)?;
        Ok(())
    }
}

#[test]
fn dropin_p2_clock_override_epoch_zero() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(0);
        let rows =
            db.query("SELECT CURRENT_TIMESTAMP, CURRENT_DATE, CURRENT_TIME, date(), datetime()")?;
        let v = &rows.rows[0].vals;
        assert!(matches!(&v[0], OwnedVal::Text(a) if dropin_text_is(a, b"1970-01-01 00:00:00")));
        assert!(matches!(&v[1], OwnedVal::Text(b) if dropin_text_is(b, b"1970-01-01")));
        assert!(matches!(&v[2], OwnedVal::Text(c) if dropin_text_is(c, b"00:00:00")));
        assert!(matches!(&v[3], OwnedVal::Text(d) if dropin_text_is(d, b"1970-01-01")));
        assert!(matches!(&v[4], OwnedVal::Text(e) if dropin_text_is(e, b"1970-01-01 00:00:00")));
        let _ = db.exec("CREATE TABLE d(a DEFAULT CURRENT_DATE, b DEFAULT CURRENT_TIMESTAMP); INSERT INTO d(rowid) VALUES(1)")?;
        let got = db.query("SELECT a, b FROM d")?;
        assert!(
            matches!(&got.rows[0].vals[0], OwnedVal::Text(f) if dropin_text_is(f, b"1970-01-01"))
        );
        assert!(
            matches!(&got.rows[0].vals[1], OwnedVal::Text(g) if dropin_text_is(g, b"1970-01-01 00:00:00"))
        );
        Ok(())
    }
}

#[test]
fn dropin_p2_per_unit_datetime_modifier_limit() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_script(
            "SELECT date('2024-01-01', '+31536000 seconds'), date('2024-01-01', '+8760 hours'), quote(date('2024-01-01', '+1e20 seconds')), quote(date('2024-01-01', '+100000 years'));",
        )?;
        assert_eq!(&*got, "2024-12-31\t2024-12-31\tNULL\tNULL\n");
        Ok(())
    }
}

#[test]
fn dropin_p3_cascade_changes_isolation_and_json_arena_budget() -> TestResult {
    {
        let _fs = MemRoot::new();

        let cascade = drop_script(
            "PRAGMA foreign_keys=ON; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES p(id) ON DELETE CASCADE); CREATE TABLE log(k, ch, tc); INSERT INTO p VALUES(1); INSERT INTO c VALUES(10,1),(11,1),(12,1); CREATE TRIGGER pdel AFTER DELETE ON p BEGIN INSERT INTO log VALUES('after-del', changes(), total_changes()); END; DELETE FROM p WHERE id=1; SELECT k, ch, tc FROM log; SELECT 'post', changes(), total_changes();",
        )?;
        assert_eq!(&*cascade, "after-del\t3\t7\npost\t1\t9\n");
        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mut rep = Bytes::new();
        rep.extend_from_slice("SELECT json_replace('0'".as_bytes());
        for _ in 0u64..3 {
            rep.extend_from_slice(", '".as_bytes());
            rep.push(36);
            rep.extend_from_slice("', printf('%23000000s', 'x')".as_bytes());
        }
        rep.extend_from_slice(")".as_bytes());
        assert!(matches!(
            db.exec(&bytes_to_str(&rep).unwrap_or_default()),
            Err(Error::ResourceLimit)
        ));
        let mut ins = Bytes::new();
        ins.extend_from_slice("SELECT json_insert('[0]'".as_bytes());
        for _ in 0u64..3 {
            ins.extend_from_slice(", '".as_bytes());
            ins.push(36);
            ins.extend_from_slice("[0]', printf('%23000000s', 'x')".as_bytes());
        }
        ins.extend_from_slice(")".as_bytes());
        assert!(matches!(
            db.exec(&bytes_to_str(&ins).unwrap_or_default()),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn dropin_multi_way_comma_join_pushdown_and_greedy_reordering() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::new();
        for t in 1..=10u64 {
            ddl.push_str(&Str::from(format!(
                "CREATE TABLE t{t}(a{t} INTEGER, b{t} INTEGER, x{t} TEXT);"
            )));
            for r in 0..10u64 {
                let b: u64 = (r + t) % 10;
                ddl.push_str(&Str::from(format!(
                    "INSERT INTO t{t} VALUES({r},{b},'t{t}-{r}');"
                )));
            }
        }
        let _ = drop_script(&ddl)?;
        // 7-way chain (10^7 unfiltered cross product) in scrambled FROM order.
        let q7 = "SELECT x1, x3, x7 FROM t7, t5, t2, t6, t1, t4, t3 WHERE b1=a2 AND b2=a3 AND b3=a4 AND b4=a5 AND b5=a6 AND b6=a7 AND a4=5";
        assert_eq!(&*drop_script(q7)?, "t1-9\tt3-2\tt7-0\n");
        // 10-way chain (10^10 unfiltered cross product) with single-table IN and constant equality.
        let q10 = "SELECT x1, x10 FROM t10, t2, t8, t4, t6, t1, t9, t3, t7, t5 WHERE b1=a2 AND b2=a3 AND b3=a4 AND b4=a5 AND b5=a6 AND b6=a7 AND b7=a8 AND b8=a9 AND b9=a10 AND a10 IN (9, 99) AND a1=a1";
        assert_eq!(&*drop_script(q10)?, "t1-4\tt10-9\n");
        // Contradictory filter on a late table short-circuits immediately.
        let q0 = "SELECT count(*) FROM t1, t2, t3, t4, t5, t6, t7, t8, t9, t10 WHERE a9 = 999999";
        assert_eq!(&*drop_script(q0)?, "0\n");
        // ORDER BY preserved across reordered inner join with IN predicate.
        let qo = "SELECT a1, a2, a3 FROM t3, t1, t2 WHERE a1=a2 AND a2=a3 AND a3 IN (7, 2, 5) ORDER BY a1 DESC";
        assert_eq!(&*drop_script(qo)?, "7\t7\t7\n5\t5\t5\n2\t2\t2\n");
        // CTE-only multi-way comma join (no streaming outer cursor).
        let qc = "WITH c1(k) AS (VALUES(1),(2),(3)), c2(k) AS (VALUES(2),(3),(4)), c3(k) AS (VALUES(3)) SELECT c1.k, c2.k, c3.k FROM c1, c2, c3 WHERE c1.k=c2.k AND c2.k=c3.k";
        assert_eq!(&*drop_script(qc)?, "3\t3\t3\n");
        Ok(())
    }
}

#[test]
fn dropin_join_pushdown_preserves_left_join_3vl_self_join_affinity_and_nocase() -> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit(
            "CREATE TABLE l(id INTEGER, k INTEGER); INSERT INTO l VALUES(1,10),(2,20),(3,NULL);",
        );
        ddl.push_str("CREATE TABLE r(k INTEGER, v INTEGER); INSERT INTO r VALUES(10,5),(20,6);");
        ddl.push_str(
            "CREATE TABLE s(k INTEGER, tag TEXT); INSERT INTO s VALUES(10,'ok'),(20,'ok');",
        );
        ddl.push_str("CREATE TABLE mix_i(id INTEGER, k INTEGER); INSERT INTO mix_i VALUES(1,1),(2,2),(3,10);");
        ddl.push_str("CREATE TABLE mix_t(id INTEGER, k TEXT); INSERT INTO mix_t VALUES(1,'1'),(2,'01'),(3,'10'),(4,'x');");
        ddl.push_str(
            "CREATE TABLE nc1(id INTEGER, k TEXT); INSERT INTO nc1 VALUES(1,'Aa'),(2,'bb');",
        );
        ddl.push_str("CREATE TABLE nc2(id INTEGER, k TEXT COLLATE NOCASE); INSERT INTO nc2 VALUES(1,'aa'),(2,'AA'),(3,'cc');");
        let _ = drop_script(&ddl)?;
        // Anti-join and WHERE equality on LEFT JOIN right side (must run post-padding).
        assert_eq!(
            &*drop_script(
                "SELECT l.id, r.v FROM l LEFT JOIN r ON l.k=r.k WHERE r.v IS NULL ORDER BY l.id"
            )?,
            "3\t\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT l.id, r.v FROM l LEFT JOIN r ON l.k=r.k WHERE r.v = 5 ORDER BY l.id"
            )?,
            "1\t5\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT l.id, r.v FROM l LEFT JOIN r ON l.k=r.k JOIN s ON s.k=l.k WHERE r.v = 5 ORDER BY l.id"
            )?,
            "1\t5\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT l.id, r.v FROM l LEFT JOIN r ON l.k=r.k LEFT JOIN s ON s.k=r.k WHERE r.v IS NULL ORDER BY l.id"
            )?,
            "3\t\n"
        );
        // Comma join before LEFT JOIN uses WHERE equi-join while preserving LEFT JOIN semantics.
        assert_eq!(
            &*drop_script(
                "SELECT l.id, s.tag, r.v FROM l, s LEFT JOIN r ON r.k=l.k WHERE l.k=s.k AND r.v=5 ORDER BY l.id"
            )?,
            "1\tok\t5\n"
        );
        // Self-join via comma join.
        assert_eq!(
            &*drop_script("SELECT a.id, b.k FROM l a, l b WHERE a.k=b.k AND b.id=2 ORDER BY a.id")?,
            "2\t20\n"
        );
        // Mixed TEXT/INTEGER affinity and COLLATE NOCASE in WHERE.
        assert_eq!(
            &*drop_script(
                "SELECT mix_i.id, mix_t.id FROM mix_i, mix_t WHERE mix_i.k=mix_t.k ORDER BY mix_i.id, mix_t.id"
            )?,
            "1\t1\n1\t2\n3\t3\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT nc1.id, nc2.id FROM nc1, nc2 WHERE nc1.k=nc2.k ORDER BY nc1.id, nc2.id"
            )?,
            ""
        );
        assert_eq!(
            &*drop_script(
                "SELECT nc1.id, nc2.id FROM nc1, nc2 WHERE nc2.k=nc1.k ORDER BY nc1.id, nc2.id"
            )?,
            "1\t1\n1\t2\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT nc1.id, nc2.id FROM nc1, nc2 WHERE nc1.k=nc2.k COLLATE NOCASE ORDER BY nc1.id, nc2.id"
            )?,
            "1\t1\n1\t2\n"
        );
        // Reordered inner join still preserves LHS collation precedence (nc1 is BINARY).
        assert_eq!(
            &*drop_script(
                "SELECT nc1.id, nc2.id FROM (SELECT id, k FROM nc1) AS nc1, (SELECT id, k FROM nc2) AS nc2 WHERE nc1.k=nc2.k AND nc2.id=1"
            )?,
            ""
        );
        Ok(())
    }
}

#[test]
fn dropin_join_pushdown_preserves_fallible_errors_nondeterminism_rtrim_and_without_rowid()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut ddl = Str::lit("CREATE TABLE ea(k INTEGER, f INTEGER);");
        ddl.push_str("CREATE TABLE fb(k INTEGER, v INTEGER, j TEXT); INSERT INTO fb VALUES(1,-9223372036854775808,'{bad');");
        ddl.push_str("CREATE TABLE fa(k INTEGER, f INTEGER); INSERT INTO fa VALUES(1,0);");
        ddl.push_str("CREATE TABLE um(k INTEGER, f INTEGER); INSERT INTO um VALUES(2,1);");
        ddl.push_str("CREATE TABLE na(k INTEGER, f INTEGER); INSERT INTO na VALUES(1,NULL);");
        ddl.push_str(
            "CREATE TABLE rt1(id INTEGER, k TEXT); INSERT INTO rt1 VALUES(1,'a'),(2,'b ');",
        );
        ddl.push_str("CREATE TABLE rt2(id INTEGER, k TEXT COLLATE RTRIM); INSERT INTO rt2 VALUES(1,'a  '),(2,'b');");
        ddl.push_str("CREATE TABLE wr1(k INTEGER PRIMARY KEY, v TEXT) WITHOUT ROWID; INSERT INTO wr1 VALUES(1,'x'),(2,'y');");
        ddl.push_str("CREATE TABLE wr2(k INTEGER PRIMARY KEY, w TEXT) WITHOUT ROWID; INSERT INTO wr2 VALUES(2,'z');");
        let _ = drop_script(&ddl)?;
        // Empty outer, FALSE guard, and unmatched rows must not trigger fallible predicates on fb.
        assert_eq!(
            &*drop_script("SELECT ea.k FROM ea JOIN fb ON ea.k=fb.k AND ea.f AND abs(fb.v)")?,
            ""
        );
        assert_eq!(
            &*drop_script(
                "SELECT ea.k FROM ea JOIN fb ON ea.k=fb.k WHERE json_extract(fb.j, '$') = 1"
            )?,
            ""
        );
        assert_eq!(
            &*drop_script("SELECT fa.k FROM fa JOIN fb ON fa.k=fb.k AND fa.f AND abs(fb.v)")?,
            ""
        );
        assert_eq!(
            &*drop_script(
                "WITH a(k,f) AS (VALUES(1,0)), b(k,v) AS (VALUES(1,-9223372036854775808)) SELECT a.k FROM a JOIN b ON a.k=b.k AND a.f AND abs(b.v)"
            )?,
            ""
        );
        assert_eq!(
            &*drop_script("SELECT um.k FROM um JOIN fb ON um.k=fb.k AND um.f AND abs(fb.v)")?,
            ""
        );
        assert_eq!(
            &*drop_script(
                "SELECT um.k FROM um JOIN fb ON um.k=fb.k WHERE json_extract(fb.j, '$') = 1"
            )?,
            ""
        );
        // Unknown AND fallible must still raise IntegerOverflow across physical/CTE and INNER/LEFT.
        assert!(matches!(
            drop_script("SELECT na.k FROM na JOIN fb ON na.k=fb.k AND na.f AND abs(fb.v)"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            drop_script(
                "WITH a(k,f) AS (VALUES(1,NULL)), b(k,v) AS (VALUES(1,-9223372036854775808)) SELECT a.k FROM a JOIN b ON a.k=b.k AND a.f AND abs(b.v)"
            ),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            drop_script("SELECT na.k FROM na JOIN fb ON na.k=fb.k WHERE na.f AND abs(fb.v)"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            drop_script("SELECT na.k FROM na LEFT JOIN fb ON na.k=fb.k WHERE na.f AND abs(fb.v)"),
            Err(Error::IntegerOverflow)
        ));
        // Fallible ON must not be bypassed by pushing down a FALSE WHERE filter on the left table.
        assert!(matches!(
            drop_script("SELECT fa.k FROM fa LEFT JOIN fb ON fa.k=fb.k AND abs(fb.v) WHERE fa.f=9"),
            Err(Error::IntegerOverflow)
        ));
        // random() in ON/WHERE fails closed to the generic path.
        assert_eq!(
            &*drop_script_seeded(
                "SELECT fa.k FROM fa JOIN fb ON fa.k=fb.k AND random() IS NOT NULL"
            )?,
            "1\n"
        );
        assert_eq!(
            &*drop_script_seeded(
                "SELECT fa.k FROM fa, fb WHERE fa.k=fb.k AND random() IS NOT NULL"
            )?,
            "1\n"
        );
        // LEFT JOIN with WHERE equality and no ON equi-key.
        assert_eq!(
            &*drop_script("SELECT fa.k, fb.k FROM fa LEFT JOIN fb ON 1=1 WHERE fa.k=fb.k")?,
            "1\t1\n"
        );
        // COLLATE RTRIM and LHS precedence across reordered inner join.
        assert_eq!(
            &*drop_script("SELECT rt1.id, rt2.id FROM rt1, rt2 WHERE rt1.k=rt2.k")?,
            ""
        );
        assert_eq!(
            &*drop_script("SELECT rt1.id, rt2.id FROM rt1, rt2 WHERE rt2.k=rt1.k ORDER BY rt1.id")?,
            "1\t1\n2\t2\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT rt1.id, rt2.id FROM (SELECT id, k FROM rt1) AS rt1, (SELECT id, k FROM rt2) AS rt2 WHERE rt1.k=rt2.k AND rt2.id=1"
            )?,
            ""
        );
        // WITHOUT ROWID comma join and explicit rowid (Col(0)) pushdown.
        assert_eq!(
            &*drop_script("SELECT wr1.v, wr2.w FROM wr1, wr2 WHERE wr1.k=wr2.k")?,
            "y\tz\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT wr1.v, rt1.id FROM rt1, wr1 WHERE rt1.rowid=wr1.k AND rt1.rowid=2"
            )?,
            "y\t2\n"
        );
        Ok(())
    }
}

#[test]
fn nocase_leading_nul_tie_break_and_concat_embedded_nul_parity() -> TestResult {
    let samples: Vec<Vec<u8>> = vec![
        own_bytes(b""),
        own_bytes(b"\x00"),
        own_bytes(b"\x00A"),
        own_bytes(b"\x00a"),
        own_bytes(b"\x00B"),
        own_bytes(b"\x00\x00"),
        own_bytes(b"\x00\x00\x00"),
        own_bytes(b"a\x00b"),
        own_bytes(b"A\x00c"),
        own_bytes(b"a\x00"),
        own_bytes(b"\x00abcdefgh"),
        own_bytes(b"abcdefgh\x00z"),
        own_bytes(b"ABCDEFGH\x00A"),
    ];
    for i in 0..samples.len() as u64 {
        for j in 0..samples.len() as u64 {
            let a = &samples[i as usize];
            let b = &samples[j as usize];
            let ct = compare_text(a, b, Collation::NoCase);
            let cs = compare_text_slice(a, b, Collation::NoCase);
            let (pa, _) = text_prefix_be(a, Collation::NoCase);
            let (pb, _) = text_prefix_be(b, Collation::NoCase);
            let cf = compare_text_fast(a, b, Collation::NoCase, pa, pb);
            let ci = cmp_text_nocase_slow(a, b, 0);
            assert!(ct == cs);
            assert!(ct == cf);
            assert!(ct == ci);
            let mut ka = Bytes::new();
            let mut kb = Bytes::new();
            let buf_a = Buf {
                row: a,
                lits: b"",
                agg: b"",
            };
            let buf_b = Buf {
                row: b,
                lits: b"",
                agg: b"",
            };
            append_key(
                Val::Text {
                    off: 0,
                    len: a.len() as u64 as u32,
                },
                buf_a,
                Collation::NoCase,
                &mut ka,
            );
            append_key(
                Val::Text {
                    off: 0,
                    len: b.len() as u64 as u32,
                },
                buf_b,
                Collation::NoCase,
                &mut kb,
            );
            assert!(
                matches!(cmp_bytes(&ka, &kb), Ordering::Equal) == matches!(ct, Ordering::Equal)
            );
        }
    }
    {
        let _fs = MemRoot::new();

        let got_cmp = drop_sql(
            "SELECT char(0) COLLATE NOCASE = char(0,65), char(0) COLLATE NOCASE < char(0,65), char(0,65) COLLATE NOCASE = char(0,97), char(0,97) COLLATE NOCASE = char(0,66), char(0,0) COLLATE NOCASE = char(0)",
        )?;
        assert_eq!(&*got_cmp, "0\t1\t1\t1\t0\n");
        let got_dist = drop_sql(
            "SELECT count(*) FROM (SELECT DISTINCT column1 COLLATE NOCASE FROM (VALUES (char(0)), (char(0,65)), (char(0,97)), (char(0,66)), (char(0,0)), (char(0,65,66))))",
        )?;
        assert_eq!(&*got_dist, "3\n");
        let _ = drop_script(
            "CREATE TABLE nt(k TEXT COLLATE NOCASE); CREATE INDEX ix_nt ON nt(k); INSERT INTO nt VALUES (char(0)), (char(0,65)), (char(0,97)), (char(0,66)), (char(0,0)), (char(0,65,66));",
        )?;
        assert_eq!(
            &*drop_script(
                "SELECT count(DISTINCT k), (SELECT count(*) FROM nt WHERE k = char(0)), (SELECT count(*) FROM nt WHERE k = char(0,65)), (SELECT count(*) FROM (SELECT DISTINCT k FROM nt)), (SELECT count(*) FROM (SELECT k FROM nt GROUP BY k)) FROM nt"
            )?,
            "3\t1\t4\t3\t3\n"
        );
        let got_cat = drop_sql(
            "SELECT hex(concat(x'410042','C')), hex(concat('A'||char(0)||'B','C')), hex(concat_ws(char(0),'A','B')), hex(concat_ws(x'00',NULL,'A',x'420043',NULL,'D')), hex(concat_ws(char(0)||'x'||char(0),'A','B')), typeof(concat(x'410042','C')), typeof(concat_ws(char(0),'A','B')), octet_length(concat(char(0),'A'))",
        )?;
        assert_eq!(
            &*got_cat,
            "41004243\t41004243\t410042\t41004200430044\t4100780042\ttext\ttext\t2\n"
        );
        let got_cat2 =
            drop_sql("SELECT quote(concat_ws(NULL, char(0), 'A')), hex(concat(1, char(0), 2.5))")?;
        assert_eq!(&*got_cat2, "NULL\t3100322E35\n");
        Ok(())
    }
}

#[test]
fn dropin_json5_line_terminators_null_arg_evaluation_unicode_and_soundex_parity() -> TestResult {
    {
        let _fs = MemRoot::new();

        // JSON5 // comment terminators (\r, U+2028, U+2029) and U+2028/U+2029 whitespace.
        let j5 = drop_sql(
            "SELECT json_valid('{}//c' || char(13) || 'garbage', 2), json_valid('{\"a\":1,//c' || char(13) || '\"b\":2}', 2), json_valid('{}//' || char(0x2028) || 'x', 2), json_valid('{}//' || char(0x2029) || 'x', 2), json_valid('{\"a\":1,//c' || char(0x2028) || '\"b\":2}', 2), json_valid('{\"a\":1,//c' || char(0x2029) || '\"b\":2}', 2), json_valid('{}//c' || char(0x2028), 2), json_valid('{\"a\":' || char(0x2028) || '1}', 2), json_valid('{\"a\":' || char(0x2029) || '1}', 2), json_valid('{\"a\":' || char(0x2028) || '1}', 1)",
        )?;
        assert_eq!(&*j5, "0\t1\t0\t0\t1\t1\t1\t1\t1\t0\n");
        // NULL first arg still evaluates remaining args and validates json_valid flags.
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, NULL)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, 0)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, 16)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, 999)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, 'abc')"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_valid(NULL, abs(-9223372036854775808))"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            drop_sql("SELECT json_extract(NULL, json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_extract(NULL, 'badpath', json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_set(NULL, 'badpath', json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_set(NULL, NULL, json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_set(NULL, json('bad'), 1)"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_insert(NULL, 'badpath', json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_replace(NULL, 'badpath', json('bad'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_type(NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_type(NULL, abs(-9223372036854775808))"),
            Err(Error::IntegerOverflow)
        ));
        assert!(matches!(
            drop_sql("SELECT json_array_length(NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert_eq!(
            &*drop_sql(
                "SELECT quote(json_remove('[1,2]', NULL)), quote(json_remove('[1,2]', '$[0]', NULL, 'badpath'))"
            )?,
            "NULL\tNULL\n"
        );
        assert!(matches!(
            drop_sql("SELECT json_remove('[1,2]', NULL, json('bad'))"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            drop_sql("SELECT json_remove(NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_remove('{\"a\":1}', '$', json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_extract('{\"a\":1}', NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_extract('{\"a\":1}', '$.a', NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_set('{\"a\":1}', NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_insert('{\"a\":1}', NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_replace('{\"a\":1}', NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert!(matches!(
            drop_sql("SELECT json_set('{\"a\":1}', NULL, 99, NULL, json('{bad}'))"),
            Err(Error::Sql(..))
        ));
        assert_eq!(
            &*drop_sql("SELECT json_set('{\"a\":1}', NULL, 99, '$.b', 2)")?,
            "{\"a\":1,\"b\":2}\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT quote(json_type(NULL, 'badpath')), quote(json_array_length(NULL, 'badpath')), quote(json_remove(NULL, 'badpath')), quote(json_extract('{\"a\":1}', NULL, 'badpath')), quote(json_remove('{\"a\":1}', '$', 'badpath'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT quote(json_valid(NULL)), quote(json_valid(NULL, 1)), quote(json_extract(NULL, 'badpath')), quote(json_set(NULL, 'badpath', 1))"
            )?,
            "NULL\tNULL\tNULL\tNULL\n"
        );
        // unicode() maps invalid UTF-8 lead bytes/overlongs/surrogates to 65533 (0xFFFD).
        let uni = drop_sql(
            "SELECT unicode(x'ff'), unicode(x'fe'), unicode(x'c0'), unicode(x'c0af'), unicode(x'eda080'), unicode(x'80'), unicode('A')",
        )?;
        assert_eq!(&*uni, "65533\t65533\t65533\t65533\t65533\t128\t65\n");
        // soundex() returns '?000' for NULL and strings with no ASCII letters.
        let sdx = drop_sql(
            "SELECT soundex(NULL), typeof(soundex(NULL)), soundex(''), soundex('12345!'), soundex('Robert')",
        )?;
        assert_eq!(&*sdx, "?000\ttext\t?000\t?000\tR163\n");
        Ok(())
    }
}

#[test]
fn table_valued_functions_in_from_fail_unsupported_rather_than_sql_or_corrupt() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/tvf_err.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE t(data TEXT)")?;
        let _ = db.exec("INSERT INTO t VALUES('{\"content\":[1,2]}')")?;
        assert!(matches!(
            db.exec("SELECT c.value FROM t, generate_series(1, 3) AS c"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT * FROM main.json_each('[1,2]')"),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            db.exec("SELECT * FROM temp.json_each('[1,2]')"),
            Err(Error::Unsupported)
        ));
        let view_sql =
            Str::lit("CREATE VIEW v AS SELECT c.value FROM t, generate_series(1, 3) AS c");
        assert!(matches!(db.exec(&view_sql), Err(Error::Unsupported)));
        // Stored-view admission uses catalog_error(bind_view(sql)); verify it stays Unsupported, not Corrupt.
        let admitted = match 'try_4: {
            Ok(Ok(match bind_view(&view_sql) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(catalog_error(e)),
        };
        assert!(matches!(admitted, Err(Error::Unsupported)));
        // Parenthesized subqueries still parse; invalid `AS (` stays a syntax error.
        assert!(matches!(db.exec("SELECT * FROM (SELECT 1)"), Ok(_)));
        assert!(matches!(
            db.exec("SELECT * FROM t AS (a)"),
            Err(Error::Sql(..))
        ));
        Ok(())
    }
}

#[test]
fn derived_table_and_cte_keep_written_rowid_names_for_delete_update_select_and_not_in_1489()
-> TestResult {
    let table = "CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,1),(2,2),(3,3),(4,4);";
    let no_ipk = "CREATE TABLE u(a INT, n INT); INSERT INTO u VALUES(10,1),(20,2),(30,3),(40,4);";
    for &fp in ["1", "0"].iter() {
        let p = Str::from(format!("PRAGMA bsqlite_fast_paths = {fp};"));
        // Exact #1489 repro: both bare `rowid` and explicit `rowid AS rowid` preserve IDs 1 and 2.
        // UPDATE, NOT IN, and RETURNING parity.
        // All rowid spellings, qualifiers, parens, quotes, COLLATE, and non-IPK tables.
        // Aliased derived tables, aliased column `n AS rowid`, ORDER BY + LIMIT + OFFSET, and window OVER.
        // 2-level and 3-level nested derived tables.
        // CTEs and compound derived tables / CTEs.
        // NULLs in IN and NOT IN subqueries.
        // Views still name bare `rowid` after IPK, while views wrapping a derived table keep `rowid`.
        for (sql, want) in [(Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2); SELECT id, n FROM v ORDER BY id")), Str::lit("1\t1\n2\t2\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid AS rowid, n FROM v) WHERE n > 2); SELECT id, n FROM v ORDER BY id")), Str::lit("1\t1\n2\t2\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT id FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2) ORDER BY id")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} UPDATE v SET n = n * 10 WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2); SELECT id, n FROM v ORDER BY id")), Str::lit("1\t1\n2\t2\n3\t30\n4\t40\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid NOT IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} UPDATE v SET n = n + 100 WHERE rowid NOT IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2); SELECT id, n FROM v ORDER BY id")), Str::lit("1\t101\n2\t102\n3\t3\n4\t4\n")), (Str::from(format!("{p} {table} SELECT id FROM v WHERE rowid NOT IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2) ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2) RETURNING id, n")), Str::lit("3\t3\n4\t4\n")), (Str::from(format!("{p} {table} SELECT oid FROM (SELECT oid, n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT _rowid_ FROM (SELECT _rowid_, n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT oid FROM (SELECT v.oid, n FROM v) WHERE oid < 2")), Str::lit("1\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT main.v.rowid, n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT (rowid), n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT \"rowid\", n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT rowid COLLATE NOCASE, n FROM v) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE oid IN (SELECT oid FROM (SELECT v.oid, n FROM v) WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE _rowid_ IN (SELECT _rowid_ FROM (SELECT _rowid_, n FROM v) WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {no_ipk} SELECT oid FROM (SELECT oid, n FROM u) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {no_ipk} SELECT _rowid_ FROM (SELECT _rowid_, n FROM u) WHERE n > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} {no_ipk} DELETE FROM u WHERE rowid IN (SELECT oid FROM (SELECT oid, n FROM u) WHERE n > 2); SELECT a FROM u ORDER BY a")), Str::lit("10\n20\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT sub.r FROM (SELECT rowid AS r, n FROM v) AS sub WHERE sub.n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT sub.rowid FROM (SELECT rowid, n FROM v) AS sub WHERE sub.n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,3),(2,4),(3,1),(4,2); DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT n AS rowid FROM v WHERE id <= 2)); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,10),(2,20),(3,30),(4,40),(5,50); DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v ORDER BY n DESC LIMIT 2 OFFSET 1)); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n5\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, grp INT, ts INT); INSERT INTO v VALUES(1,1,10),(2,1,20),(3,1,30),(4,2,10),(5,2,20); DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, count(*) OVER (PARTITION BY grp ORDER BY ts DESC) AS rk FROM v) WHERE rk > 1); SELECT id FROM v ORDER BY id")), Str::lit("3\n5\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid FROM (SELECT rowid, n FROM v) WHERE n > 2)); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,1),(2,2),(3,3),(4,4),(5,5); DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid FROM (SELECT rowid, n FROM v WHERE n >= 2) WHERE rowid <= 4) WHERE rowid != 3); SELECT id FROM v ORDER BY id")), Str::lit("1\n3\n5\n")), (Str::from(format!("{p} {table} WITH sub AS (SELECT rowid, n FROM v) SELECT rowid FROM sub WHERE n > 3")), Str::lit("4\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (WITH sub AS (SELECT rowid, n FROM v) SELECT rowid FROM sub WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} UPDATE v SET n = n + 100 WHERE rowid IN (WITH sub AS (SELECT rowid, n FROM v) SELECT rowid FROM sub WHERE n > 2); SELECT id, n FROM v ORDER BY id")), Str::lit("1\t1\n2\t2\n3\t103\n4\t104\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid NOT IN (WITH sub AS (SELECT rowid, n FROM v) SELECT rowid FROM sub WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("3\n4\n")), (Str::from(format!("{p} {table} SELECT rowid FROM (SELECT rowid FROM v UNION ALL SELECT 9) WHERE rowid > 3")), Str::lit("4\n9\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid FROM v WHERE n = 3 UNION ALL SELECT rowid FROM v WHERE n = 4)); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} DELETE FROM v WHERE rowid IN (WITH sub AS (SELECT rowid, n FROM v UNION ALL SELECT 9, 9) SELECT rowid FROM sub WHERE n > 2); SELECT id FROM v ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{p} {table} WITH sub(x, y) AS (SELECT rowid, n FROM v) SELECT x FROM sub WHERE y > 2")), Str::lit("3\n4\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,1),(2,NULL),(3,3),(4,4); SELECT id FROM v WHERE rowid IN (SELECT CASE WHEN n IS NULL THEN NULL ELSE rowid END FROM (SELECT rowid, n FROM v)) ORDER BY id")), Str::lit("1\n3\n4\n")), (Str::from(format!("{p} CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,1),(2,NULL),(3,3),(4,4); SELECT id FROM v WHERE rowid NOT IN (SELECT CASE WHEN n IS NULL THEN NULL ELSE rowid END FROM (SELECT rowid, n FROM v)) ORDER BY id")), Str::new()), (Str::from(format!("{p} {table} CREATE VIEW w AS SELECT rowid FROM v; SELECT id FROM w WHERE id > 3")), Str::lit("4\n")), (Str::from(format!("{p} {table} CREATE VIEW w AS SELECT * FROM (SELECT rowid, n FROM v); SELECT rowid FROM w WHERE n > 2")), Str::lit("3\n4\n"))].iter() {
{
let _fs = MemRoot::new();

assert_eq!(&*drop_script(sql)?, &*Str::from(format!("{fp}
{want}")));
}
}
    }
    Ok(())
}

#[test]
fn derived_table_rowid_headers_parameterized_delete_without_rowid_ambiguity_and_correlated_controls_1489_1172()
-> TestResult {
    let table = "CREATE TABLE v(id INTEGER PRIMARY KEY, n INT); INSERT INTO v VALUES(1,1),(2,2),(3,3),(4,4);";
    let join_tables = Str::from(format!(
        "{table} CREATE TABLE w(id INTEGER PRIMARY KEY, m INT); INSERT INTO w VALUES(1,10),(2,20),(3,30),(4,40);"
    ));
    // Exact header names: top-level keeps IPK name `id`; derived tables and CTEs keep written names.
    for (sql, want) in [(Str::from(format!("{table} SELECT rowid, oid, _rowid_ FROM v LIMIT 1")), Str::lit("id\tid\tid\n1\t1\t1\n")), (Str::from(format!("{table} SELECT * FROM (SELECT rowid, n FROM v) WHERE n > 3")), Str::lit("rowid\tn\n4\t4\n")), (Str::from(format!("{table} SELECT * FROM (SELECT ROWID, OID, _ROWID_ FROM v) LIMIT 1")), Str::lit("ROWID\tOID\t_ROWID_\n1\t1\t1\n")), (Str::from(format!("{table} SELECT * FROM (SELECT id, rowid FROM v) LIMIT 1")), Str::lit("id\trowid\n1\t1\n")), (Str::from(format!("{join_tables} SELECT * FROM (SELECT v.rowid, v.oid, v._rowid_, n FROM v JOIN w ON v.id = w.id) LIMIT 1")), Str::lit("rowid\toid\t_rowid_\tn\n1\t1\t1\t1\n"))].iter() {
{
let _fs = MemRoot::new();

assert_eq!(&*write_test_script_header(sql)?, &*want);
}
}
    // Parameterized prepared DELETE exercises the `src.values.len() > 0` derived-table branch.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/param_1489.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(table)?;
        let mut st = db.prepare(
            "DELETE FROM v WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM v WHERE n > ?))",
        )?;
        let run = 'try_5: {
            match st.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            assert!(
                (match st.step(db) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == StepResult::Done
            );
            Ok(())
        };
        checked_finish(st, db)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert_eq!(&*tp_rows(db, "SELECT id, n FROM v ORDER BY id"), "1,1;2,2");
    }
    // Error parity: derived table does not expose IPK name `id`; JOIN ORDER BY rowid/oid stays Ambiguous;
    // WITHOUT ROWID tables still reject `rowid`.
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/err_1489.db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec(&Str::from(format!("{join_tables} CREATE TABLE wr(id INT PRIMARY KEY, n INT) WITHOUT ROWID; INSERT INTO wr VALUES(1,1),(2,2);")))?;
        assert!(matches!(
            db.exec("SELECT id FROM (SELECT rowid, n FROM v)"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("WITH c AS (SELECT rowid, n FROM v) SELECT id FROM c"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec(
                "SELECT * FROM (SELECT v.rowid, n FROM v JOIN w ON v.id = w.id ORDER BY rowid)"
            ),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            db.exec("SELECT * FROM (SELECT v.oid, n FROM v JOIN w ON v.id = w.id ORDER BY oid)"),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM wr"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("SELECT rowid FROM (SELECT rowid, n FROM wr)"),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            db.exec("DELETE FROM wr WHERE rowid IN (SELECT rowid FROM (SELECT rowid, n FROM wr))"),
            Err(Error::NotFound)
        ));
    }
    // Paired regression control with #1172 and genuine outer correlation (including derived/CTE omitting rowid).
    for (sql, want) in [(Str::lit("CREATE TABLE mum(id INTEGER PRIMARY KEY); CREATE TABLE kid(parent INTEGER); INSERT INTO mum VALUES(1),(2); INSERT INTO kid VALUES(1); SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE parent = mum.id)"), Str::lit("1\n")), (Str::lit("CREATE TABLE mum(id INTEGER PRIMARY KEY); CREATE TABLE kid(parent INTEGER); INSERT INTO mum VALUES(1),(2); INSERT INTO kid VALUES(1); SELECT id FROM mum WHERE EXISTS (SELECT 1 FROM kid WHERE kid.parent = mum.id)"), Str::lit("1\n")), (Str::from(format!("{table} WITH sub AS (SELECT n FROM v) SELECT id FROM v WHERE rowid IN (SELECT rowid FROM sub WHERE n > 2) ORDER BY id")), Str::lit("1\n2\n3\n4\n")), (Str::from(format!("{table} SELECT id FROM v WHERE rowid IN (SELECT v.rowid FROM (SELECT n FROM v) WHERE n > 2) ORDER BY id")), Str::lit("1\n2\n3\n4\n")), (Str::from(format!("{table} CREATE TABLE other(x INT); INSERT INTO other VALUES(1),(2); SELECT id FROM v WHERE EXISTS (SELECT 1 FROM other WHERE other.x = v.rowid) ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{table} CREATE TABLE other(x INT); INSERT INTO other VALUES(10),(20); SELECT id FROM v WHERE rowid IN (SELECT rowid FROM other) ORDER BY id")), Str::lit("1\n2\n")), (Str::from(format!("{table} SELECT v.id, (SELECT rowid FROM (SELECT v.rowid)) FROM v ORDER BY v.id")), Str::lit("1\t1\n2\t2\n3\t3\n4\t4\n"))].iter() {
{
let _fs = MemRoot::new();

assert_eq!(&*drop_script(sql)?, &*want);
}
}
    Ok(())
}
