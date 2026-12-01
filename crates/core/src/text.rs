//! Counting and light Markdown handling of document text.

/// Words in `text`: runs of characters that hold a letter or digit,
/// so "—" or "* * *" don't count, and "don't" is one word.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Characters, not counting line breaks.
pub fn char_count(text: &str) -> usize {
    text.chars().filter(|c| *c != '\n' && *c != '\r').count()
}

/// The first `max` characters of `text` on one line, for previews.
pub fn excerpt(text: &str, max: usize) -> String {
    let flat: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !matches!(c, '#' | '*' | '_'))
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= max {
        return flat.to_string();
    }
    let cut: String = flat.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_alone_is_not_a_word() {
        assert_eq!(word_count("She said — no. * * * Don't."), 4);
    }

    #[test]
    fn excerpt_is_shorter_than_long_text() {
        let long = "word ".repeat(100);
        let e = excerpt(&long, 40);
        assert!(e.chars().count() < long.chars().count());
        assert!(e.ends_with('…'));
    }
}
