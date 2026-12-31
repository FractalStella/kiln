//! Copies of big pictures, on every core: one core takes several milliseconds for a 2048 px canvas.
use rayon::prelude::*;

/// What one thread copies at a time. Less is not worth handing out.
const PART: usize = 1 << 20;

/// Copies `from` over `to`, which is as long.
pub fn copy(from: &[u8], to: &mut [u8]) {
    debug_assert_eq!(from.len(), to.len());
    to.par_chunks_mut(PART).zip(from.par_chunks(PART)).for_each(|(to, from)| to.copy_from_slice(from));
}

pub fn copied(from: &[u8]) -> Vec<u8> {
    let mut to = vec![0; from.len()];
    copy(from, &mut to);
    to
}

#[cfg(test)]
#[path = "../../tests/unit/util/bytes/tests.rs"]
mod tests;
