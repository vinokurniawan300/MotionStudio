//! RGBA to planar YUV 4:2:0 (BT.709, limited range).

/// Returns the Y plane, then U, then V. `width` and `height` must be even and
/// `rgba` must hold `width * height` pixels. Premultiplied input comes out as
/// if composited over black, since video has no alpha.
pub fn i420(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    assert!(width.is_multiple_of(2) && height.is_multiple_of(2));
    assert_eq!(rgba.len(), width * height * 4);
    let luma = width * height;
    let mut out = vec![0; luma * 3 / 2];
    let (y_plane, chroma) = out.split_at_mut(luma);
    let (u_plane, v_plane) = chroma.split_at_mut(luma / 4);
    for (pixel, y) in rgba.as_chunks::<4>().0.iter().zip(y_plane) {
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(i32::from);
        *y = (((47 * r + 157 * g + 16 * b + 128) >> 8) + 16) as u8;
    }
    let row = width * 4;
    for (block, (u, v)) in u_plane.iter_mut().zip(v_plane).enumerate() {
        let (x, line) = (block % (width / 2), block / (width / 2));
        let top = line * 2 * row + x * 8;
        let mut sum = [0i32; 3];
        for start in [top, top + 4, top + row, top + row + 4] {
            for (total, &value) in sum.iter_mut().zip(&rgba[start..start + 3]) {
                *total += i32::from(value);
            }
        }
        let [r, g, b] = sum.map(|total| (total + 2) / 4);
        *u = (((-26 * r - 86 * g + 112 * b + 128) >> 8) + 128) as u8;
        *v = (((112 * r - 102 * g - 10 * b + 128) >> 8) + 128) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(color: [u8; 3]) -> [u8; 3] {
        let pixel = [color[0], color[1], color[2], 255];
        let out = i420(&pixel.repeat(4), 2, 2);
        assert_eq!(out[..4], [out[0]; 4]);
        [out[0], out[4], out[5]]
    }

    #[test]
    fn known_colors() {
        assert_eq!(solid([0, 0, 0]), [16, 128, 128]);
        assert_eq!(solid([255, 255, 255]), [235, 128, 128]);
        assert_eq!(solid([255, 0, 0]), [63, 102, 240]);
    }

    #[test]
    fn planes_follow_position() {
        // A 4x2 image: black on the left, white on the right.
        let row = [[0, 0, 0, 255], [0, 0, 0, 255], [255; 4], [255; 4]].concat();
        let out = i420(&row.repeat(2), 4, 2);
        assert_eq!(out[..8], [16, 16, 235, 235, 16, 16, 235, 235]);
        assert_eq!(out.len(), 12);
    }
}
