//! DinurdoJK client-side appearance overlay in *existing* protocol-26 color fields.
//! The numeric prefix remains the ordinary saber color. This is NOT a server
//! protocol extension: it works only if the game server relays c1/c2 verbatim.
//! Never treat a hash as a recoverable encoding of a name or of body values.
use jka_assets::body_shape::BodyShapeParams;
use crate::cgame::jiggle::JiggleRemeshTuning;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const HASH_MASK: u32 = (1 << 20) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PackedCosmetics {
    pub mask: u32,
    pub hat: u32,
    pub cape: u32,
}

/// Stable name-derived asset identifier, never an index into a client's PK3 list.
/// 0 is reserved for "none". Hash collisions are rejected when resolving assets.
pub fn cosmetic_id(name: &str) -> u32 {
    if !crate::global_cosmetics::valid_name(name) { return 0; }
    let mut hash: u32 = 0x811c9dc5;
    for byte in name.bytes().map(|b| b.to_ascii_lowercase()) {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    (hash & HASH_MASK).max(1)
}

fn encode64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4 + 2) / 3);
    for part in bytes.chunks(3) {
        let word = (u32::from(part[0]) << 16)
            | (u32::from(*part.get(1).unwrap_or(&0)) << 8)
            | u32::from(*part.get(2).unwrap_or(&0));
        out.push(ALPHABET[((word >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((word >> 12) & 63) as usize] as char);
        if part.len() > 1 { out.push(ALPHABET[((word >> 6) & 63) as usize] as char); }
        if part.len() > 2 { out.push(ALPHABET[(word & 63) as usize] as char); }
    }
    out
}

fn decode64(text: &[u8]) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 4 == 1 { return None; }
    let mut data = Vec::with_capacity((text.len() * 3) / 4);
    let mut accum: u32 = 0;
    let mut bits = 0;
    for &ch in text {
        let v = ALPHABET.iter().position(|&b| b == ch)? as u32;
        accum = (accum << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            data.push((accum >> bits) as u8);
            accum &= (1 << bits) - 1;
        }
    }
    if accum != 0 { return None; } // Reject non-canonical trailing bits.
    Some(data)
}

pub fn encode_cosmetics(color: u8, value: PackedCosmetics) -> String {
    let word = (u128::from(value.mask) << 40)
        | (u128::from(value.hat & HASH_MASK) << 20)
        | u128::from(value.cape & HASH_MASK);
    let mut bytes = [0; 9];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = (word >> (8 * (8 - i))) as u8;
    }
    // 2-byte version discriminator + 12 base64url bytes = 14-char suffix.
    format!("{color}z1{}", encode64(&bytes))
}

/// Session-only trophies use a six-bit one-based species ID and eight bits
/// of weight. Zero means an empty slot.
pub const FISH_SLING_SLOTS: usize = 4;
pub type FishSling = [u16; FISH_SLING_SLOTS];
pub const FISH_WIRE_SPECIES: u16 = crate::emote_net_codec::FISH_SPECIES_COUNT;

pub fn pack_fish(species: usize, weight_fraction: f32) -> u16 {
    if species >= FISH_WIRE_SPECIES as usize || !weight_fraction.is_finite() { return 0; }
    let code = species as u16 + 1;
    code | (((weight_fraction.clamp(0.0, 1.0)*255.0).round() as u16) << 6)
}
pub fn unpack_fish(word: u16) -> Option<(usize, f32)> {
    let species = word & 63;
    if species == 0 || species > FISH_WIRE_SPECIES || word >> 14 != 0 { return None; }
    Some((usize::from(species-1), f32::from(word >> 6)/255.0))
}
fn decode_fish_tail(tail: &[u8]) -> Option<FishSling> {
    let body = tail.strip_prefix(b"f1")?;
    // Eight bytes / eleven base64url chars, canonical encoding only.
    if body.len() != 11 { return None; }
    let bytes = decode64(body)?;
    if bytes.len() != 8 { return None; }
    let slots = std::array::from_fn(|i| u16::from_le_bytes([bytes[2*i], bytes[2*i+1]]));
    if slots.iter().any(|&w| w != 0 && unpack_fish(w).is_none()) { return None; }
    Some(slots)
}
pub fn decode_fish_sling(value: &[u8]) -> FishSling {
    let Some((_, suffix)) = split_color(value) else { return [0; FISH_SLING_SLOTS] };
    if decode_received_cosmetics(value).is_none() || suffix.len() < 14 { return [0; FISH_SLING_SLOTS]; }
    decode_fish_tail(&suffix[14..]).unwrap_or_default()
}
/// Only emitted on live, explicitly fishing-enabled connections; never archived.
pub fn encode_fish_sling(color: u8, cosmetics: PackedCosmetics, slots: FishSling) -> String {
    let mut out = encode_cosmetics(color, cosmetics);
    if slots.iter().any(|&w| unpack_fish(w).is_some()) {
        let bytes: Vec<u8> = slots.into_iter().flat_map(|w| {
            (if unpack_fish(w).is_some() {w} else {0}).to_le_bytes()
        }).collect();
        out.push_str("f1"); out.push_str(&encode64(&bytes));
    }
    out
}

pub fn decode_cosmetics(value: &[u8]) -> Option<(i32, PackedCosmetics)> {
    let (color, suffix) = split_color(value)?;
    let body = suffix.strip_prefix(b"z1".as_slice())?;
    if body.len() != 12 { return None; }
    let bytes = decode64(body)?;
    if bytes.len() != 9 { return None; }
    let word = bytes.iter().fold(0u128, |acc, byte| (acc << 8) | u128::from(*byte));
    Some((color, PackedCosmetics {
        mask: (word >> 40) as u32,
        hat: ((word >> 20) as u32) & HASH_MASK,
        cape: (word as u32) & HASH_MASK,
    }))
}

/// Network-only extension: retain the original cosmetic prefix even if the
/// server truncates the optional fish tail. The cvar parser stays strict z1.
pub fn decode_received_cosmetics(value: &[u8]) -> Option<(i32,PackedCosmetics)> {
    let (_,suffix)=split_color(value)?;
    if suffix.len()<=14 {return decode_cosmetics(value)}
    let tail=&suffix[14..];
    if !tail.starts_with(b"f1") && tail!=b"f" {return None}
    decode_cosmetics(&value[..value.len()-tail.len()])
}

fn split_color(value: &[u8]) -> Option<(i32, &[u8])> {
    let digits = value.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 || digits > 3 { return None; }
    let color = std::str::from_utf8(&value[..digits]).ok()?.parse::<i32>().ok()?;
    Some((color, &value[digits..]))
}

const CHANNELS: usize = 26;
// OpenJK and jaPRO store color2 in char[16]. Allow two decimal digits
// (black is 11), a marker, and twelve base64url digits.
// An asterisk cannot start a TaystJK cape name, even if a server truncates the body.
// `!` marked the layout before head size.
const BODY_TAG: &str = "*";
const BODY_BYTES: usize = 9;
const AGE_CHANNEL: usize = 9;
const FACE_CHANNEL: usize = 17;
const HEAD_CHANNEL: usize = 25;
// Preserve every Profile slider stop, including the authored midpoint.
const AGE_STEPS: u8 = 10;
pub const AGE_STEP: f32 = 1.0 / AGE_STEPS as f32;
// Body channels in from_tuning order, then eight face channels and head size.
// Seven positions each, with separate ranges for size, belly, age and breast shape.
const RANGES: [(f32, f32, f32); CHANNELS] = {
    let mut ranges = [(0., 1., 0.5); CHANNELS];
    ranges[3] = (-2., 3., 0.);
    ranges[4] = (-2., 4., 0.);
    ranges[5] = (0., 1., 0.);
    ranges
};
const STEPS: [u8; CHANNELS] = {
    let mut steps = [6; CHANNELS];
    steps[3] = 10;
    steps[4] = 12;
    steps[AGE_CHANNEL] = AGE_STEPS;
    steps[10] = 4;
    // The subtlest face sliders pay for head size. Even counts keep the
    // authored face in the middle.
    steps[FACE_CHANNEL + 1] = 4; // nose width
    steps[FACE_CHANNEL + 3] = 2; // lip fullness
    steps[FACE_CHANNEL + 5] = 4; // eye spacing
    steps[FACE_CHANNEL + 6] = 4; // chin width
    steps[FACE_CHANNEL + 7] = 4; // cheekbones
    steps
};
const _: () = {
    let mut states = 1u128;
    let mut i = 0;
    while i < CHANNELS {
        states *= STEPS[i] as u128 + 1;
        i += 1;
    }
    assert!(states <= 1u128 << (8 * BODY_BYTES));
};
pub const SHAPE_STEP: f32 = 1.0 / STEPS[0] as f32;
pub const SIZE_STEP: f32 = 5.0 / STEPS[3] as f32;
pub const BREAST_SHAPE_STEP: f32 = 1.0 / STEPS[10] as f32;
pub fn face_step(index: usize) -> f32 { 1.0 / f32::from(STEPS[FACE_CHANNEL + index]) }

fn quant(i: usize, value: f32) -> u8 {
    let (lo, hi, neutral) = RANGES[i];
    let q = ((value.clamp(lo, hi) - lo) / (hi - lo) * f32::from(STEPS[i])).round() as u8;
    // Typed values below neutral must retain the young profile restrictions.
    if i == AGE_CHANNEL && value < neutral { q.min(AGE_STEPS / 2 - 1) } else { q }
}
fn dequant(i: usize, q: u8) -> f32 {
    let (lo, hi, neutral) = RANGES[i];
    if q == quant(i, neutral) { neutral } else { lo + f32::from(q) * (hi - lo) / f32::from(STEPS[i]) }
}

/// The body sliders packed as one mixed-radix integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyWire {
    pub channels: [u8; CHANNELS],
}

impl BodyWire {
    pub fn neutral() -> Self {
        Self::from_tuning(JiggleRemeshTuning::default())
    }
    pub fn is_neutral(&self) -> bool { *self == Self::neutral() }
    pub fn from_tuning(tuning: JiggleRemeshTuning) -> Self {
        let tuning = tuning.clamped();
        let p = tuning.body_shape;
        let body = [
            p.muscle, p.weight, p.height, tuning.breast_size, tuning.glute_size,
            p.belly, p.waist, p.hips, p.thighs, p.age, tuning.breast_shape,
            p.shoulders, p.torso, p.arms, p.hands, p.calves, p.feet,
        ];
        Self { channels: std::array::from_fn(|i| {
            quant(i, match i {
                HEAD_CHANNEL => p.head,
                FACE_CHANNEL.. => p.face[i - FACE_CHANNEL],
                _ => body[i],
            })
        }) }
    }
    pub fn to_tuning(&self) -> JiggleRemeshTuning {
        let [muscle, weight, height, breast_size, glute_size, belly, waist, hips, thighs, age, breast_shape,
            shoulders, torso, arms, hands, calves, feet] =
            std::array::from_fn(|i| dequant(i, self.channels[i]));
        JiggleRemeshTuning {
            body_shape: BodyShapeParams { muscle, weight, height, belly, waist, hips, thighs, age,
                shoulders, torso, arms, hands, calves, feet,
                head: dequant(HEAD_CHANNEL, self.channels[HEAD_CHANNEL]),
                face: std::array::from_fn(|i| dequant(FACE_CHANNEL + i, self.channels[FACE_CHANNEL + i])) },
            breast_size,
            glute_size,
            // The crease is local. The 72-bit profile has no room for another slider.
            glute_crease: 0.0,
            breast_shape,
        }.clamped()
    }
    pub fn encode(&self, color: u8) -> String {
        let mut packed = 0u128;
        for (value, steps) in self.channels.into_iter().zip(STEPS) {
            packed = packed * (u128::from(steps) + 1) + u128::from(value);
        }
        let body = encode64(&packed.to_le_bytes()[..BODY_BYTES]);
        format!("{color}{BODY_TAG}{body}")
    }
    pub fn decode(value: &[u8]) -> Option<(i32, Self)> {
        let (color, suffix) = split_color(value)?;
        let body: &[u8; 12] = suffix.strip_prefix(BODY_TAG.as_bytes())?.try_into().ok()?;
        let mut bytes = [0u8; 16];
        bytes[..BODY_BYTES].copy_from_slice(&decode64(body)?);
        let mut packed = u128::from_le_bytes(bytes);
        let mut channels = [0; CHANNELS];
        for (channel, steps) in channels.iter_mut().zip(STEPS).rev() {
            let radix = u128::from(steps) + 1;
            *channel = (packed % radix) as u8;
            packed /= radix;
        }
        if packed != 0 { return None; }
        Some((color, Self { channels }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cosmetics_in_fourteen_bytes_and_reversible() {
        let value = PackedCosmetics { mask: 0x80000001, hat: cosmetic_id("santahat"), cape: cosmetic_id("vadercape") };
        let text = encode_cosmetics(4, value);
        assert_eq!(text.len(), 15); // numeric saber + 14-character suffix
        assert_eq!(decode_cosmetics(text.as_bytes()), Some((4, value)));
        assert!(decode_cosmetics(b"4santahat").is_none());
    }
    #[test]
    fn fish_tail_keeps_cosmetics_and_rejects_truncation() {
        let cosmetics=PackedCosmetics{mask:0x80000001,hat:cosmetic_id("santahat"),cape:cosmetic_id("vadercape")};
        let slots=[pack_fish(0,0.0),pack_fish(17,1.0),pack_fish(5,0.5),0];
        let text=encode_fish_sling(4,cosmetics,slots);
        assert_eq!(text.len(),28);
        assert_eq!(decode_received_cosmetics(text.as_bytes()),Some((4,cosmetics)));
        assert_eq!(decode_fish_sling(text.as_bytes()),slots);
        assert_eq!(decode_cosmetics(text.as_bytes()),None); // never archive tail
        for n in 15..text.len(){
            assert_eq!(decode_received_cosmetics(&text.as_bytes()[..n]),Some((4,cosmetics)));
            assert_eq!(decode_fish_sling(&text.as_bytes()[..n]),[0;4]);
        }
        assert_eq!(encode_fish_sling(4,cosmetics,[0;4]),encode_cosmetics(4,cosmetics));
        for i in 0..usize::from(FISH_WIRE_SPECIES) {
            assert_eq!(unpack_fish(pack_fish(i,1.0)),Some((i,1.0)));
            assert_eq!(pack_fish(i,1.0),(i as u16+1)|(255<<6));
        }
        assert_eq!(unpack_fish(FISH_WIRE_SPECIES + 1),None);assert_eq!(unpack_fish(0x8001),None);
    }
    #[test]
    fn body_roundtrip() {
        let neutral = BodyWire::neutral();
        let wire = neutral.encode(2);
        assert_eq!(wire.len(), 14);
        assert_eq!(BodyWire::decode(wire.as_bytes()), Some((2, neutral)));
        assert_eq!(neutral.to_tuning(), JiggleRemeshTuning::default());
        // Every selectable value survives both the wire and the remesh conversion.
        for (i, &steps) in STEPS.iter().enumerate() {
            for value in 0..=steps {
                let mut sent = neutral;
                sent.channels[i] = value;
                let encoded = sent.encode(11);
                assert_eq!(encoded.len(), 15);
                let (_, received) = BodyWire::decode(encoded.as_bytes()).unwrap();
                assert_eq!(received, sent);
                assert_eq!(BodyWire::from_tuning(received.to_tuning()), sent);
            }
        }
    }
    #[test]
    fn centered_age_preserves_slider_steps_and_filters_young_profiles() {
        for step in 0..=AGE_STEPS {
            let age = f32::from(step) / f32::from(AGE_STEPS);
            let tuning = JiggleRemeshTuning {
                body_shape: BodyShapeParams { age, ..Default::default() },
                ..Default::default()
            };
            let encoded = BodyWire::from_tuning(tuning).encode(4);
            assert!(encoded.starts_with("4*"));
            let mut wire = BodyWire::decode(encoded.as_bytes()).unwrap().1;
            let received = wire.to_tuning().body_shape;
            assert_eq!(received.is_young(), age < 0.5);
            assert_eq!(received.age, age);
            if received.is_young() {
                for index in [3, 4, 5, 10, HEAD_CHANNEL] { wire.channels[index] = STEPS[index]; }
                assert_eq!(wire.to_tuning(), JiggleRemeshTuning { body_shape: received, ..Default::default() });
            }
        }
        let mut typed = JiggleRemeshTuning::default();
        typed.body_shape.age = 0.499;
        assert!(BodyWire::from_tuning(typed).to_tuning().body_shape.is_young());
    }
    #[test]
    fn body_rejects_truncated_and_older_formats() {
        let encoded = BodyWire::neutral().encode(4);
        assert!(BodyWire::decode(&encoded.as_bytes()[..encoded.len() - 1]).is_none());
        assert!(BodyWire::decode(format!("{encoded}A").as_bytes()).is_none());
        for tag in ["z2", "z3", "z4", "z5", "z6", "~"] {
            assert!(BodyWire::decode(format!("4{tag}AAAAAAAAAAA").as_bytes()).is_none());
        }
        assert!(BodyWire::decode(b"4~AAAAAAAAAAAA").is_none());
        assert!(BodyWire::decode(b"4!AAAAAAAAAAAA").is_none());
        assert!(BodyWire::decode(b"4*ab!deAAAAAAA").is_none());
        assert!(BodyWire::decode(b"4*____________").is_none());
        let max = BodyWire { channels: STEPS };
        let packed = max.encode(11);
        assert_eq!(packed.len(), 15);
        assert_eq!(BodyWire::decode(packed.as_bytes()), Some((11, max)));
    }
}
