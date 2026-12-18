use crate::line_reader::LineError;

/// What a build's wait hears: a line of cargo's output, the end of one of its pipes, or its
/// cancel.
#[derive(Debug)]
pub(crate) enum BuildEvent {
    Line(String),
    PipeEnded,
    PipeFailed(LineError),
    Cancelled,
}
