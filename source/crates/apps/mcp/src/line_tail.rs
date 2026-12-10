use std::collections::VecDeque;

/// The last lines of a stream, which a failure names.
#[derive(Debug)]
pub(crate) struct LineTail {
    lines: VecDeque<String>,
    most: usize,
}

impl LineTail {
    /// A tail of at most `most` lines.
    pub(crate) fn new(most: usize) -> Self {
        Self {
            lines: VecDeque::with_capacity(most),
            most,
        }
    }

    /// Takes `line`, and drops the oldest line past the most.
    pub(crate) fn push(&mut self, line: &str) {
        if self.lines.len() == self.most {
            self.lines.pop_front();
        }
        self.lines.push_back(line.to_owned());
    }

    /// Its lines, the oldest first, a line each.
    pub(crate) fn text(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(String::as_str).collect();
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_keeps_its_last_lines_in_order() {
        let mut tail = LineTail::new(2);
        assert_eq!(tail.text(), "");
        tail.push("a");
        assert_eq!(tail.text(), "a");
        tail.push("b");
        tail.push("c");
        assert_eq!(tail.text(), "b\nc");
    }
}
