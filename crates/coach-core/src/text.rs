//! Small text helpers.

/// `s` without blanks and in lower case, so names written with other spacing or case compare equal.
pub fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// The particle that follows `name` in "…(으)로": "로" after a vowel or ㄹ, "으로" after any other final
/// consonant, and "(으)로" when the last character is not a Hangul syllable.
pub fn josa_ro(name: &str) -> &'static str {
    const HANGUL_START: u32 = 0xAC00;
    const HANGUL_END: u32 = 0xD7A3;
    const FINAL_RIEUL: u32 = 8;
    let Some(last) = name.chars().last() else { return "(으)로" };
    let code = last as u32;
    if !(HANGUL_START..=HANGUL_END).contains(&code) {
        return "(으)로";
    }
    match (code - HANGUL_START) % 28 {
        0 | FINAL_RIEUL => "로",
        _ => "으로",
    }
}
