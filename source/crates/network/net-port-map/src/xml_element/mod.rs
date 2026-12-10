/// An element of the XML documents a UPnP router serves, as the map reads them: its local name,
/// with no prefix, as UPnP's documents name each element in one namespace; its text, each run
/// of text but one of white space alone and each CDATA section of its own, in order; and its
/// child elements. An attribute, a comment, a processing instruction and a declaration hold
/// nothing the map reads, and are passed over. A router's reply is untrusted: a document reads
/// only within `MAX_DEPTH` and `MAX_ELEMENTS`, of UTF-8 and the five entities and character
/// references of XML alone, and with no internal subset of its `DOCTYPE`, which would declare
/// entities of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XmlElement {
    name: String,
    text: Option<String>,
    children: Vec<Self>,
}

/// The deepest nesting of a router's document the map reads, as `igd-next` bounded it.
const MAX_DEPTH: usize = 64;

/// The most elements of a router's document the map reads: far past any description's.
const MAX_ELEMENTS: usize = 1 << 16;

impl XmlElement {
    /// The document `body` holds: its one root element; none for a document that is no XML
    /// within the bounds.
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let text = str::from_utf8(body).ok()?;
        Reader {
            rest: text,
            open: Vec::new(),
            elements: 0,
        }
        .document()
    }

    /// Its child elements of the local name `name`, in order.
    pub(crate) fn children<'e>(&'e self, name: &'e str) -> impl Iterator<Item = &'e Self> + 'e {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// Its first child element of the local name `name`.
    pub(crate) fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Its first child element of the local name `name`, taken out of it.
    pub(crate) fn take_child(&mut self, name: &str) -> Option<Self> {
        let at = self.children.iter().position(|child| child.name == name)?;
        Some(self.children.remove(at))
    }

    /// Its text; none when it holds none.
    pub(crate) fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The text of its child element `name`, as `child` finds it.
    pub(crate) fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name)?.text()
    }

    /// Writes `text` into `out` as XML's text or an attribute's value, its markup escaped.
    pub(crate) fn escape(text: &str, out: &mut String) {
        for character in text.chars() {
            match character {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                other => out.push(other),
            }
        }
    }
}

/// A document as it is read: what is left of it, the elements open, innermost last, and how
/// many it read.
#[derive(Debug)]
struct Reader<'a> {
    rest: &'a str,
    open: Vec<Open>,
    elements: usize,
}

/// What a markup read: nothing of the tree but a tag that opened or closed an element inside
/// the root, or the root, closed.
#[derive(Debug)]
enum Markup {
    Read,
    Root(XmlElement),
}

/// An element whose end is not read yet: its name as written, prefix and all, and itself.
#[derive(Debug)]
struct Open {
    written: String,
    element: XmlElement,
}

impl Reader<'_> {
    /// The document's root, once every element it opened closed.
    fn document(mut self) -> Option<XmlElement> {
        let mut root = None;
        loop {
            let Some(at) = self.rest.find('<') else {
                let text = self.rest;
                self.rest = "";
                self.text(text)?;
                break;
            };
            let (text, markup) = self.rest.split_at(at);
            self.text(text)?;
            self.rest = markup;
            if let Markup::Root(closed) = self.markup()? {
                // A second root is no document.
                if root.replace(closed).is_some() {
                    return None;
                }
            }
        }
        if !self.open.is_empty() {
            return None;
        }
        root
    }

    /// Reads the run of text `text` into the open element; outside every element, only white
    /// space.
    fn text(&mut self, text: &str) -> Option<()> {
        let blank = text.chars().all(char::is_whitespace);
        match self.open.last_mut() {
            Some(_) if blank => Some(()),
            Some(open) => {
                let decoded = Self::decoded(text)?;
                open.element
                    .text
                    .get_or_insert_with(String::new)
                    .push_str(&decoded);
                Some(())
            }
            None => blank.then_some(()),
        }
    }

    /// Reads the markup at the start of what is left; none for what breaks XML or its bounds.
    fn markup(&mut self) -> Option<Markup> {
        let rest = self.rest;
        if let Some(after) = rest.strip_prefix("<!--") {
            let end = after.find("-->")?;
            self.rest = &after[end + 3..];
        } else if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let end = after.find("]]>")?;
            let open = self.open.last_mut()?;
            open.element
                .text
                .get_or_insert_with(String::new)
                .push_str(&after[..end]);
            self.rest = &after[end + 3..];
        } else if let Some(after) = rest.strip_prefix("<?") {
            let end = after.find("?>")?;
            self.rest = &after[end + 2..];
        } else if let Some(after) = rest.strip_prefix("<!DOCTYPE") {
            let end = after.find('>')?;
            if after[..end].contains('[') {
                return None;
            }
            self.rest = &after[end + 1..];
        } else if let Some(after) = rest.strip_prefix("</") {
            let end = after.find('>')?;
            let written = after[..end].trim_end();
            self.rest = &after[end + 1..];
            let open = self.open.pop()?;
            if open.written != written {
                return None;
            }
            return Some(self.close(open.element));
        } else {
            let end = Self::tag_end(rest)?;
            let tag = &rest[1..end];
            self.rest = &rest[end + 1..];
            let (tag, empty) = match tag.strip_suffix('/') {
                Some(tag) => (tag, true),
                None => (tag, false),
            };
            let written = tag.split(char::is_whitespace).next()?;
            let starts = written
                .chars()
                .next()
                .is_some_and(|first| first.is_alphabetic() || first == '_' || first == ':');
            if !starts || written.contains(['<', '&', '"', '\'', '=']) {
                return None;
            }
            self.elements += 1;
            if self.elements > MAX_ELEMENTS {
                return None;
            }
            let element = XmlElement {
                name: written.rsplit(':').next()?.to_owned(),
                text: None,
                children: Vec::new(),
            };
            if empty {
                return Some(self.close(element));
            }
            if self.open.len() == MAX_DEPTH {
                return None;
            }
            self.open.push(Open {
                written: written.to_owned(),
                element,
            });
        }
        Some(Markup::Read)
    }

    /// Gives `element`, read whole, to the element open around it; itself when it is the root.
    fn close(&mut self, element: XmlElement) -> Markup {
        match self.open.last_mut() {
            Some(parent) => {
                parent.element.children.push(element);
                Markup::Read
            }
            None => Markup::Root(element),
        }
    }

    /// Where the tag at the start of `rest` ends: its first `>` out of an attribute's quotes.
    fn tag_end(rest: &str) -> Option<usize> {
        let mut quote = None;
        for (at, byte) in rest.bytes().enumerate() {
            match quote {
                Some(open) if byte == open => quote = None,
                Some(_) => {}
                None if byte == b'"' || byte == b'\'' => quote = Some(byte),
                None if byte == b'>' => return Some(at),
                None => {}
            }
        }
        None
    }

    /// `text` with its entities and character references replaced; none for another entity, or
    /// a reference to no character.
    fn decoded(text: &str) -> Option<String> {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('&') {
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let end = after.find(';')?;
            let entity = &after[..end];
            let character = match entity {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let number = entity.strip_prefix('#')?;
                    let code = match number.strip_prefix('x') {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            out.push(character);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Some(out)
    }
}

#[cfg(test)]
mod tests;
