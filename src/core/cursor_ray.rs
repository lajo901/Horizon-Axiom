#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldRay {
    pub origin: [f64; 3],
    pub direction: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayError {
    InvalidViewport,
    InvalidPointer,
    InvalidCamera,
    PointerOutsideViewport,
}

pub fn cursor_ray(
    origin: [f64; 3],
    yaw_degrees: f64,
    pitch_degrees: f64,
    vertical_fov_degrees: f64,
    cursor: [f64; 2],
    viewport: [f64; 2],
) -> Result<WorldRay, RayError> {
    if viewport.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return Err(RayError::InvalidViewport);
    }
    if cursor.iter().any(|v| !v.is_finite()) {
        return Err(RayError::InvalidPointer);
    }
    if cursor[0] < 0.0 || cursor[1] < 0.0 || cursor[0] >= viewport[0] || cursor[1] >= viewport[1] {
        return Err(RayError::PointerOutsideViewport);
    }
    if origin.iter().any(|v| !v.is_finite())
        || !yaw_degrees.is_finite()
        || !pitch_degrees.is_finite()
        || !vertical_fov_degrees.is_finite()
        || !(0.0..180.0).contains(&vertical_fov_degrees)
    {
        return Err(RayError::InvalidCamera);
    }

    let yaw = yaw_degrees.to_radians();
    let pitch = pitch_degrees.to_radians();
    let forward = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let right = [-yaw.cos(), 0.0, -yaw.sin()];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    let ndc_x = 2.0 * cursor[0] / viewport[0] - 1.0;
    let ndc_y = 1.0 - 2.0 * cursor[1] / viewport[1];
    let scale = (vertical_fov_degrees.to_radians() * 0.5).tan();
    let aspect = viewport[0] / viewport[1];
    let mut direction = [0.0; 3];
    for i in 0..3 {
        direction[i] = forward[i] + right[i] * ndc_x * scale * aspect + up[i] * ndc_y * scale;
    }
    let length = direction[0].hypot(direction[1]).hypot(direction[2]);
    if !length.is_finite() || length <= f64::EPSILON {
        return Err(RayError::InvalidCamera);
    }
    for value in &mut direction {
        *value /= length;
    }
    Ok(WorldRay { origin, direction })
}

#[cfg(test)]
mod tests {
    use super::{RayError, cursor_ray};

    #[test]
    fn center_ray_matches_camera_forward_and_is_normalized() {
        let ray = cursor_ray(
            [1.0, 2.0, 3.0],
            0.0,
            0.0,
            90.0,
            [400.0, 300.0],
            [800.0, 600.0],
        )
        .unwrap();
        assert_eq!(ray.origin, [1.0, 2.0, 3.0]);
        assert!((ray.direction[2] - 1.0).abs() < 1e-12);
        assert!((ray.direction.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn pointer_offset_follows_screen_right_and_camera_rotation() {
        let center = cursor_ray([0.0; 3], 0.0, 0.0, 90.0, [50.0, 50.0], [100.0, 100.0]).unwrap();
        let right = cursor_ray([0.0; 3], 0.0, 0.0, 90.0, [75.0, 50.0], [100.0, 100.0]).unwrap();
        let rotated = cursor_ray([0.0; 3], 90.0, 0.0, 90.0, [50.0, 50.0], [100.0, 100.0]).unwrap();
        assert!(right.direction[0] < center.direction[0]);
        assert!(rotated.direction[0] < -0.99);
    }

    #[test]
    fn invalid_and_outside_inputs_are_rejected() {
        assert_eq!(
            cursor_ray([0.0; 3], 0.0, 0.0, 90.0, [0.0; 2], [0.0; 2]),
            Err(RayError::InvalidViewport)
        );
        assert_eq!(
            cursor_ray([0.0; 3], 0.0, 0.0, 90.0, [f64::NAN, 0.0], [10.0; 2]),
            Err(RayError::InvalidPointer)
        );
        assert_eq!(
            cursor_ray([0.0; 3], 0.0, 0.0, 90.0, [10.0, 5.0], [10.0; 2]),
            Err(RayError::PointerOutsideViewport)
        );
        assert_eq!(
            cursor_ray([0.0; 3], 0.0, 0.0, 180.0, [1.0; 2], [10.0; 2]),
            Err(RayError::InvalidCamera)
        );
    }
}
