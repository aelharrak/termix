//! Test-only random inputs for the parsers (config.ini, session, palettes,
//! paste checks, quick select, /proc). Deterministic, so a failure always
//! reproduces; each input mixes the parser's own keywords with random
//! characters, including control characters and multi-byte text.

/// xorshift64*: small, fast, and good enough to shake parsers.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(crate) fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit.max(1) as u64) as usize
    }
}

const CHARACTERS: &[char] = &[
    'a', 'Z', '0', '9', ' ', '\t', '\n', '\r', '=', ':', '"', '\'', '#', '[', ']', '.', '/', '-',
    '_', '@', '\\', '\0', '\u{1b}', '\u{7f}', 'é', '╭', '─', '❯', '🦀', '\u{202e}',
];

/// `count` inputs built from `fragments` and random characters.
pub(crate) fn inputs(seed: u64, count: usize, fragments: &[&str]) -> Vec<String> {
    let mut random = Random::new(seed);
    (0..count)
        .map(|_| {
            let mut text = String::new();
            for _ in 0..random.below(40) {
                if !fragments.is_empty() && random.below(2) == 0 {
                    text.push_str(fragments[random.below(fragments.len())]);
                } else {
                    text.push(CHARACTERS[random.below(CHARACTERS.len())]);
                }
            }
            text
        })
        .collect()
}
