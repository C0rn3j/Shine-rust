use crate::renderer::formats::resource::ShaderWave;

/// Maximum number of `Move` stages per particle stage (`MAX_PART_MOVE_STAGES` in `RendOGL.dll`).
pub(in crate::frontend::map_view) const MAX_PART_MOVE_STAGES: usize = 4;

/// Movement stage kind matching `ParseParticleMovementStage` (`0x2002ea70`) and
/// `ApplyParticleMovementStages` (`0x2002d380`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum ParticleMovementKind {
    /// `0`: global-time waveform displacement along `movement_axis`.
    Wave,
    /// `1`: global-time waveform rotation (degrees) around `movement_axis`.
    Whirl,
    /// `2`: remaining/initial-life waveform scaling of `position.x` and `position.y` (z unchanged).
    Squeeze,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::map_view) struct ParticleMovementStage {
    pub(in crate::frontend::map_view) kind: ParticleMovementKind,
    pub(in crate::frontend::map_view) waveform: ShaderWave,
}

/// Whirl builds a basis from the scripted axis, including its length.
pub(in crate::frontend::map_view) fn rotate_vector_around_axis(axis: [f32; 3], vec: [f32; 3], angle_deg: f32) -> [f32; 3] {
    if axis == [0., 0., 1.] {
        // 20001bf9 uses double constants for radians. The rotation matrix
        // stores f32 coefficients, then 20001cba rounds each dot product once.
        let (s, c) = super::super::render_surfaces::axis_sin_cos(angle_deg);
        let (s, c) = (f64::from(s), f64::from(c));
        let [x, y, z] = vec.map(f64::from);
        return [(x * c - y * s) as f32, (x * s + y * c) as f32, z as f32];
    }
    let length_squared = |v: [f32; 3]| v.map(f64::from).iter().map(|x| x*x).sum::<f64>();
    let len_sq = length_squared(axis);
    if len_sq < 1e-12 || !len_sq.is_finite() {
        return vec;
    }
    // SubtractScaledAxisComponent (20001cf0) scales both the projection
    // and the axis by 1/length². For SonicCloud's random VarDir this
    // stretches the cloud even when the waveform angle is close to zero.
    let mut least = 0;
    for i in 1..3 {
        if axis[i].abs() < axis[least].abs() { least = i; }
    }
    let projection = (f64::from(axis[least]) / len_sq) as f32;
    let right = std::array::from_fn(|i| {
        let scaled = f64::from(axis[i]) / len_sq;
        let scaled = if i == 2 { scaled } else { f64::from(scaled as f32) };
        (f64::from(i == least) - scaled * f64::from(projection)) as f32
    });
    let length = length_squared(right).sqrt();
    if length == 0. { return vec; }
    let right = right.map(|v| f64::from((f64::from(v) / length) as f32));
    let axis = axis.map(f64::from);
    let up: [f64; 3] = std::array::from_fn(|i| {
        let (j,k) = ((i+1)%3, (i+2)%3);
        f64::from((axis[j]*right[k] - axis[k]*right[j]) as f32)
    });
    let (s, c) = super::super::render_surfaces::axis_sin_cos(angle_deg);
    let (s,c) = (f64::from(s), f64::from(c));
    // Both 20001e50 matrix products round before the final vector multiply.
    std::array::from_fn(|i| {
        let x = f64::from((right[i]*c + up[i]*s) as f32);
        let y = f64::from((up[i]*c - right[i]*s) as f32);
        (0..3).map(|j| {
            let m = (x*right[j] + y*up[j] + axis[i]*axis[j]) as f32;
            f64::from(m) * f64::from(vec[j])
        }).sum::<f64>() as f32
    })
}

pub(super) fn apply_movement_stages(
    position: &mut [f32; 3],
    movement_axis: [f32; 3],
    life_remaining: i32,
    life_initial: i32,
    stages: &[ParticleMovementStage],
    squeeze_scale: f32,
    time_sec: f32,
) {
    for stage in stages {
        // Wave and Whirl both use EvaluateEffectorWaveformAtGlobalTime.
        let global_wave = || {
            let wave = stage.waveform;
            if matches!(wave.kind, crate::renderer::formats::resource::ShaderWaveKind::Sin) {
                let phase = f64::from(time_sec) * f64::from(wave.freq) + f64::from(wave.phase);
                let index = (phase * 1024.).round_ties_even() as i64 & 1023;
                super::super::WAVE_SINE[index as usize].mul_add(wave.amp, wave.base)
            } else {
                wave.eval(time_sec)
            }
        };
        match stage.kind {
            ParticleMovementKind::Wave => {
                let s = global_wave();
                for i in 0..3 {
                    position[i] = s.mul_add(movement_axis[i], position[i]);
                }
            }
            ParticleMovementKind::Whirl => {
                let angle_deg = global_wave();
                *position = rotate_vector_around_axis(movement_axis, *position, angle_deg);
            }
            ParticleMovementKind::Squeeze => {
                // OG EvaluateEffectorWaveformAtInput (0x20042050) with life_remaining / life_initial.
                // OG x87 store at 0x2002d472 restores original z, so only x and y scale.
                let life_ratio = if life_initial > 0 {
                    life_remaining as f32 / life_initial as f32
                } else {
                    0.0
                };
                let s = stage.waveform.eval(life_ratio);
                position[0] *= s;
                position[1] *= s;
            }
        }
    }
    if squeeze_scale != 0.0 && life_initial > 0 {
        let s = (life_remaining as f32 / life_initial as f32) * squeeze_scale;
        position[0] *= s;
        position[1] *= s;
    }
}
