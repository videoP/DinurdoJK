//! Shared lexical cursor for COM-style asset definition files.

#[derive(Clone, Copy)]
pub(crate) enum ComFileKind {
    Saber,
    Vehicle,
}

impl ComFileKind {
    fn name(self) -> &'static str {
        match self {
            Self::Saber => "saber",
            Self::Vehicle => "vehicle",
        }
    }

    fn error(self, message: &str) -> String {
        format!("{message} in {} file", self.name())
    }
}

/// Small safe equivalent of the COM_ParseExt behavior needed by `.sab`, `.veh` and `.vwp` files.
// Preserve the caller-specific diagnostic strings and cursor semantics.
pub(crate) struct ComParser<'a> {
    data: &'a [u8],
    cursor: usize,
    kind: ComFileKind,
}

impl<'a> ComParser<'a> {
    pub(crate) fn new(data: &'a [u8], kind: ComFileKind) -> Self {
        Self { data, cursor: 0, kind }
    }

    pub(crate) fn token(&mut self, allow_line_breaks: bool) -> Result<Option<String>, String> {
        loop {
            let mut crossed_line = false;
            while self.cursor < self.data.len() && self.data[self.cursor] <= b' ' {
                if self.data[self.cursor] == b'\n' {
                    crossed_line = true;
                }
                self.cursor += 1;
            }
            if crossed_line && !allow_line_breaks {
                return Ok(None);
            }
            if self.cursor >= self.data.len() || self.data[self.cursor] == 0 {
                return Ok(None);
            }

            if self.starts_with(b"//") {
                self.skip_rest_of_line();
                if !allow_line_breaks {
                    return Ok(None);
                }
                continue;
            }
            if self.starts_with(b"/*") {
                self.cursor += 2;
                while self.cursor + 1 < self.data.len() && !self.starts_with(b"*/") {
                    self.cursor += 1;
                }
                if self.cursor + 1 >= self.data.len() {
                    return Err(self.kind.error("unterminated block comment"));
                }
                self.cursor += 2;
                continue;
            }
            break;
        }

        if self.data[self.cursor] == b'"' {
            self.cursor += 1;
            let start = self.cursor;
            while self.cursor < self.data.len()
                && self.data[self.cursor] != b'"'
                && self.data[self.cursor] != 0
            {
                self.cursor += 1;
            }
            if self.cursor >= self.data.len() || self.data[self.cursor] != b'"' {
                return Err(self.kind.error("unterminated quoted string"));
            }
            let token = self.ascii_token(&self.data[start..self.cursor])?;
            self.cursor += 1;
            return Ok(Some(token));
        }

        if matches!(self.data[self.cursor], b'{' | b'}') {
            let token = (self.data[self.cursor] as char).to_string();
            self.cursor += 1;
            return Ok(Some(token));
        }

        let start = self.cursor;
        while self.cursor < self.data.len()
            && self.data[self.cursor] > b' '
            && !matches!(self.data[self.cursor], b'{' | b'}')
        {
            if self.starts_with(b"//") || self.starts_with(b"/*") {
                break;
            }
            self.cursor += 1;
        }
        if self.cursor == start {
            return Err(format!("empty {} token", self.kind.name()));
        }
        Ok(Some(self.ascii_token(&self.data[start..self.cursor])?))
    }

    pub(crate) fn skip_rest_of_line(&mut self) {
        while self.cursor < self.data.len()
            && self.data[self.cursor] != b'\n'
            && self.data[self.cursor] != 0
        {
            self.cursor += 1;
        }
    }

    fn starts_with(&self, needle: &[u8]) -> bool {
        self.data.get(self.cursor..self.cursor + needle.len()) == Some(needle)
    }

    fn ascii_token(&self, bytes: &[u8]) -> Result<String, String> {
        if !bytes.is_ascii() {
            return Err(format!("{} token is not ASCII", self.kind.name()));
        }
        Ok(String::from_utf8(bytes.to_vec()).expect("ASCII is UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_preserves_line_break_comment_and_brace_rules() {
        for kind in [ComFileKind::Saber, ComFileKind::Vehicle] {
            let mut p = ComParser::new(b"key /*\n comment */ \"two words\"// tail\nnext{value}\nlast", kind);
            assert_eq!(p.token(true).unwrap().as_deref(), Some("key"));
            // A newline inside a block comment alone does not stop a same-line read.
            assert_eq!(p.token(false).unwrap().as_deref(), Some("two words"));
            assert_eq!(p.token(false).unwrap(), None);
            assert_eq!(p.token(true).unwrap().as_deref(), Some("next"));
            assert_eq!(p.token(true).unwrap().as_deref(), Some("{"));
            assert_eq!(p.token(true).unwrap().as_deref(), Some("value"));
            assert_eq!(p.token(true).unwrap().as_deref(), Some("}"));
            assert_eq!(p.token(false).unwrap(), None);
            assert_eq!(p.token(true).unwrap().as_deref(), Some("last"));
            assert_eq!(p.token(true).unwrap(), None);
        }
    }

    #[test]
    fn diagnostics_keep_the_original_file_label() {
        for (kind, label) in [(ComFileKind::Saber, "saber"), (ComFileKind::Vehicle, "vehicle")] {
            assert_eq!(ComParser::new(b"/*", kind).token(true).unwrap_err(), format!("unterminated block comment in {label} file"));
            assert_eq!(ComParser::new(b"\"open", kind).token(true).unwrap_err(), format!("unterminated quoted string in {label} file"));
            assert_eq!(ComParser::new(b"\xff", kind).token(true).unwrap_err(), format!("{label} token is not ASCII"));
        }
    }
}
