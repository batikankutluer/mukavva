//! Checks the spelling of Turkish text.

use std::ops::Range;

pub trait SpellChecker {
    /// The byte ranges of the misspelled words.
    fn check(&self, text: &str) -> Vec<Range<usize>>;
    /// Corrections of a misspelled word, the likeliest first.
    fn guesses(&self, word: &str) -> Vec<String>;
    /// Adds a word to the dictionary of the user.
    fn learn(&self, word: &str);
}

#[cfg(not(target_os = "macos"))]
pub fn system() -> Option<Box<dyn SpellChecker>> {
    None
}

#[cfg(target_os = "macos")]
pub use system::system;

/// Whether the word is a part of a web or mail address.
fn is_address(text: &str, word: &Range<usize>) -> bool {
    let start = text[..word.start]
        .char_indices()
        .rfind(|(_, ch)| ch.is_whitespace())
        .map_or(0, |(at, ch)| at + ch.len_utf8());
    let end = text[word.end..]
        .find(char::is_whitespace)
        .map_or(text.len(), |at| word.end + at);
    let whole = &text[start..end];
    whole.contains("://") || whole.contains("www.") || whole.contains('@')
}

/// Whether an unknown word is left alone: names inside a sentence and words
/// with digits are rarely in a dictionary.
fn is_name(text: &str, word: &Range<usize>) -> bool {
    let first = text[word.clone()].chars().next();
    if text[word.clone()].contains(|c: char| c.is_ascii_digit()) {
        return true;
    }
    let before = text[..word.start].trim_end_matches([' ', '(', '"', '“', '‘', '\'', '\u{a0}']);
    let starts_sentence = before.is_empty() || before.ends_with(['.', '!', '?', ':', '…', '\n']);
    first.is_some_and(char::is_uppercase) && !starts_sentence
}

/// The byte range of a UTF-16 range.
fn to_bytes(text: &str, start: usize, len: usize) -> Range<usize> {
    let (mut units, mut from, mut to) = (0, text.len(), text.len());
    for (index, ch) in text.char_indices() {
        if units == start {
            from = index;
        }
        if units == start + len {
            to = index;
            break;
        }
        units += ch.len_utf16();
    }
    from..to
}

#[cfg(target_os = "macos")]
mod system {
    use std::cell::Cell;
    use std::ops::Range;
    use std::ptr::null_mut;

    use objc2::rc::Retained;
    use objc2_app_kit::NSSpellChecker;
    use objc2_foundation::{NSRange, NSString};

    use super::{SpellChecker, is_address, is_name, to_bytes};

    const LANGUAGE: &str = "tr";
    /// Quotes and terms in this language are not mistakes.
    const SECOND_LANGUAGE: &str = "en";
    const GUESSES: usize = 5;

    /// Every Turkish dictionary has these words.
    const KNOWN: &str = "bugün yanlış çünkü değil";

    struct System {
        checker: Retained<NSSpellChecker>,
        ready: Cell<bool>,
    }

    /// The checker of macOS, if it knows Turkish.
    pub fn system() -> Option<Box<dyn SpellChecker>> {
        let checker = NSSpellChecker::sharedSpellChecker();
        let known = checker
            .availableLanguages()
            .iter()
            .any(|language| language.to_string() == LANGUAGE);
        known.then(|| {
            Box::new(System {
                checker,
                ready: Cell::new(false),
            }) as Box<dyn SpellChecker>
        })
    }

    impl System {
        /// Whether the Turkish dictionary is here. macOS lists the language
        /// before it has loaded the words, and then finds mistakes everywhere.
        fn is_ready(&self) -> bool {
            if !self.ready.get() {
                let known = NSString::from_str(KNOWN);
                self.ready.set(self.next(&known, 0, LANGUAGE).is_none());
            }
            self.ready.get()
        }

        fn next(&self, text: &NSString, from: usize, language: &str) -> Option<NSRange> {
            // SAFETY: The word count is optional and not wanted.
            let found = unsafe {
                self.checker
                    .checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                        text,
                        from as isize,
                        Some(&NSString::from_str(language)),
                        false,
                        0,
                        null_mut(),
                    )
            };
            (found.length > 0).then_some(found)
        }
    }

    impl SpellChecker for System {
        fn check(&self, text: &str) -> Vec<Range<usize>> {
            if !self.is_ready() {
                return Vec::new();
            }
            let string = NSString::from_str(text);
            let (mut words, mut from) = (Vec::new(), 0);
            while from < string.len_utf16()
                && let Some(found) = self.next(&string, from, LANGUAGE)
            {
                from = found.location + found.length;
                let word = to_bytes(text, found.location, found.length);
                let english = || {
                    let word = NSString::from_str(&text[word.clone()]);
                    self.next(&word, 0, SECOND_LANGUAGE).is_none()
                };
                if !is_name(text, &word) && !is_address(text, &word) && !english() {
                    words.push(word);
                }
            }
            words
        }

        fn guesses(&self, word: &str) -> Vec<String> {
            let string = NSString::from_str(word);
            let range = NSRange::new(0, string.len_utf16());
            self.checker
                .guessesForWordRange_inString_language_inSpellDocumentWithTag(
                    range,
                    &string,
                    Some(&NSString::from_str(LANGUAGE)),
                    0,
                )
                .map(|guesses| {
                    guesses
                        .iter()
                        .take(GUESSES)
                        .map(|guess| guess.to_string())
                        .collect()
                })
                .unwrap_or_default()
        }

        fn learn(&self, word: &str) {
            self.checker.learnWord(&NSString::from_str(word));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_inside_a_sentence_are_left_alone() {
        let text = "Hayek yazdı. Sonra Mises geldi, 1920lerde.";
        let at = |word: &str| {
            let start = text.find(word).unwrap();
            start..start + word.len()
        };
        assert!(!is_name(text, &at("Hayek")));
        assert!(!is_name(text, &at("Sonra")));
        assert!(is_name(text, &at("Mises")));
        assert!(is_name(text, &at("1920lerde")));
        assert!(!is_name(text, &at("geldi")));
    }

    #[test]
    fn addresses_are_left_alone() {
        let text = "Bak:\u{a0}https://www.fikirtepemedya.com/yazi/ yanlis";
        let at = |word: &str| {
            let start = text.find(word).unwrap();
            start..start + word.len()
        };
        assert!(is_address(text, &at("fikirtepemedya")));
        assert!(!is_address(text, &at("yanlis")));
        assert!(!is_address(text, &at("Bak")));
    }

    #[test]
    fn converts_utf16_ranges() {
        assert_eq!(to_bytes("ığ😀şey", 4, 3), 8..12);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finds_turkish_mistakes() {
        let Some(checker) = system() else { return };
        if checker.check("Bu kelme yanlış.").is_empty() {
            eprintln!("skipped: this Mac has no Turkish dictionary");
            return;
        }
        let text = "Bugün yanlış yazılmıs bir kelme var.";
        let words: Vec<_> = checker.check(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(words, ["yazılmıs", "kelme"]);
        assert!(
            checker
                .guesses("yazılmıs")
                .contains(&"yazılmış".to_string())
        );
    }
}
