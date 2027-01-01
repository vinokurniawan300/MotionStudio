/// A straight-alpha sRGB color owned by the project, never by the UI theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const BLACK: Self = Self::opaque(0, 0, 0);

    pub const fn opaque(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Packs the color as `0xAARRGGBB`, the layout Android uses.
    pub const fn to_argb(self) -> u32 {
        u32::from_be_bytes([self.a, self.r, self.g, self.b])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_as_argb() {
        let color = Rgba {
            r: 0x11,
            g: 0x22,
            b: 0x33,
            a: 0x44,
        };
        assert_eq!(color.to_argb(), 0x4411_2233);
    }
}
