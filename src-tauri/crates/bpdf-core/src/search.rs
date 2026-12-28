//! Shared matching policy for desktop and mobile document searches.
//! Matching is a bounded substring search. The input is never executable syntax.
use std::collections::HashMap;

const MAX_QUERY_BYTES: usize = 1024;
const MAX_APPROX_CHARS: usize = 63;
const MAX_SNIPPET_CHARS: usize = 320;

pub struct Query {
    needle: String,
    approximate: Option<Pattern>,
}

impl Query {
    pub fn new(raw: &str, fuzzy: bool) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() || raw.len() > MAX_QUERY_BYTES {
            return Err("Enter a search phrase of up to 1024 bytes".into());
        }
        let needle = raw.to_lowercase();
        let approximate = if fuzzy {
            let normalized: Vec<_> = compact(raw).collect();
            if normalized.len() > MAX_APPROX_CHARS {
                return Err("FUZZY_QUERY_TOO_LONG".into());
            }
            (!normalized.is_empty()).then(|| Pattern::new(&normalized))
        } else {
            None
        };
        Ok(Self {
            needle,
            approximate,
        })
    }

    /// Keep the original text for display. Prefer an exact line on the same page.
    pub fn first_line(&self, page: &str) -> Option<String> {
        // One case fold per page, even on pages with thousands of short lines.
        let folded = if page.is_ascii() {
            page.to_ascii_lowercase()
        } else {
            page.to_lowercase()
        };
        if let Some(offset) = folded.find(&self.needle) {
            let prefix = &folded[..offset];
            let line = page.split('\n').nth(prefix.matches('\n').count())?;
            let pos = prefix.rsplit('\n').next()?.chars().count();
            return Some(snippet(line.trim_end_matches('\r'), pos));
        }
        let pattern = self.approximate.as_ref()?;
        page.lines().find_map(|line| {
            let mut end = 0;
            if line.is_ascii() {
                let text = line.bytes().enumerate().filter_map(|(i, b)| {
                    if b == b'-' || b.is_ascii_whitespace() || b == 11 {
                        None
                    } else {
                        end = i;
                        Some(b.to_ascii_lowercase() as char)
                    }
                });
                return pattern
                    .matches(text)
                    .then(|| snippet(line, end.saturating_sub(pattern.length)));
            }
            // Most mixed lines contain Han characters and plain ASCII.
            // Avoid Unicode case expansion for these two common ranges.
            let mut chars = line.chars().enumerate();
            let mut rest = None;
            let matched = pattern.matches(std::iter::from_fn(|| loop {
                if let Some(extra) = rest.as_mut() {
                    if let Some(c) = Iterator::next(extra) {
                        return Some(c);
                    }
                    rest = None;
                }
                let (index, ch) = chars.next()?;
                match ch {
                    '-' | ' ' | '\t'..='\r' => continue,
                    '㐀'..='䶿' | '一'..='鿿' => {
                        end = index;
                        return Some(ch);
                    }
                    c if c.is_ascii() => {
                        end = index;
                        return Some(c.to_ascii_lowercase());
                    }
                    _ => {
                        let mut expanded = normalized(ch);
                        if let Some(first) = expanded.next() {
                            end = index;
                            rest = Some(expanded);
                            return Some(first);
                        }
                    }
                }
            }));
            matched.then(|| snippet(line, end.saturating_sub(pattern.length)))
        })
    }
}

fn snippet(line: &str, pos: usize) -> String {
    line.chars()
        .skip(pos.saturating_sub(48))
        .take(MAX_SNIPPET_CHARS)
        .collect()
}

// OCR commonly inserts spaces, soft hyphens or full-width ASCII.
fn compact(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(normalized)
}

fn normalized(ch: char) -> impl Iterator<Item = char> {
    std::iter::once(ch)
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            _ => c,
        })
        .filter(|c| !c.is_whitespace() && !matches!(*c, '-' | '‐' | '‑' | '\u{ad}' | '\u{200b}'))
        .flat_map(char::to_lowercase)
}

struct Pattern {
    ascii: [u64; 128],
    positions: HashMap<char, u64>,
    length: usize,
    errors: usize,
}

impl Pattern {
    fn new(chars: &[char]) -> Self {
        let length = chars.len();
        let mut ascii = [0; 128];
        let mut positions = HashMap::new();
        for (i, &ch) in chars.iter().enumerate() {
            if ch.is_ascii() {
                ascii[ch as usize] |= 1 << i;
            } else {
                *positions.entry(ch).or_insert(0) |= 1 << i;
            }
        }
        let errors = match length {
            0..=2 => 0,
            3 if chars.iter().all(char::is_ascii) => 0,
            3..=8 => 1,
            _ => 2,
        };
        Self {
            ascii,
            positions,
            length,
            errors,
        }
    }

    // Myers' bit-vector recurrence with free leading text. Each bit is a
    // column of the edit-distance table, so memory is independent of page size.
    fn matches(&self, text: impl Iterator<Item = char>) -> bool {
        let mut score = self.length;
        let high = 1 << (self.length - 1);
        let (mut positive, mut negative) = (u64::MAX, 0u64);
        for ch in text {
            let eq = if ch.is_ascii() {
                self.ascii[ch as usize]
            } else {
                self.positions.get(&ch).copied().unwrap_or_default()
            };
            let vertical = eq | negative;
            let horizontal = (((eq & positive).wrapping_add(positive)) ^ positive) | eq;
            let plus = negative | !(horizontal | positive);
            let minus = positive & horizontal;
            if plus & high != 0 {
                score += 1;
            }
            if minus & high != 0 {
                score -= 1;
            }
            if score <= self.errors {
                return true;
            }
            positive = (minus << 1) | !(vertical | (plus << 1));
            negative = (plus << 1) & vertical;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_text_preserves_unicode_normalization() {
        let q = Query::new("国際 archive 报表", true).unwrap();
        assert!(q.first_line("前言：国際 ＡＲＣＨＩ-ＶＥ 报表").is_some());
        assert!(q.first_line("国際 archve 报表").is_some());
        assert!(q.first_line("国際 xyz 报表").is_none());
        assert!(Query::new("目录 i\u{307}tem", true).unwrap().first_line("目录 İt-em").is_some());
    }

    #[test]
    fn exact_and_fuzzy_are_distinct() {
        let query = Query::new("Notebook", true).unwrap();
        for text in [
            "a Note book",
            "ＮＯＴＥＢＯＯＫ",
            "Note-book",
            "Notebok",
            "Noteebook",
            "Noteb0ok",
        ] {
            assert_eq!(query.first_line(text).as_deref(), Some(text));
        }
        assert!(query.first_line("Notexxxk").is_none());
        assert!(Query::new("Notebook", false)
            .unwrap()
            .first_line("notebok")
            .is_none());
        assert_eq!(query.first_line("Notebok\nNotebook").unwrap(), "Notebook");
        assert!(Query::new("中 文识别", true)
            .unwrap()
            .first_line("本地中文識别")
            .is_some());
        assert!(Query::new("AB", true).unwrap().first_line("A").is_none());
        assert!(Query::new("a", true).unwrap().first_line("b").is_none());
        assert!(Query::new("a.*", true)
            .unwrap()
            .first_line("anything")
            .is_none());
        assert!(Query::new(&"字".repeat(64), true).is_err());
        assert!(Query::new(&"字".repeat(64), false).is_ok());
        assert!(Query::new("  ", true).is_err());
    }

    #[test]
    fn long_unicode_matches_are_visible() {
        let page = format!("first line\n{}结果示例", "字".repeat(600));
        for (text, fuzzy) in [("结果示例", false), ("结杲示例", true)] {
            let hit = Query::new(text, fuzzy).unwrap().first_line(&page).unwrap();
            assert!(hit.ends_with("结果示例"));
        }
    }

    #[test]
    fn bit_search_agrees_with_reference_edit_distance() {
        for length in [1, 2, 3, 4, 8, 9, 23, 63] {
            let needle: Vec<char> = "abc".chars().cycle().take(length).collect();
            let matcher = Pattern::new(&needle);
            for change in 0..=length {
                let haystack = "xx"
                    .chars()
                    .chain(
                        needle
                            .iter()
                            .enumerate()
                            .map(|(i, c)| if i < change { 'x' } else { *c }),
                    )
                    .chain("yz".chars());
                let mut row: Vec<usize> = (0..=length).collect();
                let reference = haystack.clone().any(|ch| {
                    let mut diag = 0;
                    for (pattern, cell) in needle.iter().zip(&mut row[1..]) {
                        let previous = *cell;
                        *cell = previous
                            .saturating_add(1)
                            .min(diag + usize::from(*pattern != ch));
                        diag = previous;
                    }
                    for i in 1..=length {
                        row[i] = row[i].min(row[i - 1] + 1);
                    }
                    row[length] <= matcher.errors
                });
                assert_eq!(matcher.matches(haystack), reference);
            }
        }
    }
}
