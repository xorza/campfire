use std::time::Duration;

use tokio::io::{self, AsyncWriteExt};
use tokio::time;

use super::*;

/// The lines of `bytes` under a bound of `line_len`, each as its bytes, and the error that
/// ended them.
async fn lines(bytes: &[u8], line_len: usize) -> (Vec<Vec<u8>>, Option<String>) {
    let mut reader = LineReader::new(bytes, line_len);
    let mut lines = Vec::new();
    loop {
        match reader.next().await {
            Ok(Some(line)) => lines.push(line.to_vec()),
            Ok(None) => return (lines, None),
            Err(error) => {
                assert!(reader.ended());
                assert!(matches!(reader.next().await, Ok(None)));
                return (lines, Some(error.to_string()));
            }
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_pipes_lines_are_its_bytes_between_line_ends() {
    let read = |bytes: &'static [u8]| lines(bytes, 4);
    assert_eq!(read(b"").await, (vec![], None));
    // An empty line is a line; a last line needs no end; bytes of no UTF-8 are a line's.
    assert_eq!(
        read(b"ab\n\n\xff\xfe\ncd").await,
        (
            vec![b"ab".to_vec(), vec![], vec![0xff, 0xfe], b"cd".to_vec()],
            None
        )
    );
    // A line of the bound reads, with its end or at the pipe's; one byte more fails, and the
    // lines before it stay read.
    assert_eq!(
        read(b"abcd\nabcd").await,
        (vec![b"abcd".to_vec(), b"abcd".to_vec()], None)
    );
    let too_long = Some("a line passed 4 bytes".to_owned());
    assert_eq!(
        read(b"ab\nabcde\nab\n").await,
        (vec![b"ab".to_vec()], too_long.clone())
    );
    assert_eq!(read(b"abcde").await, (vec![], too_long));
}

#[tokio::test(flavor = "current_thread")]
async fn a_read_given_up_keeps_the_part_of_its_line() {
    let (mut pipe, read) = io::duplex(64);
    // A bound past the reader's buffer, so a line crosses several of its fills.
    let mut reader = LineReader::new(read, 1 << 16);
    let long = vec![b'x'; 20_000];
    pipe.write_all(b"first\nsec").await.unwrap();
    assert_eq!(reader.next().await.unwrap(), Some(b"first".as_slice()));
    let given_up = time::timeout(Duration::ZERO, reader.next()).await;
    assert!(given_up.is_err());
    let write = async {
        pipe.write_all(b"ond\n").await.unwrap();
        pipe.write_all(&long).await.unwrap();
        pipe.write_all(b"\n").await.unwrap();
        drop(pipe);
    };
    let read = async {
        assert_eq!(reader.next().await.unwrap(), Some(b"second".as_slice()));
        assert_eq!(reader.next().await.unwrap(), Some(long.as_slice()));
        assert_eq!(reader.next().await.unwrap(), None);
        assert!(reader.ended());
    };
    tokio::join!(write, read);
}
