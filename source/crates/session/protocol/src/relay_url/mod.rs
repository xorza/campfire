use std::fmt;
use std::net::Ipv6Addr;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::relay_url::error::RelayUrlError;

pub(crate) mod error;

/// A relay's address as a player or a host writes it, checked where its text enters: `wss://`, a
/// link in TLS, or `ws://`, one in the clear; a host, a name, an IPv4 address or an IPv6 one in
/// brackets; a port, 443 or 80 by the scheme where none is written; and a path, `/` where none
/// is. It keeps its text, which the WebSocket's request names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelayUrl {
    text: String,
    secure: bool,
    /// The host, an IPv6 address without its brackets.
    host: String,
    port: u16,
}

/// The schemes, each with whether it runs in TLS and its port where the text names none.
const SCHEMES: [(&str, bool, u16); 2] = [("wss://", true, 443), ("ws://", false, 80)];

impl RelayUrl {
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether the link runs in TLS.
    pub const fn secure(&self) -> bool {
        self.secure
    }

    /// The host, an IPv6 address without its brackets, as a TLS name and a socket's address take
    /// it.
    pub fn host(&self) -> &str {
        &self.host
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The host and port as the text writes them, which a WebSocket's request names as its
    /// `Host`.
    pub fn authority(&self) -> &str {
        let rest = self.after_scheme();
        &rest[..rest.find('/').unwrap_or(rest.len())]
    }

    /// The path, `/` where the text names none, which a WebSocket's request asks for.
    pub fn path(&self) -> &str {
        let rest = self.after_scheme();
        rest.find('/').map_or("/", |start| &rest[start..])
    }

    /// The text after its scheme.
    fn after_scheme(&self) -> &str {
        let scheme = SCHEMES
            .iter()
            .find(|&&(_, secure, _)| secure == self.secure)
            .expect("a scheme of each kind")
            .0;
        &self.text[scheme.len()..]
    }

    /// The host and port of `authority`, the text between the scheme and the path; `default` the
    /// port where it names none.
    fn read_authority(authority: &str, default: u16) -> Option<(String, u16)> {
        let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
            let (host, rest) = bracketed.split_once(']')?;
            host.parse::<Ipv6Addr>().ok()?;
            (host, rest)
        } else {
            let end = authority.find(':').unwrap_or(authority.len());
            let (host, rest) = authority.split_at(end);
            let named = host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
            (named && !host.is_empty()).then_some((host, rest))?
        };
        let port = match port.strip_prefix(':') {
            Some(digits) => {
                let canonical =
                    !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit());
                canonical.then(|| digits.parse::<u16>().ok()).flatten()?
            }
            None if port.is_empty() => default,
            None => return None,
        };
        Some((host.to_ascii_lowercase(), port))
    }
}

/// A relay's address by its text; an error for a scheme of neither WebSocket, a host of no name
/// or address, a port of no 16 bits or of 0, a user, a query or a fragment, or a space.
impl FromStr for RelayUrl {
    type Err = RelayUrlError;

    fn from_str(text: &str) -> Result<Self, RelayUrlError> {
        let bad = || RelayUrlError {
            text: text.to_owned(),
        };
        let (rest, secure, default) = (SCHEMES.iter())
            .find_map(|&(scheme, secure, port)| {
                text.strip_prefix(scheme).map(|rest| (rest, secure, port))
            })
            .ok_or_else(bad)?;
        if rest.contains(|c: char| c.is_whitespace() || matches!(c, '@' | '?' | '#')) {
            return Err(bad());
        }
        let authority = &rest[..rest.find('/').unwrap_or(rest.len())];
        let (host, port) = Self::read_authority(authority, default).ok_or_else(bad)?;
        Ok(Self {
            text: text.to_owned(),
            secure,
            host,
            port,
        })
    }
}

impl fmt::Display for RelayUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// Its text.
impl Serialize for RelayUrl {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

/// A relay's address by its text, as `from_str` reads it.
impl<'de> Deserialize<'de> for RelayUrl {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
