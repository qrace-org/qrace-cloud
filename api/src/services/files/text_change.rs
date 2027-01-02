// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! A change to a text, as the editor of the pages writes it.

use serde::{Deserialize, Serialize};

use super::error::FileError;

/// A change to a text, from its start to its end, in the JSON of CodeMirror's `ChangeSet`.
///
/// `[3, [1, "b"], 2]` keeps three letters, puts `b` in place of the next one, and keeps the last two. Letters are counted as
/// JavaScript does, in units of UTF-16.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TextChange(Vec<Section>);

/// What becomes of the next letters of a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Section {
    /// So many stay.
    Kept(usize),
    /// The first part says how many go, and the others are the lines that come in their place.
    Replaced(Vec<Part>),
}

/// A part of a section that replaces letters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Part {
    Length(usize),
    Line(String),
}

impl TextChange {
    /// The change that makes one text of another. What both begin and end with is kept, so that whoever writes there is not
    /// disturbed.
    #[must_use]
    pub fn between(before: &str, after: &str) -> Self {
        let start = count_common_start(before, after);
        let end = count_common_end(&before[start..], &after[start..]);
        let deleted = count_units(&before[start..before.len() - end]);
        let inserted = &after[start..after.len() - end];
        let mut replacement = vec![Part::Length(deleted)];
        if !inserted.is_empty() {
            let lines = inserted.split('\n');
            replacement.extend(lines.map(|line| Part::Line(line.to_owned())));
        }
        let mut sections = vec![
            Section::Kept(count_units(&before[..start])),
            Section::Replaced(replacement),
            Section::Kept(count_units(&before[before.len() - end..])),
        ];
        sections.retain(|section| *section != Section::Kept(0));
        Self(sections)
    }

    /// Makes the change to a text.
    ///
    /// # Errors
    ///
    /// Fails if it was made to a text of another length, or cuts a letter in two.
    pub fn apply(&self, text: &str) -> Result<String, FileError> {
        let before: Vec<u16> = text.encode_utf16().collect();
        let mut after = Vec::with_capacity(before.len());
        let mut rest = before.as_slice();
        for section in &self.0 {
            match section {
                Section::Kept(length) => after.extend_from_slice(take(&mut rest, *length)?),
                Section::Replaced(parts) => {
                    let (deleted, lines) = read_replacement(parts)?;
                    take(&mut rest, deleted)?;
                    after.extend(lines.join("\n").encode_utf16());
                }
            }
        }
        if !rest.is_empty() {
            return Err(misfit());
        }
        String::from_utf16(&after).map_err(|_| misfit())
    }
}

/// Takes the next letters of a text.
fn take<'a>(rest: &mut &'a [u16], length: usize) -> Result<&'a [u16], FileError> {
    let (taken, left) = rest.split_at_checked(length).ok_or_else(misfit)?;
    *rest = left;
    Ok(taken)
}

/// How many letters a section deletes, and the lines that it puts there.
fn read_replacement(parts: &[Part]) -> Result<(usize, Vec<&str>), FileError> {
    let Some((Part::Length(deleted), others)) = parts.split_first() else {
        return Err(misfit());
    };
    let mut lines = Vec::new();
    for part in others {
        match part {
            Part::Line(line) => lines.push(line.as_str()),
            Part::Length(_) => return Err(misfit()),
        }
    }
    Ok((*deleted, lines))
}

/// The bytes that two texts both begin with, in whole letters.
fn count_common_start(one: &str, other: &str) -> usize {
    let pairs = one.chars().zip(other.chars());
    pairs
        .take_while(|(one, other)| one == other)
        .map(|(letter, _)| letter.len_utf8())
        .sum()
}

/// The bytes that two texts both end with, in whole letters.
fn count_common_end(one: &str, other: &str) -> usize {
    let pairs = one.chars().rev().zip(other.chars().rev());
    pairs
        .take_while(|(one, other)| one == other)
        .map(|(letter, _)| letter.len_utf8())
        .sum()
}

/// The length of a text in JavaScript.
fn count_units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The error of a change that was not made to the text.
fn misfit() -> FileError {
    FileError::Invalid("the change does not fit the file".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> TextChange {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_change_of_the_editor_is_made() {
        // What CodeMirror writes for an insertion of two lines, and of a letter at the end.
        let change = read(r#"[1,[1,"x","y"],3,[0,"z"]]"#);

        assert_eq!(change.apply("ab\ncd").unwrap(), "ax\ny\ncdz");
        assert_eq!(read("[1,[1],3]").apply("ab\ncd").unwrap(), "a\ncd");
    }

    #[test]
    fn letters_are_counted_as_in_javascript() {
        assert_eq!(read(r#"[2,[1,"π"]]"#).apply("😀b").unwrap(), "😀π");
        assert!(read(r#"[1,[1],1]"#).apply("😀b").is_err());
    }

    #[test]
    fn a_change_to_another_text_is_refused() {
        for json in ["[3]", "[1]", r#"[2,[1,"a"]]"#, r#"[2,["a"]]"#, "[2,[0,1]]"] {
            assert!(read(json).apply("ab").is_err(), "{json}");
        }
    }

    #[test]
    fn the_change_between_two_texts_leads_from_one_to_the_other() {
        for (before, after) in [
            ("", "h q;"),
            ("h q;", ""),
            ("aaa", "aa"),
            ("h q;\nx q;", "h q;\ny q;\nx q;"),
            ("a😀b", "a😁b"),
            ("same", "same"),
        ] {
            let change = TextChange::between(before, after);
            assert_eq!(change.apply(before).unwrap(), after, "{change:?}");
        }
        let change = TextChange::between("abc", "axc");
        assert_eq!(serde_json::to_string(&change).unwrap(), r#"[1,[1,"x"],1]"#);
    }
}
