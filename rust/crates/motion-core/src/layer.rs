use crate::{Affine, Effect, Property, Rgba, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LayerId(pub u64);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Difference,
    Add,
    Mask,
    Exclude,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Transform {
    /// Where the anchor lands, in the parent's space.
    pub position: Property<Vec2>,
    /// Pivot in the layer's own space.
    pub anchor: Property<Vec2>,
    /// 1.0 is 100 %.
    pub scale: Property<Vec2>,
    pub rotation: Property<f64>,
    pub skew: Property<Vec2>,
}

impl Transform {
    pub fn at(position: Vec2) -> Self {
        Self {
            position: Property::new(position),
            anchor: Property::new([0.0, 0.0]),
            scale: Property::new([1.0, 1.0]),
            rotation: Property::new(0.0),
            skew: Property::new([0.0, 0.0]),
        }
    }

    pub fn matrix_at(&self, time_ms: u64) -> Affine {
        let [ax, ay] = self.anchor.value_at(time_ms);
        Affine::translate(self.position.value_at(time_ms))
            .then_inner(Affine::rotate(self.rotation.value_at(time_ms)))
            .then_inner(Affine::skew(self.skew.value_at(time_ms)))
            .then_inner(Affine::scale(self.scale.value_at(time_ms)))
            .then_inner(Affine::translate([-ax, -ay]))
    }

    fn is_valid(&self) -> bool {
        self.position.is_valid()
            && self.anchor.is_valid()
            && self.scale.is_valid()
            && self.rotation.is_valid()
            && self.skew.is_valid()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum PathCommand {
    MoveTo { to: Vec2 },
    LineTo { to: Vec2 },
    CubicTo { c1: Vec2, c2: Vec2, to: Vec2 },
    Close,
}

/// Geometry centered on the layer origin.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum ShapeKind {
    /// A `corner_radius` above zero makes a rounded rectangle.
    Rectangle {
        size: Vec2,
        corner_radius: f64,
    },
    Ellipse {
        size: Vec2,
    },
    Star {
        points: u32,
        inner_radius: f64,
        outer_radius: f64,
    },
    Polygon {
        sides: u32,
        radius: f64,
    },
    Path {
        commands: Vec<PathCommand>,
    },
}

impl ShapeKind {
    fn is_valid(&self) -> bool {
        let positive = |v: f64| v.is_finite() && v >= 0.0;
        match self {
            Self::Rectangle {
                size,
                corner_radius,
            } => size.iter().copied().all(positive) && positive(*corner_radius),
            Self::Ellipse { size } => size.iter().copied().all(positive),
            Self::Star {
                points,
                inner_radius,
                outer_radius,
            } => (2..=256).contains(points) && positive(*inner_radius) && positive(*outer_radius),
            Self::Polygon { sides, radius } => (3..=256).contains(sides) && positive(*radius),
            Self::Path { commands } => commands.iter().all(|c| {
                let points: &[Vec2] = match c {
                    PathCommand::MoveTo { to } | PathCommand::LineTo { to } => &[*to],
                    PathCommand::CubicTo { c1, c2, to } => &[*c1, *c2, *to],
                    PathCommand::Close => &[],
                };
                points.iter().flatten().all(|v| v.is_finite())
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum LayerKind {
    Shape {
        shape: ShapeKind,
        fill: Property<Rgba>,
    },
    Text {
        text: String,
        size: Property<f64>,
        color: Property<Rgba>,
    },
    Image {
        uri: String,
    },
    Video {
        uri: String,
        /// Position in the source file shown at the layer start.
        trim_start_ms: u64,
        volume: Property<f64>,
    },
    Audio {
        uri: String,
        trim_start_ms: u64,
        volume: Property<f64>,
    },
    /// Draws nothing; used as a parent.
    Null,
    /// Its transform frames the view; position is the point shown at the center.
    Camera {
        zoom: Property<f64>,
    },
    /// A precomposition. Children use times relative to the group start and may
    /// only be parented to each other.
    Group {
        children: Vec<Layer>,
    },
    /// Clips the layer it is parented to.
    Mask {
        shape: ShapeKind,
        inverted: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub start_ms: u64,
    /// Exclusive.
    pub end_ms: u64,
    pub visible: bool,
    /// Editor-only: a locked layer cannot be selected on the canvas.
    pub locked: bool,
    pub parent: Option<LayerId>,
    pub transform: Transform,
    pub opacity: Property<f64>,
    pub blend: BlendMode,
    pub effects: Vec<Effect>,
    pub kind: LayerKind,
}

impl Layer {
    /// A visible, opaque layer whose anchor sits at `position`.
    pub fn new(
        id: LayerId,
        name: impl Into<String>,
        kind: LayerKind,
        position: Vec2,
        duration_ms: u64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            start_ms: 0,
            end_ms: duration_ms,
            visible: true,
            locked: false,
            parent: None,
            transform: Transform::at(position),
            opacity: Property::new(1.0),
            blend: BlendMode::Normal,
            effects: Vec::new(),
            kind,
        }
    }

    pub fn is_active(&self, time_ms: u64) -> bool {
        (self.start_ms..self.end_ms).contains(&time_ms)
    }

    /// Checks this layer's own numbers, not those of group children.
    pub(crate) fn is_valid(&self) -> bool {
        let kind = match &self.kind {
            LayerKind::Shape { shape, .. } | LayerKind::Mask { shape, .. } => shape.is_valid(),
            LayerKind::Text { size, .. } => size.is_valid(),
            LayerKind::Video { volume, .. } | LayerKind::Audio { volume, .. } => volume.is_valid(),
            LayerKind::Camera { zoom } => zoom.is_valid(),
            LayerKind::Image { .. } | LayerKind::Null | LayerKind::Group { .. } => true,
        };
        let colors = match &self.kind {
            LayerKind::Shape { fill, .. } => fill.is_valid(),
            LayerKind::Text { color, .. } => color.is_valid(),
            _ => true,
        };
        kind && colors
            && self.transform.is_valid()
            && self.opacity.is_valid()
            && self
                .effects
                .iter()
                .all(|e| e.params.values().all(Property::is_valid))
    }
}
