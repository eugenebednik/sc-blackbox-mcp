// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The SDK's own documents, served by heading.
//!
//! A [`Document`] is the unchanged text of one SDK file. [`Document::headings`] finds its
//! headings and [`Document::section`] returns one section: the heading and everything up to
//! the next heading of the same or a higher level.

/// How a document marks its headings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    /// Markdown with `#` headings.
    Markdown,
    /// Plain text whose sections start with a short line such as `3. Branding and artwork`.
    NumberedText,
    /// A file with no headings, such as a schema file. It is served whole, in parts.
    Whole,
}

/// One SDK document, copied unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The name an agent asks for, such as `telemetry-service`.
    pub id: String,
    /// What the document is, in a few words.
    pub title: String,
    /// The path of the file inside the SDK release.
    pub path: String,
    /// How its headings are marked.
    pub kind: DocKind,
    /// The text, unchanged.
    pub text: String,
}

/// A heading of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 for the document title, 2 for a section, and so on.
    pub level: usize,
    /// The heading text without its marks.
    pub text: String,
    /// The zero-based line the heading is on.
    pub line: usize,
}

impl Document {
    /// A document from static text.
    pub fn new(id: &str, title: &str, path: &str, kind: DocKind, text: &str) -> Self {
        Self {
            id: id.to_owned(),
            title: title.to_owned(),
            path: path.to_owned(),
            kind,
            text: text.to_owned(),
        }
    }

    /// The headings, in order. Lines inside a fenced code block are never headings.
    pub fn headings(&self) -> Vec<Heading> {
        let mut headings = Vec::new();
        let mut in_code = false;
        for (line_number, line) in self.text.lines().enumerate() {
            match self.kind {
                DocKind::Markdown => {
                    if line.trim_start().starts_with("```") {
                        in_code = !in_code;
                        continue;
                    }
                    if in_code {
                        continue;
                    }
                    let level = line.chars().take_while(|c| *c == '#').count();
                    if (1..=6).contains(&level) && line[level..].starts_with(' ') {
                        headings.push(Heading {
                            level,
                            text: line[level..].trim().to_owned(),
                            line: line_number,
                        });
                    }
                }
                DocKind::NumberedText => {
                    if is_numbered_heading(line) {
                        headings.push(Heading {
                            level: 2,
                            text: line.trim().to_owned(),
                            line: line_number,
                        });
                    }
                }
                DocKind::Whole => {}
            }
        }
        headings
    }

    /// The section under the heading at `index` of [`Document::headings`]: the heading line
    /// and every line up to the next heading of the same or a higher level.
    pub fn section(&self, index: usize) -> Option<String> {
        let headings = self.headings();
        let heading = headings.get(index)?;
        let end = headings[index + 1..]
            .iter()
            .find(|next| next.level <= heading.level)
            .map(|next| next.line);
        let lines: Vec<&str> = self.text.lines().collect();
        let end = end.unwrap_or(lines.len());
        Some(lines[heading.line..end].join("\n").trim_end().to_owned())
    }
}

fn is_numbered_heading(line: &str) -> bool {
    let line = line.trim();
    if line.len() > 80 || line.ends_with('.') {
        return false;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && line[digits..].starts_with(". ")
}

/// A heading as an agent can type it: lowercase, words joined by `-`.
pub fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_owned()
}

/// The size of one part of a long text, in characters.
pub const PART_CHARS: usize = 12_000;

/// Cuts a long text into parts of about [`PART_CHARS`] characters at line ends.
/// Returns the 1-based `part` and how many parts there are, or `None` when `part` is out of
/// range.
pub fn part_of(text: &str, part: usize) -> Option<(String, usize)> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in text.split_inclusive('\n') {
        if !current.is_empty() && current.len() + line.len() > PART_CHARS {
            parts.push(std::mem::take(&mut current));
        }
        current.push_str(line);
    }
    if !current.is_empty() || parts.is_empty() {
        parts.push(current);
    }
    let total = parts.len();
    let index = part.checked_sub(1)?;
    parts.into_iter().nth(index).map(|chosen| (chosen, total))
}

/// Like [`part_of`], for a Markdown text: a part ends before a heading when one starts in
/// the second half of the part, so that a section is cut in two only when it must be.
pub fn part_of_markdown(text: &str, part: usize) -> Option<(String, usize)> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    // Where the last heading in the second half of `current` starts.
    let mut last_heading: Option<usize> = None;
    let mut fenced = false;
    for line in text.split_inclusive('\n') {
        if !current.is_empty() && current.len() + line.len() > PART_CHARS {
            let rest = last_heading
                .take()
                .map(|at| current.split_off(at))
                .unwrap_or_default();
            parts.push(std::mem::replace(&mut current, rest));
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && line.starts_with('#') && current.len() >= PART_CHARS / 2 {
            last_heading = Some(current.len());
        }
        current.push_str(line);
    }
    if !current.is_empty() || parts.is_empty() {
        parts.push(current);
    }
    let total = parts.len();
    let index = part.checked_sub(1)?;
    parts.into_iter().nth(index).map(|chosen| (chosen, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Title\n\nIntro.\n\n## One\n\nFirst.\n\n```\n# not a heading\n```\n\n### Inner\n\nDeep.\n\n## Two\n\nSecond.\n";

    fn doc() -> Document {
        Document::new("sample", "A sample", "sample.md", DocKind::Markdown, SAMPLE)
    }

    #[test]
    fn headings_skip_fenced_code() {
        let texts: Vec<String> = doc().headings().into_iter().map(|h| h.text).collect();
        assert_eq!(texts, ["Title", "One", "Inner", "Two"]);
    }

    #[test]
    fn a_section_runs_to_the_next_heading_of_its_level() {
        let section = doc().section(1).expect("section One");
        assert!(section.starts_with("## One"));
        assert!(section.contains("Deep."), "the inner section belongs to it");
        assert!(!section.contains("Second."));
    }

    #[test]
    fn numbered_text_finds_section_lines_only() {
        let text = "Preamble that is long.\n\n3. Branding and artwork\n\nUse your own name.\n\n4. Approved interfaces\n\n1. is not a heading because it ends with a period.\n";
        let doc = Document::new("licence", "Licence", "LICENSE", DocKind::NumberedText, text);
        let texts: Vec<String> = doc.headings().into_iter().map(|h| h.text).collect();
        assert_eq!(texts, ["3. Branding and artwork", "4. Approved interfaces"]);
        assert!(doc
            .section(0)
            .expect("section 3")
            .contains("Use your own name."));
    }

    #[test]
    fn slugs_are_lowercase_words_joined_by_hyphens() {
        assert_eq!(
            slug("Turn on the telemetry service"),
            "turn-on-the-telemetry-service"
        );
        assert_eq!(slug("3. Branding and artwork"), "3-branding-and-artwork");
    }

    #[test]
    fn long_text_is_cut_at_line_ends() {
        let text = "line of text\n".repeat(3000);
        let (first, total) = part_of(&text, 1).expect("first part");
        assert!(total > 1);
        assert!(first.len() <= PART_CHARS);
        assert!(first.ends_with('\n'));
        let joined: String = (1..=total)
            .map(|part| part_of(&text, part).expect("in range").0)
            .collect();
        assert_eq!(joined, text);
        assert!(part_of(&text, total + 1).is_none());
        assert_eq!(part_of("", 1), Some((String::new(), 1)));
    }

    #[test]
    fn long_markdown_is_cut_before_a_heading() {
        let section = |name: &str| {
            format!(
                "## {name}\n\n{}```\n# a comment in code\n```\n\n",
                "a line of text\n".repeat(300)
            )
        };
        let text: String = ["One", "Two", "Three", "Four", "Five", "Six"]
            .iter()
            .map(|name| section(name))
            .collect();
        let (first, total) = part_of_markdown(&text, 1).expect("first part");
        assert!(total > 1);
        assert!(first.len() <= PART_CHARS);
        let (second, _) = part_of_markdown(&text, 2).expect("second part");
        assert!(
            second.starts_with("## Three"),
            "the cut is before a heading"
        );
        let joined: String = (1..=total)
            .map(|part| part_of_markdown(&text, part).expect("in range").0)
            .collect();
        assert_eq!(joined, text);
        assert!(part_of_markdown(&text, total + 1).is_none());

        // With no heading to cut before, it cuts at a line end, as `part_of` does.
        let plain = "line of text\n".repeat(3000);
        assert_eq!(part_of_markdown(&plain, 1), part_of(&plain, 1));
        assert_eq!(part_of_markdown("", 1), Some((String::new(), 1)));
    }
}
