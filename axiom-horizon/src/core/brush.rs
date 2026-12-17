#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrushShape {
    #[default]
    Sphere,
    Cube,
    Cylinder,
}

impl BrushShape {
    pub fn contains(self, offset: [i32; 3], radius: u32) -> bool {
        let [x, y, z] = offset.map(i128::from);
        let radius = i128::from(radius);
        match self {
            Self::Sphere => x * x + y * y + z * z <= radius * radius,
            Self::Cube => x.abs().max(y.abs()).max(z.abs()) <= radius,
            Self::Cylinder => x * x + z * z <= radius * radius && y.abs() <= radius,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Falloff {
    Constant,
    #[default]
    Linear,
    Smooth,
}

impl Falloff {
    pub fn weight(self, distance: f32, radius: f32) -> f32 {
        if !distance.is_finite() || !radius.is_finite() || distance < 0.0 || radius < 0.0 {
            return 0.0;
        }
        if radius == 0.0 {
            return if distance == 0.0 { 1.0 } else { 0.0 };
        }

        let edge = (distance / radius).clamp(0.0, 1.0);
        match self {
            Self::Constant => 1.0,
            Self::Linear => 1.0 - edge,
            Self::Smooth => 1.0 - edge * edge * (3.0 - 2.0 * edge),
        }
    }
}
