//! Poses for player-shaped bodies (your reflection in mirrors and the
//! characters in cutscenes): walk cycle, crouch, head look, held items and
//! the same gestures as the first-person arms.

use bevy::prelude::*;

use crate::body::BodyPose;
use crate::viewmodel::Gesture;

/// Crouch pose: both legs swing forward into a squat. The chibi legs have no
/// knees, so the hips drop exactly as far as the legs rise (see
/// [`hip_drop`]) and the feet stay on the floor.
pub const CROUCH_THIGH: f32 = 1.0;

/// How far the hips drop so the lower foot rests on the floor, for the two
/// legs' swing angles (the angle the body actually turns them by).
pub fn hip_drop(swing: [f32; 2]) -> f32 {
    crate::body::LEG_LENGTH * (1.0 - swing[0].cos().max(swing[1].cos()))
}

/// Angle a leg is really turned by (see `body::apply_poses`: a bent calf
/// bends the whole leg a little less).
fn leg_swing(pose: &BodyPose, i: usize) -> f32 {
    pose.thigh[i] - pose.calf[i] * 0.35
}

/// Pose for a player body from its shared state: walking, running,
/// crouching, holding items and gestures. Also used by cutscene actors.
pub fn pose_for(speed: f32, phase: f32, crouch: f32, pitch: f32, right: bool, left: bool, gesture: Gesture, envelope: f32) -> BodyPose {
    let walk = (speed / crate::player::WALK_SPEED).min(1.6);
    let ph = phase * 0.5;
    let swing = ph.sin() * 0.55 * walk;
    let c = crouch;
    let mut pose = BodyPose { lean: 0.35 * c, head: -pitch * 0.8 - 0.2 * c, ..default() };
    for (i, sgn) in [(0usize, 1.0f32), (1, -1.0)] {
        let s = swing * sgn;
        pose.thigh[i] = s * (1.0 - 0.6 * c) + CROUCH_THIGH * c;
        pose.calf[i] = ((ph.sin() * sgn).max(0.0) * 0.7 * walk) * (1.0 - c);
        let held = if i == 0 { right } else { left };
        pose.arm[i] = if held { 0.75 } else { -s * 0.8 };
        pose.forearm[i] = if held { 0.6 } else { 0.2 };
    }
    // Feet on the floor whatever the legs are doing (squatting, striding).
    pose.drop = hip_drop([leg_swing(&pose, 0), leg_swing(&pose, 1)]);
    let e = envelope;
    match gesture {
        Gesture::Reach => pose.arm[0] += 0.8 * e,
        Gesture::Use => {
            pose.arm[0] += 1.4 * e;
            pose.forearm[0] += 1.0 * e;
        }
        Gesture::Flinch => {
            pose.arm[0] += 0.6 * e;
            pose.arm[1] += 0.6 * e;
            pose.arm_roll = [0.3 * e, 0.3 * e];
        }
        Gesture::Swap => pose.arm[0] -= 0.6 * e,
        _ => {}
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_stay_on_the_floor() {
        // Crouched, standing and mid-stride: the lower sole is at floor level
        // (hips at LEG_LENGTH - drop, the foot LEG_LENGTH·cos(swing) below).
        for (speed, phase, crouch) in [(0.0, 0.0, 1.0), (0.0, 0.0, 0.0), (4.0, 1.3, 0.0), (2.0, 2.0, 1.0), (1.0, 0.7, 0.5)] {
            let pose = pose_for(speed, phase, crouch, 0.0, false, false, Gesture::None, 0.0);
            let hips = crate::body::LEG_LENGTH - pose.drop;
            let lowest = (0..2).map(|i| hips - crate::body::LEG_LENGTH * leg_swing(&pose, i).cos()).fold(f32::INFINITY, f32::min);
            assert!(lowest.abs() < 1e-4, "speed {speed} crouch {crouch}: sole at {lowest}");
            assert!(pose.drop < crate::body::LEG_LENGTH * 0.6, "the body stays above the floor");
        }
    }
}
