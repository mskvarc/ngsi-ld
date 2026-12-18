//! The equivalence of language maps, whose texts of one language are one string or an array of strings.

use crate::model::{Equivalent, LanguageMap, LanguageText, equivalence::same_set};
use std::slice;

/// Two texts are equivalent when they hold the same strings: one string is equivalent to an array that holds only it,
/// and the order of an array does not count. Clause 4.6.5 writes the text of one language as a string or an array of
/// strings, which JSON-LD reads as a set (W3C JSON-LD 1.1 section 4.3).
impl Equivalent for LanguageText {
    fn equivalent(&self, other: &Self) -> bool {
        same_set(strings(self), strings(other))
    }
}

/// The strings of a text.
const fn strings(text: &LanguageText) -> &[String] {
    match text {
        LanguageText::Single(single) => slice::from_ref(single),
        LanguageText::Multiple(multiple) => multiple.as_slice(),
    }
}

/// Two language maps are equivalent when they hold the same languages with equivalent texts, whatever their order.
///
/// ```
/// use ngsi_ld::model::{Equivalent, LanguageMap, LanguageText};
///
/// let written = LanguageMap::try_from_pairs([(
///     "fr",
///     LanguageText::Multiple(vec!["Grand Place".into(), "Grote Markt".into()]),
/// )])?;
/// let answered = LanguageMap::try_from_pairs([(
///     "fr",
///     LanguageText::Multiple(vec!["Grote Markt".into(), "Grand Place".into()]),
/// )])?;
/// assert_ne!(written, answered);
/// assert!(written.equivalent(&answered));
/// # Ok::<(), anyhow::Error>(())
/// ```
impl Equivalent for LanguageMap {
    fn equivalent(&self, other: &Self) -> bool {
        self.iter().count() == other.iter().count() && self.iter().all(|(key, text)| other.get(key).is_some_and(|other| text.equivalent(other)))
    }
}
