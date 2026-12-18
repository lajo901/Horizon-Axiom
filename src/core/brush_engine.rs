use super::{BrushShape, Falloff};

pub const DEFAULT_MAX_BRUSH_SAMPLES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dimensionality {
    TwoD,
    #[default]
    ThreeD,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orientation {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushConfig {
    pub shape: BrushShape,
    pub center: [f64; 3],
    pub radii: [f64; 3],
    pub inner_radius: f64,
    pub falloff: Falloff,
    pub strength: f64,
    pub orientation: Orientation,
    pub dimensionality: Dimensionality,
}

impl BrushConfig {
    pub fn validate(self) -> Result<Self, BrushError> {
        if self.center.iter().any(|v| !v.is_finite())
            || self.radii.iter().any(|v| !v.is_finite() || *v < 0.0)
            || !self.inner_radius.is_finite()
            || !self.strength.is_finite()
            || ![
                self.orientation.yaw,
                self.orientation.pitch,
                self.orientation.roll,
            ]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(BrushError::NonFinite);
        }
        if self.strength < 0.0 || self.strength > 1.0 {
            return Err(BrushError::InvalidStrength);
        }
        if self.inner_radius < 0.0 || self.inner_radius > 1.0 {
            return Err(BrushError::InvalidInnerRadius);
        }
        if self.radii[0] == 0.0
            || self.radii[2] == 0.0
            || (self.dimensionality == Dimensionality::ThreeD && self.radii[1] == 0.0)
        {
            return Err(BrushError::ZeroRadius);
        }
        Ok(self)
    }

    pub fn sample(self, block: [i32; 3]) -> Result<BrushSample, BrushError> {
        let config = self.validate()?;
        let world = [
            f64::from(block[0]) + 0.5 - config.center[0],
            f64::from(block[1]) + 0.5 - config.center[1],
            f64::from(block[2]) + 0.5 - config.center[2],
        ];
        let local = world_to_local(world, config.orientation);
        let normalized = [
            local[0] / config.radii[0],
            local[1] / config.radii[1],
            local[2] / config.radii[2],
        ];
        let distance = match (config.shape, config.dimensionality) {
            (BrushShape::Sphere, Dimensionality::ThreeD) => length(normalized),
            (BrushShape::Sphere, Dimensionality::TwoD) => normalized[0].hypot(normalized[2]),
            (BrushShape::Cube, Dimensionality::ThreeD) => {
                normalized.iter().fold(0.0_f64, |a, b| a.max(b.abs()))
            }
            (BrushShape::Cube, Dimensionality::TwoD) => {
                normalized[0].abs().max(normalized[2].abs())
            }
            (BrushShape::Cylinder, Dimensionality::ThreeD) => {
                normalized[0].hypot(normalized[2]).max(normalized[1].abs())
            }
            (BrushShape::Cylinder, Dimensionality::TwoD) => normalized[0].hypot(normalized[2]),
        };
        let inside = distance <= 1.0;
        let inner = config.inner_radius;
        let t = if distance <= inner {
            0.0
        } else {
            (distance - inner) / (1.0 - inner)
        };
        let fade = match config.falloff {
            Falloff::Constant => {
                if distance <= inner {
                    1.0
                } else {
                    0.0
                }
            }
            Falloff::Linear => 1.0 - t,
            Falloff::Smooth => 1.0 - t * t * (3.0 - 2.0 * t),
        };
        let weight = if inside {
            (fade * config.strength).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Ok(BrushSample {
            inside,
            normalized_distance: distance,
            weight,
            local_position: local,
        })
    }

    pub fn enumerate(self, max_samples: usize) -> Result<Vec<[i32; 3]>, BrushError> {
        let config = self.validate()?;
        if max_samples == 0 {
            return Err(BrushError::SampleLimit { limit: 0 });
        }
        let bounds = rotated_bounds(config);
        let ranges = bounds.map(|(min, max)| {
            let lo = (min - 0.5).ceil();
            let hi = (max - 0.5).floor();
            if !lo.is_finite()
                || !hi.is_finite()
                || lo < i32::MIN as f64
                || hi > i32::MAX as f64
                || lo > hi
            {
                None
            } else {
                Some((lo as i64, hi as i64))
            }
        });
        if ranges.iter().any(Option::is_none) {
            return Err(BrushError::CoordinateOverflow);
        }
        let [(x0, x1), (y0, y1), (z0, z1)] = ranges.map(Option::unwrap);
        let count = [x1 - x0 + 1, y1 - y0 + 1, z1 - z0 + 1]
            .into_iter()
            .try_fold(1_u128, |a, b| a.checked_mul(b as u128))
            .ok_or(BrushError::CoordinateOverflow)?;
        if count > max_samples as u128 {
            return Err(BrushError::SampleLimit { limit: max_samples });
        }
        let mut out = Vec::with_capacity(count as usize);
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    let pos = [x as i32, y as i32, z as i32];
                    if self.sample(pos)?.inside {
                        out.push(pos);
                    }
                }
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushSample {
    pub inside: bool,
    pub normalized_distance: f64,
    pub weight: f64,
    pub local_position: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrushError {
    NonFinite,
    InvalidStrength,
    InvalidInnerRadius,
    ZeroRadius,
    CoordinateOverflow,
    SampleLimit { limit: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BrushStroke {
    config: BrushConfig,
    centers: Vec<[f64; 3]>,
    cancelled: bool,
}

impl BrushStroke {
    pub fn new(config: BrushConfig, start: [f64; 3]) -> Result<Self, BrushError> {
        let config = config.validate()?;
        if start.iter().any(|v| !v.is_finite()) {
            return Err(BrushError::NonFinite);
        }
        Ok(Self {
            config,
            centers: vec![start],
            cancelled: false,
        })
    }
    pub fn push(&mut self, end: [f64; 3]) -> Result<(), BrushError> {
        if self.cancelled {
            return Ok(());
        }
        if end.iter().any(|v| !v.is_finite()) {
            return Err(BrushError::NonFinite);
        }
        let start = *self
            .centers
            .last()
            .expect("stroke always starts with a center");
        let distance = length([end[0] - start[0], end[1] - start[1], end[2] - start[2]]);
        let min_radius = if self.config.dimensionality == Dimensionality::TwoD {
            self.config.radii[0].min(self.config.radii[2])
        } else {
            self.config
                .radii
                .iter()
                .copied()
                .fold(f64::INFINITY, f64::min)
        };
        let spacing = (min_radius * 0.5).min(0.25);
        let steps_f = (distance / spacing).ceil().max(1.0);
        if !steps_f.is_finite() || steps_f > 1_048_576.0 {
            return Err(BrushError::SampleLimit { limit: 1_048_576 });
        }
        let steps = steps_f as usize;
        if self.centers.len().saturating_add(steps) > 1_048_576 {
            return Err(BrushError::SampleLimit { limit: 1_048_576 });
        }
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let point = [
                start[0] + (end[0] - start[0]) * t,
                start[1] + (end[1] - start[1]) * t,
                start[2] + (end[2] - start[2]) * t,
            ];
            if self.centers.last().is_none_or(|p| *p != point) {
                self.centers.push(point);
            }
        }
        Ok(())
    }
    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.centers.clear();
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    pub fn centers(&self) -> &[[f64; 3]] {
        &self.centers
    }
    pub fn block_influences(&self, max_samples: usize) -> Result<Vec<([i32; 3], f64)>, BrushError> {
        if self.cancelled {
            return Ok(Vec::new());
        }
        let mut values = std::collections::BTreeMap::new();
        for center in &self.centers {
            let mut config = self.config;
            config.center = *center;
            for pos in config.enumerate(max_samples)? {
                let weight = config.sample(pos)?.weight;
                values
                    .entry(pos)
                    .and_modify(|w: &mut f64| *w = w.max(weight))
                    .or_insert(weight);
                if values.len() > max_samples {
                    return Err(BrushError::SampleLimit { limit: max_samples });
                }
            }
        }
        Ok(values.into_iter().collect())
    }
}

fn length(v: [f64; 3]) -> f64 {
    v[0].hypot(v[1]).hypot(v[2])
}
fn world_to_local(v: [f64; 3], o: Orientation) -> [f64; 3] {
    let (sy, cy) = o.yaw.sin_cos();
    let (sp, cp) = o.pitch.sin_cos();
    let (sr, cr) = o.roll.sin_cos();
    let y = [cy * v[0] - sy * v[2], v[1], sy * v[0] + cy * v[2]];
    let p = [y[0], cp * y[1] + sp * y[2], -sp * y[1] + cp * y[2]];
    [cr * p[0] + sr * p[1], -sr * p[0] + cr * p[1], p[2]]
}
fn rotated_bounds(c: BrushConfig) -> [(f64, f64); 3] {
    let a = c.orientation.yaw;
    let p = c.orientation.pitch;
    let r = c.orientation.roll;
    let matrix = rotation_matrix(a, p, r);
    let local = [c.radii[0], c.radii[1], c.radii[2]];
    let ext = std::array::from_fn::<_, 3, _>(|i| {
        (0..3).map(|j| matrix[i][j].abs() * local[j]).sum::<f64>()
    });
    std::array::from_fn(|i| (c.center[i] - ext[i], c.center[i] + ext[i]))
}
fn rotation_matrix(yaw: f64, pitch: f64, roll: f64) -> [[f64; 3]; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    [
        [cy * cr + sy * sp * sr, -cy * sr + sy * sp * cr, -sy * cp],
        [cp * sr, cp * cr, -sp],
        [-sy * cr + cy * sp * sr, sy * sr + cy * sp * cr, cy * cp],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config(shape: BrushShape) -> BrushConfig {
        BrushConfig {
            shape,
            center: [0.5; 3],
            radii: [1.0; 3],
            inner_radius: 0.0,
            falloff: Falloff::Linear,
            strength: 1.0,
            orientation: Orientation::default(),
            dimensionality: Dimensionality::ThreeD,
        }
    }
    #[test]
    fn sample_handles_fractional_centers_and_boundaries() {
        let c = config(BrushShape::Sphere);
        assert!(c.sample([0, 0, 0]).unwrap().inside);
        assert!(!c.sample([2, 0, 0]).unwrap().inside);
    }
    #[test]
    fn linear_smooth_and_cylinder_boundaries_are_distinct() {
        let mut c = config(BrushShape::Sphere);
        c.center = [0.75, 0.5, 0.5];
        assert!((c.sample([0, 0, 0]).unwrap().weight - 0.75).abs() < 1e-9);
        c.falloff = Falloff::Smooth;
        assert!(c.sample([0, 0, 0]).unwrap().weight > 0.75);
        c = config(BrushShape::Cylinder);
        assert!(c.sample([1, 0, 0]).unwrap().inside);
        assert!(!c.sample([1, 2, 0]).unwrap().inside);
    }
    #[test]
    fn inner_radius_and_constant_transition_are_explicit() {
        let mut c = config(BrushShape::Cube);
        c.inner_radius = 0.5;
        c.falloff = Falloff::Constant;
        assert_eq!(c.sample([0, 0, 0]).unwrap().weight, 1.0);
        assert_eq!(c.sample([1, 0, 0]).unwrap().weight, 0.0);
    }
    #[test]
    fn invalid_values_are_rejected() {
        let mut c = config(BrushShape::Cube);
        c.strength = 2.0;
        assert_eq!(c.validate(), Err(BrushError::InvalidStrength));
        c.strength = 1.0;
        c.radii[0] = f64::NAN;
        assert_eq!(c.validate(), Err(BrushError::NonFinite));
    }
    #[test]
    fn enumeration_is_sorted_unique_and_bounded() {
        let points = config(BrushShape::Cube).enumerate(100).unwrap();
        assert_eq!(points.len(), 27);
        assert!(points.windows(2).all(|w| w[0] < w[1]));
        assert!(matches!(
            config(BrushShape::Cube).enumerate(2),
            Err(BrushError::SampleLimit { .. })
        ));
    }
    #[test]
    fn negative_positions_and_coordinate_overflow_are_handled() {
        let mut c = config(BrushShape::Cube);
        c.center = [-2.5; 3];
        assert!(
            c.enumerate(100)
                .unwrap()
                .iter()
                .all(|p| p.iter().all(|v| *v < 0))
        );
        c.center[0] = f64::from(i32::MAX) + 0.5;
        assert_eq!(c.enumerate(100), Err(BrushError::CoordinateOverflow));
    }
    #[test]
    fn rotation_changes_local_sampling() {
        let mut c = config(BrushShape::Cube);
        c.radii = [2.0, 0.5, 0.5];
        let before = c.sample([0, 0, 1]).unwrap().inside;
        c.orientation.yaw = std::f64::consts::FRAC_PI_2;
        assert_ne!(before, c.sample([0, 0, 1]).unwrap().inside);
    }
    #[test]
    fn strokes_interpolate_and_merge_overlap_by_max_weight() {
        let c = config(BrushShape::Cube);
        let mut s = BrushStroke::new(c, [0.5; 3]).unwrap();
        s.push([5.5, 0.5, 0.5]).unwrap();
        assert!(s.centers().len() > 2);
        let out = s.block_influences(10_000).unwrap();
        assert!(out.windows(2).all(|w| w[0].0 < w[1].0));
        s.cancel();
        assert!(s.block_influences(10).unwrap().is_empty());
    }
}
