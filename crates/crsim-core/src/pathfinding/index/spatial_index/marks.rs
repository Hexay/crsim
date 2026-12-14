//! A query's seen-mark words: on the stack up to 512 slots.

pub const INLINE_MARK_WORDS: usize = 8;

/// The trailing inline words past the slot count stay clear and are never read.
pub enum Marks {
    Inline([i64; INLINE_MARK_WORDS]),
    Heap(Vec<i64>),
}

impl Marks {
    /// `words` cleared words.
    pub fn cleared(words: usize) -> Self {
        if words <= INLINE_MARK_WORDS { Marks::Inline([0; INLINE_MARK_WORDS]) } else { Marks::Heap(vec![0; words]) }
    }
}

impl std::ops::Deref for Marks {
    type Target = [i64];

    fn deref(&self) -> &[i64] {
        match self {
            Marks::Inline(words) => words,
            Marks::Heap(words) => words,
        }
    }
}

impl std::ops::DerefMut for Marks {
    fn deref_mut(&mut self) -> &mut [i64] {
        match self {
            Marks::Inline(words) => words,
            Marks::Heap(words) => words,
        }
    }
}
