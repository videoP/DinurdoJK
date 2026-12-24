//! Single-snapshot, client-only emote identifier codec for JKA protocol 26.
//!
//! This uses *existing* 16-bit usercmd view angles and server-replicated
//! `entityState_t.apos.trBase`. No wire changes, server patches, or userinfo.
//! Version 2 uses 13 ID bits and 9 signature bits in the same 22 angle bits.
//! Its magic is only a probabilistic check, NOT peer authentication.

pub const EMOTE_ID_BITS: u32 = 13;
pub const ANGLE_PAYLOAD_BITS: u32 = 11;
pub const EMOTE_CAPACITY: u16 = 1 << EMOTE_ID_BITS;
// Reserved v2 IDs. 8191 remains STOP. 8128..8159 reference a player
// instead of a catalog emote, retaining the existing aim-angle transport.
pub const MATCH_BASE_ID: u16 = 8128;
pub const MATCH_CLIENT_COUNT: u16 = 32;
// 6080..8127: fishing casts, 4 rods x 4 lure types x 128 strengths. Not catalog IDs.
pub const FISH_ROD_COUNT: u16 = 4;
pub const FISH_LURE_COUNT: u16 = 4;
pub const FISH_POWER_LEVELS: u16 = 128;
pub const FISH_CAST_BASE: u16 = MATCH_BASE_ID - FISH_ROD_COUNT * FISH_LURE_COUNT * FISH_POWER_LEVELS;
// 5568..6079: a fish on its way to a landed cast, 32 species x 16 sizes. Sent in
// the aim alone, without a taunt. Not catalog IDs.
pub const FISH_SPECIES_COUNT: u16 = 32;
pub const FISH_SIZE_LEVELS: u16 = 16;
pub const FISH_APPROACH_BASE: u16 = FISH_CAST_BASE - FISH_SPECIES_COUNT * FISH_SIZE_LEVELS;
// 5536..5567: this player's line caught the line of client 0..31. Sent in the aim
// alone, shortly before STOP. Not catalog IDs.
pub const FISH_TANGLE_BASE: u16 = FISH_APPROACH_BASE - MATCH_CLIENT_COUNT;
// 8160..8163: the first fishing build's bobber casts, four strengths. Read only.
const FISH_CAST_V1_BASE: u16 = 8160;

pub fn fishing_cast_id(rod: u8, lure: u8, power: f32) -> u16 {
    let rod = u16::from(rod).min(FISH_ROD_COUNT - 1);
    let lure = u16::from(lure).min(FISH_LURE_COUNT - 1);
    let level = (power.clamp(0.0, 1.0) * f32::from(FISH_POWER_LEVELS - 1)).round() as u16;
    FISH_CAST_BASE + (rod * FISH_LURE_COUNT + lure) * FISH_POWER_LEVELS + level
}

/// Rod type, lure type and 0..1 strength of a cast ID.
pub fn fishing_cast(id: u16) -> Option<(u8, u8, f32)> {
    if (FISH_CAST_BASE..MATCH_BASE_ID).contains(&id) {
        let value = id - FISH_CAST_BASE;
        let setup = value / FISH_POWER_LEVELS;
        return Some(((setup / FISH_LURE_COUNT) as u8, (setup % FISH_LURE_COUNT) as u8,
            f32::from(value % FISH_POWER_LEVELS) / f32::from(FISH_POWER_LEVELS - 1)));
    }
    (FISH_CAST_V1_BASE..FISH_CAST_V1_BASE + 4).contains(&id)
        .then(|| (0, 0, f32::from(id - FISH_CAST_V1_BASE) / 3.0))
}

/// `size` is 0..1 within the species' weight range.
pub fn fish_approach_id(species: usize, size: f32) -> Option<u16> {
    let species = u16::try_from(species).ok().filter(|&species| species < FISH_SPECIES_COUNT)?;
    let level = (size.clamp(0.0, 1.0) * f32::from(FISH_SIZE_LEVELS - 1)).round() as u16;
    Some(FISH_APPROACH_BASE + species * FISH_SIZE_LEVELS + level)
}

/// Species and 0..1 size of an approaching fish.
pub fn fish_approach(id: u16) -> Option<(usize, f32)> {
    let value = (FISH_APPROACH_BASE..FISH_CAST_BASE).contains(&id).then(|| id - FISH_APPROACH_BASE)?;
    Some((usize::from(value / FISH_SIZE_LEVELS), f32::from(value % FISH_SIZE_LEVELS) / f32::from(FISH_SIZE_LEVELS - 1)))
}

pub fn fish_tangle_id(client: u16) -> Option<u16> {
    (client < MATCH_CLIENT_COUNT).then(|| FISH_TANGLE_BASE + client)
}

/// Client whose line the sender's line caught.
pub fn fish_tangle(id: u16) -> Option<u16> {
    (FISH_TANGLE_BASE..FISH_APPROACH_BASE).contains(&id).then(|| id - FISH_TANGLE_BASE)
}

pub fn match_reference_id(client: u16) -> Option<u16> {
    (client < MATCH_CLIENT_COUNT).then(|| MATCH_BASE_ID + client)
}

pub fn match_source_client(id: u16) -> Option<u16> {
    (MATCH_BASE_ID..MATCH_BASE_ID + MATCH_CLIENT_COUNT)
        .contains(&id)
        .then(|| id - MATCH_BASE_ID)
}
pub const SIGNATURE: u16 = 0x16d; // version 2; immutable once deployed
const MASK: u16 = (1 << ANGLE_PAYLOAD_BITS) - 1;
const PERIOD: i32 = 1 << ANGLE_PAYLOAD_BITS;

/// Preserve the nearest original angle while choosing an exact low-bit codeword.
/// The worst-case signed difference is 1024 short steps = 5.625 degrees.
pub fn nearest_angle_short(original: i32, desired_low: u16) -> i32 {
    let current = original & i32::from(MASK);
    let wanted = i32::from(desired_low & MASK);
    let delta = (wanted - current + PERIOD / 2).rem_euclid(PERIOD) - PERIOD / 2;
    original.wrapping_add(delta) & 0xffff
}

pub fn payload(id: u16) -> Option<u32> {
    (id < EMOTE_CAPACITY).then_some((u32::from(SIGNATURE) << EMOTE_ID_BITS) | u32::from(id))
}

/// `delta_angles` is the server-side additive correction to usercmd angles.
/// The raw outgoing *command* gets the inverse correction so that the server's
/// subsequent viewangles, not merely the command values, contain the payload.
/// Returns None when pitch is too near a clamp to preserve the encoded bits.
pub fn encode_cmd_angles(cmd: &mut [i32; 3], delta_angles: [i32; 3], id: u16) -> bool {
    let Some(bits) = payload(id) else { return false };
    let yaw = 1usize;
    let pitch = 0usize;
    let encoded_yaw = nearest_angle_short(cmd[yaw].wrapping_add(delta_angles[yaw]), (bits & u32::from(MASK)) as u16);
    let encoded_pitch = nearest_angle_short(cmd[pitch].wrapping_add(delta_angles[pitch]), (bits >> ANGLE_PAYLOAD_BITS) as u16);
    // OpenJK PM_UpdateViewAngles clamps the pitch to approximately +/-89
    // degrees. If that clamp would change this packet, do not claim success.
    let pitch_degrees = short_to_signed_degrees(encoded_pitch);
    if !(-88.0..=88.0).contains(&pitch_degrees) {
        return false;
    }
    cmd[yaw] = encoded_yaw.wrapping_sub(delta_angles[yaw]) & 0xffff;
    cmd[pitch] = encoded_pitch.wrapping_sub(delta_angles[pitch]) & 0xffff;
    true
}

fn short_to_signed_degrees(short: i32) -> f64 {
    let signed = (short as i16) as f64;
    signed * (360.0 / 65536.0)
}

/// Decode the un-interpolated raw snapshot degrees (not client-render angles).
/// Rounds to the nearest JKA 16-bit short to tolerate float32 serialization.
fn degrees_to_short(degrees: f32) -> Option<u16> {
    if !degrees.is_finite() { return None; }
    let steps = ((degrees as f64) * (65536.0 / 360.0)).round() as i64;
    Some((steps & 65535) as u16)
}

pub fn decode_snapshot_angles(yaw_degrees: f32, pitch_degrees: f32) -> Option<u16> {
    let yaw = u32::from(degrees_to_short(yaw_degrees)? & MASK);
    let pitch = u32::from(degrees_to_short(pitch_degrees)? & MASK);
    let packet = yaw | (pitch << ANGLE_PAYLOAD_BITS);
    if (packet >> EMOTE_ID_BITS) as u16 != SIGNATURE { return None; }
    Some((packet & u32::from(EMOTE_CAPACITY - 1)) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_tangles_round_trip_apart_from_other_ids() {
        for client in 0..MATCH_CLIENT_COUNT {
            let id = fish_tangle_id(client).unwrap();
            assert_eq!(fish_tangle(id), Some(client));
            assert!(fish_approach(id).is_none() && fishing_cast(id).is_none() && match_source_client(id).is_none());
        }
        assert_eq!(fish_tangle_id(MATCH_CLIENT_COUNT), None);
        assert_eq!(fish_tangle(FISH_TANGLE_BASE - 1), None);
        assert_eq!(fish_tangle(FISH_APPROACH_BASE), None);
    }

    #[test]
    fn match_refs_round_trip_without_overlapping_stop() {
        for client in 0..MATCH_CLIENT_COUNT {
            let id = match_reference_id(client).unwrap();
            assert_eq!(match_source_client(id), Some(client));
            let mut cmd = [2048, 16384, 0];
            assert!(encode_cmd_angles(&mut cmd, [0; 3], id));
            let pitch = short_to_signed_degrees(cmd[0]) as f32;
            let yaw = (cmd[1] as f64 * (360.0 / 65536.0)) as f32;
            assert_eq!(match_source_client(decode_snapshot_angles(yaw, pitch).unwrap()), Some(client));
        }
        assert_eq!(match_reference_id(32), None);
        assert_eq!(match_source_client(8191), None); // STOP
        assert_eq!(match_source_client(4200), None); // ordinary catalog ID
    }

    #[test]
    fn fishing_casts_round_trip_inside_their_reserved_range() {
        for setup in 0..(FISH_ROD_COUNT * FISH_LURE_COUNT) as u8 {
            let (rod, lure) = (setup / FISH_LURE_COUNT as u8, setup % FISH_LURE_COUNT as u8);
            for level in 0..FISH_POWER_LEVELS {
                let power = f32::from(level) / f32::from(FISH_POWER_LEVELS - 1);
                let id = fishing_cast_id(rod, lure, power);
                assert!((FISH_CAST_BASE..MATCH_BASE_ID).contains(&id));
                assert_eq!(match_source_client(id), None);
                assert_eq!(fishing_cast(id), Some((rod, lure, power)));
            }
        }
        assert_eq!(fishing_cast(8163), Some((0, 0, 1.0))); // first fishing build
        assert_eq!(fishing_cast(FISH_CAST_BASE - 1), None);
        assert_eq!(fishing_cast(MATCH_BASE_ID), None);
        assert_eq!(fishing_cast(8191), None); // STOP
    }

    #[test]
    fn approaching_fish_round_trip_apart_from_casts() {
        for species in 0..usize::from(FISH_SPECIES_COUNT) {
            for level in 0..FISH_SIZE_LEVELS {
                let size = f32::from(level) / f32::from(FISH_SIZE_LEVELS - 1);
                let id = fish_approach_id(species, size).unwrap();
                assert_eq!(fish_approach(id), Some((species, size)));
                assert_eq!(fishing_cast(id), None);
            }
        }
        assert_eq!(fish_approach_id(usize::from(FISH_SPECIES_COUNT), 0.0), None);
        assert_eq!(fish_approach(FISH_APPROACH_BASE - 1), None);
        assert_eq!(fish_approach(FISH_CAST_BASE), None);
    }

    #[test]
    fn all_emotes_and_aim_quadrants_round_trip() {
        for id in 0..EMOTE_CAPACITY {
            for &(pitch, yaw) in &[(0, 0), (8192, 16384), (61000, 65000), (1300, 30000)] {
                let mut cmd = [pitch, yaw, 0];
                assert!(encode_cmd_angles(&mut cmd, [0; 3], id));
                let pitch_float = short_to_signed_degrees(cmd[0]) as f32;
                let yaw_float = (cmd[1] as f64 * (360.0 / 65536.0)) as f32;
                assert_eq!(decode_snapshot_angles(yaw_float, pitch_float), Some(id));
            }
        }
    }

    #[test]
    fn delta_angles_are_compensated() {
        let mut cmd = [1700, 21900, 0];
        let delta = [124, 28000, 0];
        assert!(encode_cmd_angles(&mut cmd, delta, 1799));
        let yaw = ((cmd[1] + delta[1]) & 65535) as f32 * (360.0 / 65536.0);
        let pitch = short_to_signed_degrees((cmd[0] + delta[0]) & 65535) as f32;
        assert_eq!(decode_snapshot_angles(yaw, pitch), Some(1799));
    }

    #[test]
    fn invalid_ids_and_clamped_pitch_are_safe() {
        assert_eq!(payload(EMOTE_CAPACITY), None);
        let mut cmd = [-16000, 0, 0];
        assert!(!encode_cmd_angles(&mut cmd, [0; 3], 23));
    }

    #[test]
    fn max_adjustment_is_bounded() {
        for original in (0..65536).step_by(53) {
            let encoded = nearest_angle_short(original, 1799);
            let delta = ((encoded - original + 32768) & 65535) - 32768;
            assert!(delta.abs() <= 1024);
        }
    }
}
