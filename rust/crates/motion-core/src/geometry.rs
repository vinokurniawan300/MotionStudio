use crate::Vec2;

/// 2D affine transform: `x' = a*x + c*y + tx`, `y' = b*x + d*y + ty`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Affine {
    pub const IDENTITY: Self = Self::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

    pub const fn new(a: f64, b: f64, c: f64, d: f64, tx: f64, ty: f64) -> Self {
        Self { a, b, c, d, tx, ty }
    }

    pub const fn translate(v: Vec2) -> Self {
        Self::new(1.0, 0.0, 0.0, 1.0, v[0], v[1])
    }

    pub const fn scale(v: Vec2) -> Self {
        Self::new(v[0], 0.0, 0.0, v[1], 0.0, 0.0)
    }

    pub fn rotate(degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self::new(cos, sin, -sin, cos, 0.0, 0.0)
    }

    pub fn skew(degrees: Vec2) -> Self {
        let [x, y] = degrees.map(|d| d.to_radians().tan());
        Self::new(1.0, y, x, 1.0, 0.0, 0.0)
    }

    /// `self * inner`: applies `inner` first, then `self`.
    pub fn then_inner(self, inner: Self) -> Self {
        Self::new(
            self.a * inner.a + self.c * inner.b,
            self.b * inner.a + self.d * inner.b,
            self.a * inner.c + self.c * inner.d,
            self.b * inner.c + self.d * inner.d,
            self.a * inner.tx + self.c * inner.ty + self.tx,
            self.b * inner.tx + self.d * inner.ty + self.ty,
        )
    }

    /// `None` when the matrix flattens space, so it cannot be undone.
    pub fn inverse(&self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self::new(
            a,
            b,
            c,
            d,
            -(a * self.tx + c * self.ty),
            -(b * self.tx + d * self.ty),
        ))
    }

    pub fn apply(&self, [x, y]: Vec2) -> Vec2 {
        [
            self.a * x + self.c * y + self.tx,
            self.b * x + self.d * y + self.ty,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_is_applied_first() {
        let m = Affine::translate([10.0, 0.0]).then_inner(Affine::rotate(90.0));
        let [x, y] = m.apply([1.0, 0.0]);
        assert!((x - 10.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9);
    }
}
