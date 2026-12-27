//! Translated from `std.tests.io`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io_tests.blood
#[test]
#[cfg(test)]
fn the_default_limits_are_a_1_mib_line_and_8_kib_reads() {
    rt::testing::check(|| {
        let d: rt::io::Options = rt::io::Options::default();
        assert_eq!(d.max_line_bytes, rt::io::DEFAULT_MAX_LINE_BYTES);
        assert_eq!(d.buffer_bytes, rt::io::DEFAULT_BUFFER_BYTES);
        assert_eq!(rt::io::Options::bounded(4).max_line_bytes, 4);
        assert_eq!(
            rt::io::Options::bounded(4).buffer_bytes,
            rt::io::DEFAULT_BUFFER_BYTES
        );
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_file_reader_yields_exactly_the_lines_std_text_lines_reads_without_needing_stdio() {
    rt::testing::check(|| {
        let corpus: Vec<Str> = rt::io_tests::line_corpus();
        {
            let _layer_2 = rt::sys::MemFs::provide();

            for data in corpus.iter() {
                let ok: bool = rt::io_tests::file_matches_lines(data)?;
                assert!(ok);
            }
            Ok(())
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_stdin_reader_yields_exactly_the_lines_std_text_lines_reads_without_needing_fs() {
    rt::testing::check(|| {
        let corpus: Vec<Str> = rt::io_tests::line_corpus();
        {
            let _layer_2 = rt::sys::stdio::Capture::provide();

            for data in corpus.iter() {
                rt::sys::stdio::Capture::feed_text(data);
                let got: Vec<Str> = rt::io_tests::stdin_lines(rt::io::Options::default())?;
                assert!(rt::io_tests::same_lines(&got, &rt::text::lines(data)));
            }
            Ok(())
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_is_read_across_one_byte_reads_and_a_split_carriage_return_still_ends_it() {
    rt::testing::check(|| {
        let _layer_1 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_2 = rt::io_tests::ChunkStdio::provide();

        rt::io_tests::chunk_tape::set_chunk(1);
        rt::io_tests::chunk_feed("a\r\nb\n\nc");
        let one: Vec<Str> = rt::io_tests::stdin_lines(rt::io::Options::default())?;
        assert!(rt::io_tests::same_lines(
            &one,
            &rt::text::lines("a\r\nb\n\nc")
        ));
        assert!(
            one.len() == 4 && one[0] == "a" && one[1] == "b" && one[2].is_empty() && one[3] == "c"
        );
        rt::io_tests::chunk_tape::set_chunk(3);
        rt::io_tests::chunk_feed("ab\r\nc\r\n");
        let three: Vec<Str> = rt::io_tests::stdin_lines(rt::io::Options::default())?;
        assert!(rt::io_tests::same_lines(
            &three,
            &rt::text::lines("ab\r\nc\r\n")
        ));
        assert!(three.len() == 2 && three[0] == "ab" && three[1] == "c");
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_longer_than_8_kib_arrives_whole_from_three_byte_reads() {
    rt::testing::check(|| {
        let _layer_1 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_2 = rt::io_tests::ChunkStdio::provide();

        rt::io_tests::chunk_tape::set_chunk(3);
        let filler: Vec<u8> = vec![b'x'; 9_000];
        let mut payload: Bytes = Bytes::with_capacity(9_010);
        rt::push_bytes(&mut payload, &filler);
        rt::push_byte(&mut payload, b'\n');
        rt::push_bytes(&mut payload, "tail\n".as_bytes());
        rt::io_tests::chunk_tape::feed(&payload);
        let mut r: StdinLineReader = rt::StdinLineReader::new(rt::io::Options::default());
        match r.next_line()? {
            Some(line) => {
                assert!(
                    line.len() == 9_000
                        && line.as_bytes()[0] == b'x'
                        && line.as_bytes()[8_999] == b'x'
                );
            }
            None => {
                assert!(false);
            }
        }
        let rest: Vec<Str> = rt::io_tests::stdin_rest_lines(&mut r)?;
        assert!(rest.len() == 1 && rest[0] == "tail");
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn next_line_bytes_keeps_bytes_that_are_not_utf_8() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        let data: Vec<u8> = vec![0xFF, 0xFE, b'\n', 0x80];
        rt::sys::fs::write("/io-reader.bin", &data)?;
        let fd: Fd = rt::sys::fs::open("/io-reader.bin", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.bin", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        let first: Vec<u8> = rt::io_tests::bytes_of(&r.next_line_bytes()?);
        let second: Vec<u8> = rt::io_tests::bytes_of(&r.next_line_bytes()?);
        let third: Option<Vec<u8>> = r.next_line_bytes()?;
        assert!(first.len() == 2 && first[0] == 0xFF && first[1] == 0xFE);
        assert!(second.len() == 1 && second[0] == 0x80);
        assert!(rt::io_tests::no_bytes(&third));
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_that_is_not_utf_8_fails_malformed_and_the_next_line_still_reads() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        let data: Vec<u8> = vec![0xFF, b'\n', b'o', b'k', b'\n'];
        rt::sys::fs::write("/io-reader.bin", &data)?;
        let fd: Fd = rt::sys::fs::open("/io-reader.bin", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.bin", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        let refused: bool = match 'try_1: {
            let _ = match r.next_line() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf3::A(IoError { .. })) => false,
            Err(rt::OneOf3::C(TooLong { .. })) => false,
            Err(rt::OneOf3::B(Malformed { at })) => at == 0,
        };
        assert!(refused);
        assert_eq!(r.line(), 2);
        match r.next_line()? {
            Some(line) => {
                {
                    assert_eq!(&*line, "ok");
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_of_exactly_max_line_bytes_reads_whole() {
    rt::testing::check(|| {
        let opts: rt::io::Options = rt::io::Options::bounded(4);
        {
            let _layer_1 = rt::sys::MemFs::provide();

            let nl: Vec<Str> = rt::io_tests::file_lines("abcd\n", opts)?;
            assert!(nl.len() == 1 && nl[0] == "abcd");
            let crlf: Vec<Str> = rt::io_tests::file_lines("abcd\r\n", opts)?;
            assert!(crlf.len() == 1 && crlf[0] == "abcd");
            let last: Vec<Str> = rt::io_tests::file_lines("abcd", opts)?;
            assert!(last.len() == 1 && last[0] == "abcd");
            Ok(())
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn max_line_bytes_zero_takes_an_empty_line_and_refuses_a_one_byte_line() {
    rt::testing::check(|| {
        let opts: rt::io::Options = rt::io::Options::bounded(0);
        {
            let _layer_1 = rt::sys::MemFs::provide();

            let nl: Vec<Str> = rt::io_tests::file_lines("\n", opts)?;
            assert!(nl.len() == 1 && nl[0].is_empty());
            let crlf: Vec<Str> = rt::io_tests::file_lines("\r\n", opts)?;
            assert!(crlf.len() == 1 && crlf[0].is_empty());
            assert!(rt::io_tests::file_refuses_too_long("a\n", 0));
            Ok(())
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_past_max_line_bytes_fails_toolong_and_refuses_every_later_line() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        assert!(rt::io_tests::file_refuses_too_long("abcde\n", 4));
        assert!(rt::io_tests::file_refuses_too_long("abcd\r\r\n", 4));
        rt::sys::fs::write("/io-reader.txt", &"abcde\nok\n".as_bytes().to_vec())?;
        let fd: Fd = rt::sys::fs::open("/io-reader.txt", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.txt", rt::io::Options::bounded(4));
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        assert!(rt::io_tests::fd_next_line_refused(r, 4));
        assert!(rt::io_tests::fd_next_line_refused(r, 4));
        assert_eq!(r.line(), 1);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn an_overlong_line_without_a_newline_fails_before_another_chunk_is_read() {
    rt::testing::check(|| {
        let _layer_1 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_2 = rt::io_tests::ChunkStdio::provide();

        rt::io_tests::chunk_tape::set_chunk(1);
        rt::io_tests::chunk_feed("abcdef\nok\n");
        let mut r: StdinLineReader = rt::StdinLineReader::new(rt::io::Options::bounded(4));
        assert!(rt::io_tests::stdin_next_line_refused(&mut r, 4));
        let held: u64 = rt::io_tests::chunk_tape::left();
        let reads: u64 = rt::io_tests::chunk_tape::reads();
        assert!(held == 4 && reads == 6);
        assert!(rt::io_tests::stdin_next_line_refused(&mut r, 4));
        assert!(
            rt::io_tests::chunk_tape::left() == held && rt::io_tests::chunk_tape::reads() == reads
        );
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_real_file_s_lines_read_back_through_a_borrowed_descriptor() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemFs::provide();

        let dir: Str = rt::os::temp_dir("/tmp", "b_io_reader")?;
        let end_1__ = 'defer_1: {
            let path: Str = rt::path::join(&dir, "lines.txt");
            match rt::sys::fs::write(&path, &"one\r\ntwo\n\nthree".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let got: Vec<Str> = match rt::io_tests::file_lines_at(&path, rt::io::Options::default())
            {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rt::io_tests::same_lines(
                &got,
                &rt::text::lines("one\r\ntwo\n\nthree")
            ));
            assert!(got.len() == 4 && got[3] == "three");
            Ok(())
        };
        let _ = rt::os::remove_all(&dir).ok();
        end_1__
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn an_i_o_failure_that_names_no_path_is_named_by_the_reader_s_label() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        let bogus: Fd = rt::os::from_raw(999_999);
        let mut r: FdLineReader =
            rt::FdLineReader::new(bogus, "<bogus>", rt::io::Options::default());
        let named: bool = match 'try_1: {
            let _ = match r.next_line() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf3::A(IoError { path, .. })) => path == "<bogus>",
            Err(rt::OneOf3::B(Malformed { .. })) => false,
            Err(rt::OneOf3::C(TooLong { .. })) => false,
        };
        let back: Fd = rt::FdLineReader::into_fd(r);
        let _ = rt::os::into_raw(back);
        assert!(named);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn line_numbers_count_from_one_and_advance_with_every_line() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/io-reader.txt", &"a\nb\n".as_bytes().to_vec())?;
        let fd: Fd = rt::sys::fs::open("/io-reader.txt", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.txt", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        assert_eq!(r.line(), 1);
        match r.next_line()? {
            Some(line) => {
                assert_eq!(&*line, "a");
            }
            None => {
                assert!(false);
            }
        }
        assert_eq!(r.line(), 2);
        match r.next_line()? {
            Some(line) => {
                assert_eq!(&*line, "b");
            }
            None => {
                assert!(false);
            }
        }
        assert_eq!(r.line(), 3);
        let done: bool = rt::io_tests::fd_no_line(r)?;
        assert!(done);
        assert_eq!(r.line(), 3);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_limit_at_u64_max_1_still_sizes_its_buffer_and_compares_pending_without_overflow() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        let opts: rt::io::Options = rt::io::Options {
            max_line_bytes: u64::MAX - 1,
            buffer_bytes: 1,
        };
        let got: Vec<Str> = rt::io_tests::file_lines("ab\r\nc\n", opts)?;
        assert!(rt::io_tests::same_lines(
            &got,
            &rt::text::lines("ab\r\nc\n")
        ));
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_line_limit_at_u64_max_never_overflows_the_buffer_cap_or_the_pending_comparison() {
    rt::testing::check(|| {
        let _layer_1 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_2 = rt::io_tests::ChunkStdio::provide();

        rt::io_tests::chunk_tape::set_chunk(1);
        rt::io_tests::chunk_feed("ab\nc\r\n");
        let got: Vec<Str> = rt::io_tests::stdin_lines(rt::io::Options::bounded(u64::MAX))?;
        assert!(rt::io_tests::same_lines(
            &got,
            &rt::text::lines("ab\nc\r\n")
        ));
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn buffer_bytes_zero_and_one_both_read_every_line_of_a_stream_split_in_two_byte_reads() {
    rt::testing::check(|| {
        let _layer_2 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_3 = rt::io_tests::ChunkStdio::provide();

        for &want in [0u64, 1u64].iter() {
            rt::io_tests::chunk_tape::set_chunk(2);
            rt::io_tests::chunk_feed("ab\r\nc\n\n");
            let opts: rt::io::Options = rt::io::Options {
                max_line_bytes: rt::io::DEFAULT_MAX_LINE_BYTES,
                buffer_bytes: want,
            };
            let got: Vec<Str> = rt::io_tests::stdin_lines(opts)?;
            assert!(rt::io_tests::same_lines(
                &got,
                &rt::text::lines("ab\r\nc\n\n")
            ));
        }
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_carriage_return_split_from_its_line_stays_inside_the_line_when_a_letter_follows() {
    rt::testing::check(|| {
        let _layer_2 = rt::io_tests::ChunkTapeMem::provide();
        let _layer_3 = rt::io_tests::ChunkStdio::provide();

        for &chunk in [1u64, 2u64].iter() {
            rt::io_tests::chunk_tape::set_chunk(chunk);
            rt::io_tests::chunk_feed("a\rx\nb\r\r\nc\r");
            let got: Vec<Str> = rt::io_tests::stdin_lines(rt::io::Options::default())?;
            assert!(rt::io_tests::same_lines(
                &got,
                &rt::text::lines("a\rx\nb\r\r\nc\r")
            ));
            assert!(got.len() == 3 && got[0] == "a\rx" && got[1] == "b\r" && got[2] == "c");
        }
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_carriage_return_at_end_of_input_is_dropped_so_a_body_of_exactly_max_reads_whole() {
    rt::testing::check(|| {
        let opts: rt::io::Options = rt::io::Options::bounded(4);
        {
            let _layer_1 = rt::sys::MemFs::provide();

            let cr: Vec<Str> = rt::io_tests::file_lines("abcd\r", opts)?;
            assert!(cr.len() == 1 && cr[0] == "abcd");
            let nl: Vec<Str> = rt::io_tests::file_lines("abcd\n", opts)?;
            assert!(nl.len() == 1 && nl[0] == "abcd");
            assert!(rt::io_tests::file_refuses_too_long("abcde\r", 4));
            Ok(())
        }
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn end_of_input_keeps_answering_none_and_never_moves_the_line_counter() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/io-reader.txt", &"only\n".as_bytes().to_vec())?;
        let fd: Fd = rt::sys::fs::open("/io-reader.txt", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.txt", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        match r.next_line()? {
            Some(line) => {
                assert_eq!(&*line, "only");
            }
            None => {
                assert!(false);
            }
        }
        assert_eq!(r.line(), 2);
        assert!(rt::io_tests::fd_no_line(r)?);
        assert_eq!(r.line(), 2);
        assert!(rt::io_tests::fd_no_line(r)?);
        assert_eq!(r.line(), 2);
        assert!(rt::io_tests::no_bytes(&r.next_line_bytes()?));
        assert!(rt::io_tests::no_bytes(&r.next_line_bytes()?));
        assert_eq!(r.line(), 2);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn an_empty_stream_reads_no_line_and_leaves_the_counter_at_one() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/io-reader.empty", &"".as_bytes().to_vec())?;
        let fd: Fd = rt::sys::fs::open("/io-reader.empty", OpenHow::Read)?;
        let r: FdLineReader =
            rt::FdLineReader::new(fd, "/io-reader.empty", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        assert_eq!(r.line(), 1);
        assert!(rt::io_tests::fd_no_line(r)?);
        assert_eq!(r.line(), 1);
        assert!(rt::io_tests::no_bytes(&r.next_line_bytes()?));
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn fdlinereader_close_closes_its_owned_descriptor_and_into_fd_returns_it_intact() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        rt::sys::fs::write("/owned.txt", &"alpha\nbeta\n".as_bytes().to_vec())?;
        let fd1: Fd = rt::sys::fs::open("/owned.txt", OpenHow::Read)?;
        let mut r1: FdLineReader =
            rt::FdLineReader::new(fd1, "/owned.txt", rt::io::Options::default());
        let first_ok: bool = match 'try_1: {
            Ok(
                match match r1.next_line() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                } {
                    Some(line) => line == "alpha",
                    None => false,
                },
            )
        } {
            Ok(v) => v,
            Err(rt::OneOf3::A(IoError { .. })) => false,
            Err(rt::OneOf3::B(Malformed { .. })) => false,
            Err(rt::OneOf3::C(TooLong { .. })) => false,
        };
        rt::FdLineReader::close(r1)?;
        assert!(first_ok);
        let fd2: Fd = rt::sys::fs::open("/owned.txt", OpenHow::Read)?;
        let r2: FdLineReader = rt::FdLineReader::new(fd2, "/owned.txt", rt::io::Options::default());
        let back: Fd = rt::FdLineReader::into_fd(r2);
        assert_eq!(rt::io_tests::fd_size_and_close(back)?, 11);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_nonblocking_pipe_reader_returns_needmore_on_eagain_and_keeps_partial_bytes() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 1);
        rt::os::write_raw_all(ends.write, b"hel")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 1);
        rt::os::write_raw_all(ends.write, b"lo\n")?;
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"hello"));
        assert_eq!(r.line(), 2);
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"one\ntwo\nthree\n")?;
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"one"));
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"two"));
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"three"));
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"caf\xc3")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"\xa9\n")?;
        let utf8: Vec<u8> = rt::io_tests::expect_nonblocking_line(r.try_next_line_bytes()?);
        assert!(&utf8 == b"caf\xc3\xa9");
        assert_eq!(&*bytes_to_str(&utf8)?, "café");
        rt::os::write_raw_all(ends.write, b"a\rx\r\nb\r\r\nc\r")?;
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"a\rx"));
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"b\r"));
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 8);
        rt::sys::close_raw(ends.write);
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"c"));
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 9);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_nonblocking_reader_returns_many_buffered_lines_in_order_and_ends_at_eof() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        let count: u64 = 256;
        let mut payload: Bytes = Bytes::with_capacity(4096);
        for i in 0..count {
            rt::push_bytes(&mut payload, rt::text(&[&"line-", &i, &"\n"]).as_bytes());
        }
        rt::os::write_raw_all(ends.write, &payload)?;
        rt::sys::close_raw(ends.write);
        let mut seen: u64 = 0;
        loop {
            match r.try_next_line_bytes()? {
                LineRead::Line(bytes) => {
                    let want: Str = rt::text(&[&"line-", &seen]);
                    assert_eq!(&*bytes_to_str(&bytes)?, &*want);
                    seen += 1;
                }
                LineRead::NeedMore => {
                    assert!(false);
                    break;
                }
                LineRead::Eof => break,
            }
        }
        assert_eq!(seen, count);
        assert_eq!(r.line(), count + 1);
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_nonblocking_reader_accepts_exactly_max_line_bytes_and_fails_closed_one_byte_over() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::bounded(4));
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        rt::os::write_raw_all(ends.write, b"abcd\n")?;
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"abcd"));
        rt::os::write_raw_all(ends.write, b"abcd\r\n")?;
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"abcd"));
        assert_eq!(r.line(), 3);
        rt::os::write_raw_all(ends.write, b"abc")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"de")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"\n")?;
        assert!(rt::io_tests::fd_try_next_refused(r, 4));
        assert_eq!(r.line(), 3);
        rt::os::write_raw_all(ends.write, b"ok\n")?;
        assert!(rt::io_tests::fd_try_next_refused(r, 4));
        assert_eq!(r.line(), 3);
        rt::sys::close_raw(ends.write);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_newline_free_line_fails_toolong_without_waiting_for_a_newline() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::bounded(4));
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        rt::os::write_raw_all(ends.write, b"abcd")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"e")?;
        assert!(rt::io_tests::read_need_more(&r.try_next_line_bytes()?));
        rt::os::write_raw_all(ends.write, b"f")?;
        assert!(rt::io_tests::fd_try_next_refused(r, 4));
        assert_eq!(r.line(), 1);
        rt::sys::close_raw(ends.write);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_nonblocking_reader_returns_a_final_line_at_eof_and_keeps_answering_eof() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::bounded(4));
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        rt::os::write_raw_all(ends.write, b"abcd\r")?;
        rt::sys::close_raw(ends.write);
        assert!(rt::io_tests::line_is(&r.try_next_line_bytes()?, b"abcd"));
        assert_eq!(r.line(), 2);
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 2);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_closed_empty_nonblocking_pipe_reads_eof_without_moving_the_line_counter() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();

        let ends: PipePair = rt::io_tests::new_io_pipe()?;
        let rfd: Fd = rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read))?;
        rt::sys::close_raw(ends.write);
        let r: FdLineReader = rt::FdLineReader::new(rfd, "pipe", rt::io::Options::default());
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert!(rt::io_tests::read_eof(&r.try_next_line_bytes()?));
        assert_eq!(r.line(), 1);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn a_nonblocking_read_error_is_labelled_and_is_not_needmore() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();

        let bogus: Fd = rt::os::from_raw(999_999);
        let mut r: FdLineReader =
            rt::FdLineReader::new(bogus, "<bogus>", rt::io::Options::default());
        let named: bool = match 'try_1: {
            let _ = match r.try_next_line_bytes() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(IoError { path, .. })) => path == "<bogus>",
            Err(rt::OneOf2::B(TooLong { .. })) => false,
        };
        let back: Fd = rt::FdLineReader::into_fd(r);
        let _ = rt::os::into_raw(back);
        assert!(named);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn seeded_nonblocking_pipe_chunks_match_the_byte_oracle_across_line_limits() {
    fn run(seed: u64) -> TestResult {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            for max in 0..10u64 {
                assert!(rt::io_tests::seeded_pipe_matches(
                    seed,
                    max,
                    1 + (seed.wrapping_add(max) % 6)
                )?);
            }
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn transformstatus_and_transformstep_constructors_eq_show_and_zero_alloc_streaming_codec() {
    rt::testing::check(|| {
        let s_done: TransformStep = rt::TransformStep::done(4, 8);
        let s_small: TransformStep = rt::TransformStep::destination_too_small(2, 4);
        let s_more: TransformStep = rt::TransformStep::need_more_input(6, 3);
        let s_bad: TransformStep = rt::TransformStep::invalid_input(1, 0);
        assert!(rt::io_tests::step_is_done_zero_alloc(s_done));
        assert_eq!(s_done.read, 4);
        assert_eq!(s_done.written, 8);
        assert!(!rt::io_tests::step_is_done_zero_alloc(s_small));
        assert!(s_small.status == TransformStatus::DestinationTooSmall);
        assert!(!rt::io_tests::step_is_done_zero_alloc(s_more));
        assert!(s_more.status == TransformStatus::NeedMoreInput);
        assert!(!rt::io_tests::step_is_done_zero_alloc(s_bad));
        assert!(s_bad.status == TransformStatus::InvalidInput);
        assert!(
            s_done
                == (TransformStep {
                    status: TransformStatus::Done,
                    read: 4,
                    written: 8
                })
        );
        assert!(s_done != s_small);
        assert!(rt::shown_text(&s_done.status).contains("Done"));
        assert!(rt::shown_text(&s_small.status).contains("DestinationTooSmall"));
        assert!(rt::shown_text(&s_more.status).contains("NeedMoreInput"));
        assert!(rt::shown_text(&s_bad.status).contains("InvalidInput"));
        assert!(
            rt::shown_text(&s_done).contains("read: 4")
                && rt::shown_text(&s_done).contains("written: 8")
        );
        // Direct status checks: NeedMoreInput vs InvalidInput at EOF vs bad hex digit vs DestinationTooSmall.
        // Direct status checks: NeedMoreInput vs InvalidInput at EOF vs bad hex digit vs DestinationTooSmall.
        let mut tiny_dst: [u8; 1] = [0u8; 1];
        assert!(
            rt::io_tests::hex_encode_step(b"A", &mut tiny_dst)
                == rt::TransformStep::destination_too_small(0, 0)
        );
        let mut dec_dst: [u8; 4] = [0u8; 4];
        assert!(
            rt::io_tests::hex_decode_step(b"41a", &mut dec_dst, StreamEnd::More)
                == rt::TransformStep::need_more_input(2, 1)
        );
        assert!(
            rt::io_tests::hex_decode_step(b"41a", &mut dec_dst, StreamEnd::Eof)
                == rt::TransformStep::invalid_input(2, 1)
        );
        assert!(
            rt::io_tests::hex_decode_step(b"41z0", &mut dec_dst, StreamEnd::Eof)
                == rt::TransformStep::invalid_input(2, 1)
        );
        assert!(
            rt::io_tests::hex_decode_step(b"414z", &mut dec_dst, StreamEnd::Eof)
                == rt::TransformStep::invalid_input(3, 1)
        );
        // Zero-alloc streaming round-trip across every odd/even chunk size and small destination buffer.
        // Zero-alloc streaming round-trip across every odd/even chunk size and small destination buffer.
        let payload: [u8; 23] = [
            0x00, 0x01, 0x0a, 0x1f, 0x20, 0x3c, 0x3e, 0x5c, 0x7f, 0x80, 0x99, 0xaa, 0xbb, 0xcc,
            0xdd, 0xee, 0xff, b'B', b'l', b'o', b'o', b'd', b'!',
        ];
        let mut enc_scratch: [u8; 16] = [0u8; 16];
        let mut dec_scratch: [u8; 16] = [0u8; 16];
        for &chunk in [1u64, 2u64, 3u64, 5u64, 7u64, 13u64, 23u64].iter() {
            for &cap in [2u64, 3u64, 4u64, 5u64, 8u64, 16u64].iter() {
                assert!(rt::io_tests::stream_hex_roundtrip(
                    &payload,
                    &mut enc_scratch,
                    &mut dec_scratch,
                    chunk,
                    cap
                ));
            }
        }
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn std_io_stdoutwriter_retries_only_the_unwritten_suffix_after_a_short_write() {
    rt::testing::check(|| {
        let _layer_3 = rt::StdioRecord::provide();

        let mut w = rt::StdoutWriter::with_capacity(8);
        w.write_str("abcdef")?;
        {
            let _layer_2 = rt::sys::stdio::Short::provide();

            for &remaining in [4u64, 2].iter() {
                let result = w.flush();
                assert!(matches!(&result, Err(e) if matches!(e.kind, IoKind::WouldBlock)));
                assert_eq!(w.len(), remaining);
            }
        }
        w.flush()?;
        assert!(w.is_empty());
        w.flush()?;
        rt::io_tests::assert_stdout_chunks(
            &rt::stdio_record_log::take_chunks(),
            &[Str::lit("ab"), Str::lit("cd"), Str::lit("ef")],
        );
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn std_io_stdoutwriter_accounts_for_bytes_in_a_full_nonblocking_stdout_pipe() {
    rt::testing::check(|| {
        let status = rt::test::run_child(|| {
            let ok = {
                let _layer_1 = rt::sys::SystemStdio::provide();

                rt::io_tests::check_stdout_pipe().unwrap_or(false)
            };
            if !ok {
                rt::raw::sys::proc_sys::_exit(1);
            }
        })?;
        assert_eq!(status, 0);
        Ok(())
    });
}

// std/io_tests.blood
#[test]
#[cfg(test)]
fn std_io_stdoutwriter_retains_the_entire_buffer_when_a_flush_writes_nothing() {
    rt::testing::check(|| {
        let mut w = rt::StdoutWriter::with_capacity(8);
        {
            let _layer_1 = rt::sys::stdio::Full::provide();

            w.write_str("abcdef")?;
            let result = w.flush();
            assert!(
                (if let Err(e) = &result
                    && let IoKind::Other(code) = e.kind
                    && code == libc::ENOSPC
                {
                    true
                } else {
                    false
                })
            );
        }
        assert_eq!(w.len(), 6);
        {
            let _layer_2 = rt::StdioRecord::provide();

            w.flush()?;
            assert!(w.is_empty());
            rt::io_tests::assert_stdout_chunks(
                &rt::stdio_record_log::take_chunks(),
                &[Str::lit("abcdef")],
            );
            Ok(())
        }
    });
}
