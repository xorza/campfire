use std::io::{self, BufRead, BufReader, ErrorKind, Read};

use campfire_threads::{Job, Worker};
use thiserror::Error;

/// The lines of a pipe as bytes, of a bounded length, so a line that is no UTF-8 reads as any
/// other (02-engine-core.md, A game's output is read as bytes). A read blocks until a line is
/// whole, so a pipe is read on a thread of its own.
#[derive(Debug)]
pub(crate) struct LineReader<R> {
    reader: BufReader<R>,
    line: Vec<u8>,
    line_len: usize,
    ended: bool,
}

/// What a pipe's thread gives its sink: a line, the pipe's end, or why it gives no more.
#[derive(Debug)]
pub(crate) enum PipeLine<'a> {
    Line(&'a [u8]),
    Ended,
    Failed(LineError),
}

/// Why a pipe gives no more lines.
#[derive(Debug, Error)]
pub(crate) enum LineError {
    #[error("the pipe does not read")]
    Read(#[from] io::Error),
    #[error("a line passed {limit} bytes")]
    TooLong { limit: usize },
}

impl<R: Read> LineReader<R> {
    /// The lines of `pipe`, each of `line_len` bytes at most.
    pub(crate) fn new(pipe: R, line_len: usize) -> Self {
        Self {
            reader: BufReader::new(pipe),
            line: Vec::new(),
            line_len,
            ended: false,
        }
    }

    /// The next line without its end, and none at the pipe's end, where a last line needs no
    /// end; a line past the bound or a read that fails ends the reader, after which it gives no
    /// line.
    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>, LineError> {
        self.line.clear();
        while !self.ended {
            let read = match self.reader.fill_buf() {
                Ok(read) => read,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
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
                return Ok(Some(&self.line));
            }
            if pipe_ended {
                self.ended = true;
                if !self.line.is_empty() {
                    return Ok(Some(&self.line));
                }
            }
        }
        Ok(None)
    }
}

impl<R: Read + Send + 'static> LineReader<R> {
    /// Reads the pipe on a thread of its own, each line into `sink` until it gives false, then its
    /// end or its failure; the thread is left to the process's exit, as a pipe a process the
    /// child started holds open gives no end (02-engine-core.md, A reader of the standard input
    /// is left to the exit).
    pub(crate) fn read_on_thread(
        mut self,
        mut sink: impl FnMut(PipeLine<'_>) -> bool + Send + 'static,
    ) -> Worker {
        Worker::start_left(Job::ChildPipe, move || {
            loop {
                match self.next() {
                    Ok(Some(line)) => {
                        if !sink(PipeLine::Line(line)) {
                            return;
                        }
                    }
                    Ok(None) => {
                        sink(PipeLine::Ended);
                        return;
                    }
                    Err(error) => {
                        sink(PipeLine::Failed(error));
                        return;
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
