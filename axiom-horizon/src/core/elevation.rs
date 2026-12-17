use super::Falloff;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ElevationMode {
    #[default]
    Raise,
    Lower,
    Flatten,
    FlattenUp,
    FlattenDown,
}

pub fn apply_elevation(
    mode: ElevationMode,
    current_y: i32,
    target_y: i32,
    strength: f32,
    distance: f32,
    radius: f32,
    falloff: Falloff,
) -> i32 {
    if !strength.is_finite() || strength <= 0.0 {
        return current_y;
    }

    let amount = strength * falloff.weight(distance, radius);
    match mode {
        ElevationMode::Raise => (current_y as f32 + amount).round() as i32,
        ElevationMode::Lower => (current_y as f32 - amount).round() as i32,
        ElevationMode::Flatten if current_y != target_y => {
            let signed = (i64::from(target_y) - i64::from(current_y)) as f32;
            let step = signed.abs().min(amount) * signed.signum();
            (current_y as f32 + step).round() as i32
        }
        ElevationMode::FlattenUp if current_y < target_y => current_y
            .saturating_add(amount.round() as i32)
            .min(target_y),
        ElevationMode::FlattenDown if current_y > target_y => current_y
            .saturating_sub(amount.round() as i32)
            .max(target_y),
        _ => current_y,
    }
}
