// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Env files, in the dotenv syntax as python-dotenv reads it, with its `${NAME}`
//! interpolation

use std::collections::BTreeMap;

/// The part of an env file's text still to be read
// `'a`: what it reads is borrowed from the file's text, not copied
struct Reader<'a> {
    rest: &'a str,
}

/// Reads the keys of an env file, in their order; a key without `=` has no value. The
/// `${NAME}` and `${NAME:-default}` of a value are filled from the file's earlier keys over
/// the environment's variables
pub fn parse(text: &str, environment: &BTreeMap<String, String>) -> Vec<(String, Option<String>)> {
    let mut reader = Reader { rest: text };
    let mut values: Vec<(String, Option<String>)> = Vec::new();
    while !reader.rest.is_empty() {
        let Some((key, value)) = reader.read_binding() else {
            continue;
        };
        // interpolated as it is read, so that only the keys before it can fill it
        let value = value.map(|value| interpolate(&value, &values, environment));
        match values.iter_mut().find(|(name, _)| *name == key) {
            Some(entry) => entry.1 = value,
            None => values.push((key, value)),
        }
    }
    values
}

impl<'a> Reader<'a> {
    /// Reads the next key and its value, or nothing of a blank, comment or malformed line
    fn read_binding(&mut self) -> Option<(String, Option<String>)> {
        self.take_while(char::is_whitespace);
        if self.rest.is_empty() {
            return None;
        }
        match self.read_statement() {
            Ok(binding) => binding,
            Err(()) => {
                self.skip_line();
                None
            }
        }
    }

    /// Reads a line's `export KEY=value # comment`, of which all but the key may be left out
    fn read_statement(&mut self) -> Result<Option<(String, Option<String>)>, ()> {
        self.skip_export();
        let key = self.read_key()?;
        self.skip_spaces();
        let value = self.read_assigned_value()?;
        self.skip_line_tail()?;
        Ok(key.map(|key| (key, value)))
    }

    /// Passes over a leading `export`
    fn skip_export(&mut self) {
        if let Some(after) = self.rest.strip_prefix("export")
            && after.starts_with(is_inline_space)
        {
            self.rest = after;
            self.skip_spaces();
        }
    }

    /// Reads the key; none of a comment
    fn read_key(&mut self) -> Result<Option<String>, ()> {
        match self.rest.chars().next() {
            Some('#') => Ok(None),
            Some('\'') => Ok(Some(self.read_quoted('\'')?.to_owned())),
            _ => {
                let key = self.take_while(|c| c != '=' && c != '#' && !c.is_whitespace());
                if key.is_empty() {
                    return Err(());
                }
                Ok(Some(key.to_owned()))
            }
        }
    }

    /// Reads the value that follows an `=`; none where there is no `=`
    fn read_assigned_value(&mut self) -> Result<Option<String>, ()> {
        let Some(after) = self.rest.strip_prefix('=') else {
            return Ok(None);
        };
        self.rest = after;
        self.skip_spaces();
        Ok(Some(self.read_value()?))
    }

    /// Passes over what may end a line, a comment among it; an error if more follows
    fn skip_line_tail(&mut self) -> Result<(), ()> {
        self.skip_spaces();
        if self.rest.starts_with('#') {
            self.take_while(|c| c != '\r' && c != '\n');
        }
        if !(self.rest.is_empty() || self.rest.starts_with(['\r', '\n'])) {
            return Err(());
        }
        Ok(())
    }

    /// Reads a value, quoted or not
    fn read_value(&mut self) -> Result<String, ()> {
        match self.rest.chars().next() {
            Some(quote @ '\'') => Ok(unescape(self.read_quoted(quote)?, false)),
            Some(quote @ '"') => Ok(unescape(self.read_quoted(quote)?, true)),
            None | Some('\r' | '\n') => Ok(String::new()),
            _ => {
                let line = self.take_while(|c| c != '\r' && c != '\n');
                Ok(strip_comment(line).trim_end().to_owned())
            }
        }
    }

    /// Reads a quoted string, its backslashed quotes included as they are written
    fn read_quoted(&mut self, quote: char) -> Result<&'a str, ()> {
        let body = &self.rest[1..];
        let mut escaped = false;
        for (index, c) in body.char_indices() {
            if c == quote && !escaped {
                self.rest = &body[index + 1..];
                return Ok(&body[..index]);
            }
            escaped = c == '\\' && !escaped;
        }
        Err(())
    }

    /// Passes over the rest of the line and the character that ends it
    fn skip_line(&mut self) {
        self.take_while(|c| c != '\r' && c != '\n');
        let mut chars = self.rest.chars();
        chars.next();
        self.rest = chars.as_str();
    }

    /// Passes over the spaces, but no end of a line
    fn skip_spaces(&mut self) {
        self.take_while(is_inline_space);
    }

    /// Takes the text up to the first character that `accepts` refuses
    // `impl Fn`: any test of a character, such as a closure
    fn take_while(&mut self, accepts: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !accepts(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }
}

/// The value with its `${NAME}` and `${NAME:-default}` filled in
fn interpolate(
    value: &str,
    values: &[(String, Option<String>)],
    environment: &BTreeMap<String, String>,
) -> String {
    let mut result = String::new();
    let mut rest = value;
    while let Some(start) = rest.find("${") {
        let body = &rest[start + 2..];
        let name_end = body.find(['}', ':']).unwrap_or(body.len());
        let (name, after) = body.split_at(name_end);
        let parsed = split_reference_end(after);
        let Some((default, after)) = parsed else {
            result.push_str(&rest[..start + 2]);
            rest = body;
            continue;
        };
        result.push_str(&rest[..start]);
        match values.iter().find(|(key, _)| key == name) {
            Some((_, found)) => result.push_str(found.as_deref().unwrap_or("")),
            None => {
                let variable = environment.get(name).map(String::as_str);
                result.push_str(variable.or(default).unwrap_or(""));
            }
        }
        rest = after;
    }
    result.push_str(rest);
    result
}

/// The default, if any, of what follows a reference's name, `}` or `:-default}`, and the
/// text after it; none if neither
fn split_reference_end(after_name: &str) -> Option<(Option<&str>, &str)> {
    if let Some(after) = after_name.strip_prefix('}') {
        return Some((None, after));
    }
    let (default, after) = after_name.strip_prefix(":-")?.split_once('}')?;
    Some((Some(default), after))
}

/// Whether it is a space within a line
fn is_inline_space(c: char) -> bool {
    c.is_whitespace() && c != '\r' && c != '\n'
}

/// Drops a comment, which whitespace sets apart from an unquoted value
fn strip_comment(line: &str) -> &str {
    let mut after_space = None;
    for (index, c) in line.char_indices() {
        if c == '#'
            && let Some(start) = after_space
        {
            return &line[..start];
        }
        if c.is_whitespace() {
            after_space.get_or_insert(index);
        } else {
            after_space = None;
        }
    }
    line
}

/// The quoted value with its escapes replaced by what they stand for
fn unescape(value: &str, is_double_quoted: bool) -> String {
    let mut result = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            result.push(c);
            continue;
        }
        let replacement = match chars.peek() {
            Some(&next) => escaped_character(next, is_double_quoted),
            None => None,
        };
        match replacement {
            Some(replacement) => {
                chars.next();
                result.push(replacement);
            }
            None => result.push(c),
        }
    }
    result
}

/// What a backslash and the character stand for, if they are an escape
fn escaped_character(next: char, is_double_quoted: bool) -> Option<char> {
    match next {
        '\\' => Some('\\'),
        '\'' => Some('\''),
        '"' if is_double_quoted => Some('"'),
        'a' if is_double_quoted => Some('\u{7}'),
        'b' if is_double_quoted => Some('\u{8}'),
        'f' if is_double_quoted => Some('\u{c}'),
        'n' if is_double_quoted => Some('\n'),
        'r' if is_double_quoted => Some('\r'),
        't' if is_double_quoted => Some('\t'),
        'v' if is_double_quoted => Some('\u{b}'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys and values read of the text
    fn read(text: &str) -> Vec<(String, Option<String>)> {
        parse(text, &BTreeMap::from([("HOME".into(), "/home/a".into())]))
    }

    #[test]
    fn reads_quotes_comments_exports_and_interpolation() {
        let text = concat!(
            "# a comment\n",
            "export QRACE_BACKEND_A=1 # trailing\n",
            "QRACE_BACKEND_B='x # y'\n",
            "QRACE_BACKEND_C=\"a\\nb\"\n",
            "QRACE_BACKEND_D=${HOME}/${QRACE_BACKEND_A}/${NONE:-z}#not-a-comment\n",
            "BARE\n",
            "QRACE_BACKEND_E=\n",
            "QRACE_BACKEND_F=\"two\nlines\"\n",
            "bad line here\n",
            "QRACE_BACKEND_G = spaced value  \n",
        );

        let got: Vec<(String, Option<String>)> = read(text);

        let want = [
            ("QRACE_BACKEND_A", Some("1")),
            ("QRACE_BACKEND_B", Some("x # y")),
            ("QRACE_BACKEND_C", Some("a\nb")),
            ("QRACE_BACKEND_D", Some("/home/a/1/z#not-a-comment")),
            ("BARE", None),
            ("QRACE_BACKEND_E", Some("")),
            ("QRACE_BACKEND_F", Some("two\nlines")),
            ("QRACE_BACKEND_G", Some("spaced value")),
        ]
        .map(|(key, value)| (key.to_owned(), value.map(str::to_owned)));
        assert_eq!(got, want);
    }
}
