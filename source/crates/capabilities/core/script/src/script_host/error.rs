use rhai::{Dynamic, EvalAltResult, ParseError, Position, Variant};
use thiserror::Error;

/// Why a script does not compile. Scripts come from packages, so it is an expected failure.
#[derive(Debug, Error)]
#[error("script does not compile")]
pub struct CompileError(#[source] pub ParseError);

/// Why a call failed. Scripts come from packages, so each is an expected failure; a failed call
/// changes nothing.
#[derive(Debug, Error)]
pub enum ScriptError {
    /// The call ran past the operation limit of one call.
    #[error("script call over its operation limit")]
    CallLimit,
    /// The call ran past what its budget had left, or found it spent.
    #[error("script call over the tick's operation budget")]
    TickBudget,
    /// A value raised and not caught: an API's error, such as a `NumError`, or a script's own
    /// `throw`.
    #[error("script call raised {:?}", .0.0)]
    Raised(Raised),
    /// Any other failure Rhai reports, such as an integer overflow, a limit of depth or size, a
    /// missing function or a wrong type: Rhai's error as it came, which gives its message and
    /// position only when it is reported.
    #[error("script call failed")]
    Runtime(#[source] Box<EvalAltResult>),
}

impl ScriptError {
    /// The case of `error`, which a call returned: the cases a caller tells apart by what the
    /// innermost error of a function call's chain is, a raised value moved out of it.
    pub(crate) fn from_eval(error: Box<EvalAltResult>) -> Self {
        match error.unwrap_inner() {
            EvalAltResult::ErrorTooManyOperations(_) => Self::CallLimit,
            // The progress callback ends a call past its limit by its native work with `true`.
            EvalAltResult::ErrorTerminated(token, _) if token.as_bool() == Ok(true) => {
                Self::CallLimit
            }
            EvalAltResult::ErrorTerminated(..) => Self::TickBudget,
            EvalAltResult::ErrorRuntime(..) => Self::Raised(Raised::take(*error)),
            _ => Self::Runtime(error),
        }
    }
}

/// A value a call raised. An API raises its own error type with `error`, which its caller takes
/// back with `get`.
#[derive(Debug)]
pub struct Raised(pub(crate) Dynamic);

impl Raised {
    /// The error a registered function returns to raise `value`.
    pub fn error<T: Variant + Clone>(value: T) -> EvalAltResult {
        EvalAltResult::ErrorRuntime(Dynamic::from(value), Position::NONE)
    }

    /// The raised value as a `T`, when it is one.
    pub fn get<T: Variant + Clone>(&self) -> Option<T> {
        self.0.read_lock::<T>().as_deref().cloned()
    }

    /// The value `error` raised, at the end of its chain of function calls.
    fn take(mut error: EvalAltResult) -> Self {
        loop {
            match error {
                EvalAltResult::ErrorInFunctionCall(.., inner, _)
                | EvalAltResult::ErrorInModule(.., inner, _) => error = *inner,
                EvalAltResult::ErrorRuntime(value, _) => return Self(value),
                other => unreachable!("a chain that ends in a raised value, not {other:?}"),
            }
        }
    }
}

/// Why `Num` arithmetic in a script failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumError {
    /// The result is beyond a `Num`, or divides by zero.
    Overflow,
    /// An integer beyond a `Num`, which reaches 2³⁹.
    IntegerBeyondNum,
    /// `clamp` with a low bound above the high one.
    ClampBounds,
    /// A coordinate of `vector`, or a second number of a call, that is neither a `Num` nor an
    /// integer.
    NotNumber,
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use rhai::ParseErrorType;

    use crate::script_host::error::CompileError;

    /// A name a script uses that nothing defines before it, which fails its compile.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Undefined<'a> {
        Variable(&'a str),
        Module(&'a str),
    }

    impl CompileError {
        /// The name the script uses and nothing defines, when that fails its compile.
        pub fn undefined(&self) -> Option<Undefined<'_>> {
            match &*self.0.0 {
                ParseErrorType::VariableUndefined(name) => Some(Undefined::Variable(name)),
                ParseErrorType::ModuleUndefined(name) => Some(Undefined::Module(name)),
                _ => None,
            }
        }
    }
}
