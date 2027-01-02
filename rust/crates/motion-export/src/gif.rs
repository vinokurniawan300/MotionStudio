//! A small animated GIF encoder: one median-cut palette per frame, one-bit
//! transparency and LZW compression.

use std::collections::HashMap;

/// Palette slot reserved for transparent pixels.
const CLEAR_INDEX: u8 = 255;
const COLORS: usize = 255;
/// Colors are grouped by their top five bits per channel.
const BINS: usize = 1 << 15;

#[derive(Clone, Copy, Default)]
struct Bin {
    count: u64,
    sum: [u64; 3],
    /// The five-bit channels that identify the bin.
    key: [u8; 3],
}

/// An animation that loops forever, built one frame at a time.
pub struct Gif {
    width: u16,
    height: u16,
    out: Vec<u8>,
}

impl Gif {
    pub fn new(width: u16, height: u16) -> Self {
        let mut out = b"GIF89a".to_vec();
        out.extend(width.to_le_bytes());
        out.extend(height.to_le_bytes());
        // No global palette.
        out.extend([0, 0, 0]);
        out.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
        Self { width, height, out }
    }

    /// `rgba` is premultiplied and must match the size given to `new`; `delay`
    /// is in hundredths of a second.
    pub fn add_frame(&mut self, rgba: &[u8], delay: u16) {
        let pixels = usize::from(self.width) * usize::from(self.height);
        assert_eq!(rgba.len(), pixels * 4);
        let (palette, indices) = quantize(rgba);

        // Restore the background afterwards, so transparency does not pile up.
        self.out.extend([0x21, 0xF9, 4, 0b0000_1001]);
        self.out.extend(delay.to_le_bytes());
        self.out.extend([CLEAR_INDEX, 0]);
        self.out.push(0x2C);
        self.out.extend([0; 4]);
        self.out.extend(self.width.to_le_bytes());
        self.out.extend(self.height.to_le_bytes());
        // A local palette of 256 entries.
        self.out.push(0b1000_0111);
        self.out.extend(palette.as_flattened());
        self.out.push(8);
        for block in lzw(&indices).chunks(255) {
            self.out.push(block.len() as u8);
            self.out.extend(block);
        }
        self.out.push(0);
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.push(0x3B);
        self.out
    }
}

/// Straight (not premultiplied) color, or `None` for a transparent pixel.
fn straight(pixel: &[u8]) -> Option<[u8; 3]> {
    let alpha = u32::from(pixel[3]);
    (alpha >= 128).then(|| {
        [pixel[0], pixel[1], pixel[2]]
            .map(|c| ((u32::from(c) * 255 + alpha / 2) / alpha).min(255) as u8)
    })
}

fn bin_of(color: [u8; 3]) -> usize {
    let [r, g, b] = color.map(|c| usize::from(c >> 3));
    r << 10 | g << 5 | b
}

/// The palette and the palette index of every pixel.
fn quantize(rgba: &[u8]) -> ([[u8; 3]; 256], Vec<u8>) {
    let mut bins = vec![Bin::default(); BINS];
    for color in rgba.as_chunks::<4>().0.iter().filter_map(|p| straight(p)) {
        let bin = &mut bins[bin_of(color)];
        bin.count += 1;
        bin.key = color.map(|c| c >> 3);
        for (sum, c) in bin.sum.iter_mut().zip(color) {
            *sum += u64::from(c);
        }
    }
    let used: Vec<Bin> = bins.into_iter().filter(|b| b.count > 0).collect();

    let mut palette = [[0; 3]; 256];
    let mut lookup = vec![0u8; BINS];
    for (slot, group) in median_cut(used).iter().enumerate() {
        let count: u64 = group.iter().map(|b| b.count).sum();
        for (channel, value) in palette[slot].iter_mut().enumerate() {
            let sum: u64 = group.iter().map(|b| b.sum[channel]).sum();
            *value = ((sum + count / 2) / count) as u8;
        }
        for bin in group {
            let [r, g, b] = bin.key.map(usize::from);
            lookup[r << 10 | g << 5 | b] = slot as u8;
        }
    }
    let indices = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| straight(p).map_or(CLEAR_INDEX, |c| lookup[bin_of(c)]))
        .collect();
    (palette, indices)
}

/// Splits the colors into at most `COLORS` groups, always cutting the group
/// with the most pixels spread over the widest range.
fn median_cut(used: Vec<Bin>) -> Vec<Vec<Bin>> {
    /// The widest channel and how much cutting along it is worth.
    fn widest(group: &[Bin]) -> (usize, u64) {
        let count: u64 = group.iter().map(|b| b.count).sum();
        (0..3)
            .map(|channel| {
                let values = group.iter().map(|b| b.key[channel]);
                let low = values.clone().min().unwrap_or(0);
                let high = values.max().unwrap_or(0);
                (channel, u64::from(high - low) * count)
            })
            .max_by_key(|&(_, score)| score)
            .unwrap_or((0, 0))
    }

    if used.is_empty() {
        return Vec::new();
    }
    let first = widest(&used);
    let mut groups = vec![(used, first)];
    while groups.len() < COLORS {
        let Some(index) = (0..groups.len())
            .filter(|&i| groups[i].0.len() > 1)
            .max_by_key(|&i| groups[i].1.1)
        else {
            break;
        };
        let (mut group, (channel, _)) = groups.swap_remove(index);
        group.sort_by_key(|b| b.key[channel]);
        let half: u64 = group.iter().map(|b| b.count).sum::<u64>() / 2;
        let mut seen = 0;
        let cut = group
            .iter()
            .position(|b| {
                seen += b.count;
                seen >= half
            })
            .map_or(1, |i| i + 1)
            .clamp(1, group.len() - 1);
        let rest = group.split_off(cut);
        for part in [group, rest] {
            let score = widest(&part);
            groups.push((part, score));
        }
    }
    groups.into_iter().map(|(group, _)| group).collect()
}

/// Variable-width LZW as GIF defines it, for 8-bit symbols.
fn lzw(indices: &[u8]) -> Vec<u8> {
    const CLEAR: u16 = 256;
    const END: u16 = 257;

    struct Bits {
        out: Vec<u8>,
        pending: u32,
        len: u32,
    }

    impl Bits {
        fn push(&mut self, code: u16, width: u32) {
            self.pending |= u32::from(code) << self.len;
            self.len += width;
            while self.len >= 8 {
                self.out.push(self.pending as u8);
                self.pending >>= 8;
                self.len -= 8;
            }
        }
    }

    let mut bits = Bits {
        out: Vec::new(),
        pending: 0,
        len: 0,
    };
    let mut table: HashMap<(u16, u8), u16> = HashMap::new();
    let (mut next, mut width) = (END + 1, 9);
    bits.push(CLEAR, width);
    let mut symbols = indices.iter();
    let Some(&first) = symbols.next() else {
        bits.push(END, width);
        bits.out.push(bits.pending as u8);
        return bits.out;
    };
    let mut prefix = u16::from(first);
    for &symbol in symbols {
        if let Some(&code) = table.get(&(prefix, symbol)) {
            prefix = code;
            continue;
        }
        bits.push(prefix, width);
        if next < 4096 {
            table.insert((prefix, symbol), next);
            if next == 1 << width && width < 12 {
                width += 1;
            }
            next += 1;
        } else {
            bits.push(CLEAR, width);
            table.clear();
            (next, width) = (END + 1, 9);
        }
        prefix = u16::from(symbol);
    }
    bits.push(prefix, width);
    // The decoder adds one more entry on reading that code, which may widen it.
    if next == 1 << width && width < 12 {
        width += 1;
    }
    bits.push(END, width);
    if bits.len > 0 {
        bits.out.push(bits.pending as u8);
    }
    bits.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn few_colors_stay_exact() {
        let rgba = [[255, 0, 0, 255], [0, 0, 255, 255], [0; 4], [255, 0, 0, 255]].concat();
        let (palette, indices) = quantize(&rgba);
        assert_eq!(palette[usize::from(indices[0])], [255, 0, 0]);
        assert_eq!(palette[usize::from(indices[1])], [0, 0, 255]);
        assert_eq!(indices[2], CLEAR_INDEX);
        assert_eq!(indices[0], indices[3]);
    }

    #[test]
    fn many_colors_fit_the_palette() {
        let rgba: Vec<u8> = (0..4096u32)
            .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 128, 255])
            .collect();
        let (palette, indices) = quantize(&rgba);
        for (pixel, index) in rgba.as_chunks::<4>().0.iter().zip(indices) {
            let chosen = palette[usize::from(index)];
            for c in 0..3 {
                assert!(chosen[c].abs_diff(pixel[c]) <= 24, "{chosen:?} {pixel:?}");
            }
        }
    }

    #[test]
    fn writes_a_framed_file() {
        let mut gif = Gif::new(2, 2);
        gif.add_frame(&[255; 16], 4);
        gif.add_frame(&[0; 16], 4);
        let bytes = gif.finish();
        assert!(bytes.starts_with(b"GIF89a\x02\x00\x02\x00"));
        assert_eq!(bytes.last(), Some(&0x3B));
    }
}
