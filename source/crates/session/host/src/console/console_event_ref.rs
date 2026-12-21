use campfire_codec::Json;
use campfire_console::EventLevel;
use campfire_log::{LogLevel, LogRecord, LogValue};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

/// An event of the log as its console line writes it, borrowing its record, so no map is built
/// and no text copied: the line reads as `Output::Event` of the record's `ConsoleEvent`, its
/// message and its tick apart from its other fields, a message of text and a tick of no sign,
/// the last field of a name standing for it, as a map of the fields keeps the last.
#[derive(Debug, Serialize)]
pub(crate) struct ConsoleEventRef<'r> {
    level: EventLevel,
    target: &'r str,
    tick: Option<u64>,
    message: Option<&'r str>,
    fields: EventFields<'r>,
}

/// The fields of an event but its message and its tick, when they stand apart.
#[derive(Debug)]
struct EventFields<'r> {
    fields: &'r [(&'static str, LogValue)],
    message: bool,
    tick: bool,
}

/// A field's value, as `FieldValue` writes it.
#[derive(Debug)]
struct FieldRef<'r>(&'r LogValue);

impl<'r> ConsoleEventRef<'r> {
    /// The event of `record`.
    pub(crate) fn of(record: &'r LogRecord) -> Self {
        let last = |name: &str| {
            (record.fields.iter().rev())
                .find(|(field, _)| *field == name)
                .map(|(_, value)| value)
        };
        let message = match last("message") {
            Some(LogValue::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        let tick = match last("tick") {
            Some(&LogValue::Unsigned(tick)) => Some(tick),
            Some(&LogValue::Integer(tick)) => u64::try_from(tick).ok(),
            _ => None,
        };
        Self {
            level: match record.level {
                LogLevel::Trace => EventLevel::Trace,
                LogLevel::Debug => EventLevel::Debug,
                LogLevel::Info => EventLevel::Info,
                LogLevel::Warn => EventLevel::Warn,
                LogLevel::Error => EventLevel::Error,
            },
            target: record.target,
            tick,
            message,
            fields: EventFields {
                fields: &record.fields,
                message: message.is_some(),
                tick: tick.is_some(),
            },
        }
    }

    /// The event's line of the console, with its newline.
    pub(crate) fn line(&self) -> String {
        /// `Output::Event`'s shape, a map of its one variant's name.
        #[derive(Serialize)]
        struct EventLine<'a, 'r> {
            event: &'a ConsoleEventRef<'r>,
        }
        let mut line = Json::write(&EventLine { event: self });
        line.push('\n');
        line
    }
}

impl Serialize for EventFields<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let apart =
            |name: &str| (self.message && name == "message") || (self.tick && name == "tick");
        let mut map = serializer.serialize_map(None)?;
        for (name, value) in self.fields {
            if !apart(name) {
                map.serialize_entry(name, &FieldRef(value))?;
            }
        }
        map.end()
    }
}

impl Serialize for FieldRef<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            &LogValue::Bool(value) => serializer.serialize_bool(value),
            &LogValue::Integer(value) => serializer.serialize_i64(value),
            &LogValue::Unsigned(value) => serializer.serialize_u64(value),
            &LogValue::Float(value) => serializer.serialize_f64(value),
            LogValue::Text(text) => serializer.serialize_str(text),
        }
    }
}
