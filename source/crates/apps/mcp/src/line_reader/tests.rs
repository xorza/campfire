use super::*;

/// The lines of `bytes` under a bound of `line_len`, each as its bytes, and the error that
/// ended them.
fn lines(bytes: impl Read, line_len: usize) -> (Vec<Vec<u8>>, Option<String>) {
    let mut reader = LineReader::new(bytes, line_len);
    let mut lines = Vec::new();
    loop {
        match reader.next() {
            Ok(Some(line)) => lines.push(line.to_vec()),
            Ok(None) => return (lines, None),
            Err(error) => {
                assert!(matches!(reader.next(), Ok(None)));
                return (lines, Some(error.to_string()));
            }
        }
    }
}

/// A pipe that gives at most `chunk` bytes a read, as a pipe gives what its writer wrote so far.
#[derive(Debug)]
struct Trickle<'a> {
    bytes: &'a [u8],
    chunk: usize,
}

impl Read for Trickle<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let count = self.chunk.min(out.len()).min(self.bytes.len());
        out[..count].copy_from_slice(&self.bytes[..count]);
        self.bytes = &self.bytes[count..];
        Ok(count)
    }
}

#[test]
fn a_pipes_lines_are_its_bytes_between_line_ends() {
    let read = |bytes: &'static [u8]| lines(bytes, 4);
    assert_eq!(read(b""), (vec![], None));
    // An empty line is a line; a last line needs no end; bytes of no UTF-8 are a line's.
    assert_eq!(
        read(b"ab\n\n\xff\xfe\ncd"),
        (
            vec![b"ab".to_vec(), vec![], vec![0xff, 0xfe], b"cd".to_vec()],
            None
        )
    );
    // A line of the bound reads, with its end or at the pipe's; one byte more fails, and the
    // lines before it stay read.
    assert_eq!(
        read(b"abcd\nabcd"),
        (vec![b"abcd".to_vec(), b"abcd".to_vec()], None)
    );
    let too_long = Some("a line passed 4 bytes".to_owned());
    assert_eq!(
        read(b"ab\nabcde\nab\n"),
        (vec![b"ab".to_vec()], too_long.clone())
    );
    assert_eq!(read(b"abcde"), (vec![], too_long));
}

#[test]
fn a_line_that_crosses_reads_is_whole() {
    // A line longer than the reader's buffer, which comes three bytes a read.
    let mut bytes = b"first\nsec".to_vec();
    bytes.extend_from_slice(b"ond\n");
    let long = vec![b'x'; 20_000];
    bytes.extend_from_slice(&long);
    bytes.push(b'\n');
    let trickle = Trickle {
        bytes: &bytes,
        chunk: 3,
    };
    assert_eq!(
        lines(trickle, 1 << 16),
        (vec![b"first".to_vec(), b"second".to_vec(), long], None)
    );
}
