//! The coarser levels of a picture the game draws or decodes itself. A shipped KTX2 brings its own.

/// `texels`, a picture `side` texels a side of `channels` bytes each, and after them every coarser level
/// down to one texel, with how many levels that makes. A coarse texel is the mean of all it covers in the
/// picture, rounded once: rounding the mean of the level before would lift every level a little more.
/// `side` is a power of two.
pub(crate) fn chain(mut texels: Vec<u8>, side: usize, channels: usize) -> (Vec<u8>, u32) {
    assert!(
        side.is_power_of_two() && texels.len() == side * side * channels,
        "{} bytes are no picture {side} texels a side, a power of two, of {channels} bytes each",
        texels.len(),
    );
    let mut sums: Vec<u32> = texels.iter().copied().map(u32::from).collect();
    let (mut above, mut covered) = (side, 1_u32);
    while above > 1 {
        let half = above / 2;
        let sum = |column: usize, row: usize, channel: usize| {
            sums[(row * above + column) * channels + channel]
        };
        let mut next = Vec::with_capacity(half * half * channels);
        for texel in 0..half * half {
            let (column, row) = (2 * (texel % half), 2 * (texel / half));
            for channel in 0..channels {
                next.push(
                    sum(column, row, channel)
                        + sum(column + 1, row, channel)
                        + sum(column, row + 1, channel)
                        + sum(column + 1, row + 1, channel),
                );
            }
        }
        covered *= 4;
        texels.extend(next.iter().map(|sum| ((sum + covered / 2) / covered) as u8));
        sums = next;
        above = half;
    }
    (texels, side.ilog2() + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EACH COARSE TEXEL IS THE MEAN OF WHAT IT COVERS, channel by channel, so a surface is as light from
    /// afar as near by. Mutants: a level rounded from the one before, whose last texel would be 1 in the
    /// first channel; two channels mixed.
    #[test]
    fn a_coarse_texel_is_the_mean_of_all_it_covers() {
        // FIXTURE: 4 texels a side. The first channel's quarters sum to 2, 2, 2 and 0, 6 in all, a mean of
        // 0.375; the second's are 40, 80, 120 and 160 throughout.
        let picture: Vec<u8> = (0..16)
            .flat_map(|texel| {
                let (column, row) = (texel % 4, texel / 4);
                let quarter = row / 2 * 2 + column / 2;
                let odd = u8::from(quarter < 3 && row % 2 == 0);
                [odd, 40 * (quarter + 1) as u8]
            })
            .collect();
        let (levels, count) = chain(picture.clone(), 4, 2);
        assert_eq!(count, 3);
        assert_eq!(levels[..32], picture);
        assert_eq!(levels[32..40], [1, 40, 1, 80, 1, 120, 0, 160]);
        assert_eq!(levels[40..], [0, 100]);
    }
}
