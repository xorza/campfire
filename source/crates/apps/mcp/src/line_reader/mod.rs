use std::future;
use std::io;

use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

/// The lines of a pipe as bytes, of a bounded length, so a line that is no UTF-8 reads as any
/// other (02-engine-core.md, A game's output is read as bytes). `next` is cancel safe: the part
/// of a line it read stays in `line`.
#[derive(Debug)]
pub(crate) struct LineReader<R> {
    reader: BufReader<R>,
    line: Vec<u8>,
    line_len: usize,
    /// `line` holds the line `next` gave last, which its next call clears.
    given: bool,
    ended: bool,
}

/// Why a pipe gives no more lines.
#[derive(Debug, Error)]
pub(crate) enum LineError {
    #[error("the pipe does not read")]
    Read(#[from] io::Error),
    #[error("a line passed {limit} bytes")]
    TooLong { limit: usize },
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    /// The lines of `pipe`, each of `line_len` bytes at most.
    pub(crate) fn new(pipe: R, line_len: usize) -> Self {
        Self {
            reader: BufReader::new(pipe),
            line: Vec::new(),
            line_len,
            given: false,
            ended: false,
        }
    }

    /// Whether the pipe ended or failed, after which `next` gives no line.
    pub(crate) const fn ended(&self) -> bool {
        self.ended
    }

    /// The next line, as `next` gives it, and no answer from a reader that ended: the form a
    /// wait on several pipes takes, which goes on with the others.
    pub(crate) async fn next_or_never(&mut self) -> Result<Option<&[u8]>, LineError> {
        if self.ended {
            return future::pending().await;
        }
        self.next().await
    }

    /// The next line without its end, and none at the pipe's end, where a last line needs no
    /// end; a line past the bound or a read that fails ends the reader.
    pub(crate) async fn next(&mut self) -> Result<Option<&[u8]>, LineError> {
        if self.given {
            self.line.clear();
            self.given = false;
        }
        while !self.ended {
            let read = match self.reader.fill_buf().await {
                Ok(read) => read,
                Err(error) => {
                    self.ended = true;
                    return Err(error.into());
                }
            };
            let end = read.iter().position(|&byte| byte == b'\n');
            let part = end.unwrap_or(read.len());
            if self.line.len() + part > self.line_len {
                self.ended = true;
                return Err(LineError::TooLong {
                    limit: self.line_len,
                });
            }
            self.line.extend_from_slice(&read[..part]);
            let pipe_ended = read.is_empty();
            self.reader.consume(part + usize::from(end.is_some()));
            if end.is_some() {
                self.given = true;
                return Ok(Some(&self.line));
            }
            if pipe_ended {
                self.ended = true;
                if !self.line.is_empty() {
                    self.given = true;
                    return Ok(Some(&self.line));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
