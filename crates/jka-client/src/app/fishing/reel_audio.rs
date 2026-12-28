//! Short movement-driven reel cues using the existing local sound presenter.
//! The clips are 100 ms; the caller triggers on actual spool motion.
const PERIOD: f32 = 0.1;

const WIND: [[&str; 3]; 3] = [
    ["sound/japro/fishing/reel_audio/wind_slow_0.wav", "sound/japro/fishing/reel_audio/wind_slow_1.wav", "sound/japro/fishing/reel_audio/wind_slow_2.wav"],
    ["sound/japro/fishing/reel_audio/wind_mid_0.wav", "sound/japro/fishing/reel_audio/wind_mid_1.wav", "sound/japro/fishing/reel_audio/wind_mid_2.wav"],
    ["sound/japro/fishing/reel_audio/wind_fast_0.wav", "sound/japro/fishing/reel_audio/wind_fast_1.wav", "sound/japro/fishing/reel_audio/wind_fast_2.wav"],
];
const PAYOUT: [[&str; 3]; 3] = [
    ["sound/japro/fishing/reel_audio/payout_slow_0.wav", "sound/japro/fishing/reel_audio/payout_slow_1.wav", "sound/japro/fishing/reel_audio/payout_slow_2.wav"],
    ["sound/japro/fishing/reel_audio/payout_mid_0.wav", "sound/japro/fishing/reel_audio/payout_mid_1.wav", "sound/japro/fishing/reel_audio/payout_mid_2.wav"],
    ["sound/japro/fishing/reel_audio/payout_fast_0.wav", "sound/japro/fishing/reel_audio/payout_fast_1.wav", "sound/japro/fishing/reel_audio/payout_fast_2.wav"],
 ];

pub(in crate::app) fn clip_path(inward: bool, metres_per_second: f32, time: f32) -> &'static str {
    let tier = if metres_per_second < 0.4 { 0 } else if metres_per_second < 1.0 { 1 } else { 2 };
    let variation = (((time.max(0.0) + 0.000_01) / PERIOD).floor() as usize) % 3;
    (if inward { &WIND } else { &PAYOUT })[tier][variation]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direction_and_speed_choose_distinct_samples() {
        assert!(clip_path(true,0.2,0.1).contains("wind_slow"));
        assert!(clip_path(false,2.0,0.1).contains("payout_fast"));
        assert_ne!(clip_path(true,1.3,0.1),clip_path(true,1.3,0.2));
    }
}
