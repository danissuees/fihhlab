use crate::types::{DelayDiv, ReverbType, TrackFxSettings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackRole {
    Standard = 0,
    Vocal = 1,
    Instrument = 2,
    Midi = 3,
}

impl TrackRole {
    pub fn label(self) -> &'static str {
        match self {
            TrackRole::Standard => "STD",
            TrackRole::Vocal => "VOX",
            TrackRole::Instrument => "INST",
            TrackRole::Midi => "MIDI",
        }
    }

    pub fn next(self) -> Self {
        match self {
            TrackRole::Standard => TrackRole::Vocal,
            TrackRole::Vocal => TrackRole::Instrument,
            TrackRole::Instrument => TrackRole::Midi,
            TrackRole::Midi => TrackRole::Standard,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => TrackRole::Vocal,
            2 => TrackRole::Instrument,
            3 => TrackRole::Midi,
            _ => TrackRole::Standard,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmpModel {
    Bypass = 0,
    TwinClean,
    JazzChorus,
    TweedDeluxe,
    BritishCrunch,
    RectoHighGain,
    AcousticPreamp,
    BassTube,
    BassModern,
    VoxChime,
    PlexiLead,
    FuzzFace,
    OrangeDoom,
    Peavey5150,
}

impl AmpModel {
    pub const ALL: [AmpModel; 14] = [
        AmpModel::Bypass,
        AmpModel::TwinClean,
        AmpModel::JazzChorus,
        AmpModel::VoxChime,
        AmpModel::TweedDeluxe,
        AmpModel::BritishCrunch,
        AmpModel::PlexiLead,
        AmpModel::RectoHighGain,
        AmpModel::Peavey5150,
        AmpModel::FuzzFace,
        AmpModel::OrangeDoom,
        AmpModel::AcousticPreamp,
        AmpModel::BassTube,
        AmpModel::BassModern,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AmpModel::Bypass => "BYPASS (DI)",
            AmpModel::TwinClean => "TWIN CLEAN",
            AmpModel::JazzChorus => "JAZZ CHORUS",
            AmpModel::VoxChime => "VOX AC30 CHIME",
            AmpModel::TweedDeluxe => "TWEED DELUXE",
            AmpModel::BritishCrunch => "BRIT CRUNCH",
            AmpModel::PlexiLead => "PLEXI 100W LEAD",
            AmpModel::RectoHighGain => "RECTO HI-GAIN",
            AmpModel::Peavey5150 => "5150 METAL",
            AmpModel::FuzzFace => "SILICON FUZZ",
            AmpModel::OrangeDoom => "ORANGE DOOM",
            AmpModel::AcousticPreamp => "ACOUSTIC PRE",
            AmpModel::BassTube => "BASS SVT TUBE",
            AmpModel::BassModern => "BASS MODERN",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => AmpModel::Bypass,
            1 => AmpModel::TwinClean,
            2 => AmpModel::JazzChorus,
            3 => AmpModel::TweedDeluxe,
            4 => AmpModel::BritishCrunch,
            5 => AmpModel::RectoHighGain,
            6 => AmpModel::AcousticPreamp,
            7 => AmpModel::BassTube,
            8 => AmpModel::BassModern,
            9 => AmpModel::VoxChime,
            10 => AmpModel::PlexiLead,
            11 => AmpModel::FuzzFace,
            12 => AmpModel::OrangeDoom,
            13 => AmpModel::Peavey5150,
            _ => AmpModel::Bypass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabModel {
    Bypass = 0,
    Cab1x12Open,
    Cab2x12Twin,
    Cab4x12Vintage,
    Cab4x12Scooped,
    AcousticBody,
    Cab8x10Bass,
    Cab1x15Warm,
    Cab2x12Alnico,
    Cab4x12Greenback,
}

impl CabModel {
    pub const ALL: [CabModel; 10] = [
        CabModel::Bypass,
        CabModel::Cab1x12Open,
        CabModel::Cab2x12Twin,
        CabModel::Cab2x12Alnico,
        CabModel::Cab4x12Vintage,
        CabModel::Cab4x12Greenback,
        CabModel::Cab4x12Scooped,
        CabModel::AcousticBody,
        CabModel::Cab8x10Bass,
        CabModel::Cab1x15Warm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CabModel::Bypass => "NO CAB",
            CabModel::Cab1x12Open => "1x12 OPEN",
            CabModel::Cab2x12Twin => "2x12 TWIN",
            CabModel::Cab2x12Alnico => "2x12 ALNICO BLUE",
            CabModel::Cab4x12Vintage => "4x12 VINTAGE",
            CabModel::Cab4x12Greenback => "4x12 GREENBACK",
            CabModel::Cab4x12Scooped => "4x12 SCOOPED",
            CabModel::AcousticBody => "ACOUSTIC BODY",
            CabModel::Cab8x10Bass => "8x10 BASS",
            CabModel::Cab1x15Warm => "1x15 WARM",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => CabModel::Bypass,
            1 => CabModel::Cab1x12Open,
            2 => CabModel::Cab2x12Twin,
            3 => CabModel::Cab4x12Vintage,
            4 => CabModel::Cab4x12Scooped,
            5 => CabModel::AcousticBody,
            6 => CabModel::Cab8x10Bass,
            7 => CabModel::Cab1x15Warm,
            8 => CabModel::Cab2x12Alnico,
            9 => CabModel::Cab4x12Greenback,
            _ => CabModel::Bypass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalSlot {
    Comp = 0,
    Klon = 1,
    Overdrive = 2,
    Rat = 3,
    Distortion = 4,
    Fuzz = 5,
    FuzzFace = 6,
    Phaser = 7,
    AmpHead = 8,
    Flanger = 9,
    Chorus = 10,
    Tremolo = 11,
    Delay = 12,
    SurfyBear = 13,
    Reverb = 14,
    Pitch = 15,
}

impl PedalSlot {
    pub const MAX_SLOTS: usize = 16;

    pub fn pitch_semitones(norm: f32) -> i32 {
        ((norm.clamp(0.0, 1.0) * 24.0).round() as i32) - 12
    }

    pub fn pitch_norm_for_semitones(st: i32) -> f32 {
        ((st.clamp(-12, 12) + 12) as f32) / 24.0
    }

    pub fn pitch_tuning_label(norm: f32) -> &'static str {
        match Self::pitch_semitones(norm) {
            -12 => "E0 OCT DN (-12)",
            -11 => "F0 (-11)",
            -10 => "F#0 (-10)",
            -9 => "G0 (-9)",
            -8 => "Ab0 (-8)",
            -7 => "A STD (-7)",
            -6 => "Bb STD (-6)",
            -5 => "B STD (-5)",
            -4 => "C STD (-4)",
            -3 => "C# STD (-3)",
            -2 => "D STD (-2)",
            -1 => "Eb STD (-1)",
            0 => "E STD (0)",
            1 => "F CAPO 1 (+1)",
            2 => "F# CAPO 2 (+2)",
            3 => "G CAPO 3 (+3)",
            4 => "Ab CAPO 4 (+4)",
            5 => "A CAPO 5 (+5)",
            6 => "Bb CAPO 6 (+6)",
            7 => "B CAPO 7 (+7)",
            8 => "C CAPO 8 (+8)",
            9 => "C# CAPO 9 (+9)",
            10 => "D CAPO 10 (+10)",
            11 => "Eb CAPO 11 (+11)",
            _ => "E+ OCT UP (+12)",
        }
    }

    pub fn pitch_tuning_short(norm: f32) -> &'static str {
        match Self::pitch_semitones(norm) {
            -12 => "OCT DN",
            -11 => "F0 -11",
            -10 => "F#0 -10",
            -9 => "G0 -9",
            -8 => "Ab0 -8",
            -7 => "A STD",
            -6 => "Bb STD",
            -5 => "B STD",
            -4 => "C STD",
            -3 => "C# STD",
            -2 => "D STD",
            -1 => "Eb STD",
            0 => "E STD",
            1 => "F +1",
            2 => "F# +2",
            3 => "G +3",
            4 => "Ab +4",
            5 => "A +5",
            6 => "Bb +6",
            7 => "B +7",
            8 => "C +8",
            9 => "C# +9",
            10 => "D +10",
            11 => "Eb +11",
            _ => "OCT UP",
        }
    }

    pub const PITCH_QUICK_TUNINGS: [(i32, &'static str); 12] = [
        (0, "E STD (STANDARD)"),
        (-1, "Eb STD (-1 · HALF STEP)"),
        (-2, "D STD (-2 · FULL STEP)"),
        (-3, "C# STD (-3 · DOOM / GAZE)"),
        (-4, "C STD (-4 · QOTSA / HEAVY)"),
        (-5, "B STD (-5 · BARITONE / MK.GEE)"),
        (-6, "Bb STD (-6 · LOW BARITONE)"),
        (-7, "A STD (-7 · 7-STRING)"),
        (-12, "E0 OCTAVE DOWN (-12 · BASS)"),
        (2, "F# CAPO 2 (+2)"),
        (5, "A CAPO 5 (+5 · NASHVILLE)"),
        (12, "E+ OCTAVE UP (+12 · 12-STR)"),
    ];

    pub const DEFAULT_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::Comp,
        PedalSlot::Klon,
        PedalSlot::Overdrive,
        PedalSlot::Rat,
        PedalSlot::Distortion,
        PedalSlot::Fuzz,
        PedalSlot::FuzzFace,
        PedalSlot::Phaser,
        PedalSlot::AmpHead,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::Delay,
        PedalSlot::SurfyBear,
        PedalSlot::Reverb,
    ];

    // My Bloody Valentine / Loveless: Reverb BEFORE Big Muff & Amp for blooming shoegaze wall!
    pub const SHOEGAZE_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::Comp,
        PedalSlot::Reverb,
        PedalSlot::Fuzz,
        PedalSlot::Rat,
        PedalSlot::Overdrive,
        PedalSlot::Klon,
        PedalSlot::Distortion,
        PedalSlot::FuzzFace,
        PedalSlot::Phaser,
        PedalSlot::AmpHead,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::Delay,
        PedalSlot::SurfyBear,
    ];

    // Tame Impala / Psych: Phase 90 + Tape Delay BEFORE Fuzz Face/Muff & Amp!
    pub const PSYCH_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::Comp,
        PedalSlot::Phaser,
        PedalSlot::Delay,
        PedalSlot::FuzzFace,
        PedalSlot::Fuzz,
        PedalSlot::Rat,
        PedalSlot::Klon,
        PedalSlot::Overdrive,
        PedalSlot::Distortion,
        PedalSlot::AmpHead,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::SurfyBear,
        PedalSlot::Reverb,
    ];

    // Dream Pop / Cocteau Twins / Beach House: Modulation + Phaser + Flanger POST-AMP
    pub const DREAM_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::Comp,
        PedalSlot::Klon,
        PedalSlot::Overdrive,
        PedalSlot::Rat,
        PedalSlot::Distortion,
        PedalSlot::Fuzz,
        PedalSlot::FuzzFace,
        PedalSlot::AmpHead,
        PedalSlot::Phaser,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::Delay,
        PedalSlot::SurfyBear,
        PedalSlot::Reverb,
    ];

    // Classic Hendrix: Fuzz Face straight from guitar pickups before everything else
    pub const FUZZ_FIRST_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::FuzzFace,
        PedalSlot::Fuzz,
        PedalSlot::Comp,
        PedalSlot::Klon,
        PedalSlot::Overdrive,
        PedalSlot::Rat,
        PedalSlot::Distortion,
        PedalSlot::Phaser,
        PedalSlot::AmpHead,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::Delay,
        PedalSlot::SurfyBear,
        PedalSlot::Reverb,
    ];

    // Surf Rock: SurfyBear Spring Tank BEFORE Amp (authentic Dick Dale / Fender Reverb Unit signal path!)
    pub const SURF_CHAIN: [PedalSlot; 16] = [
        PedalSlot::Pitch,
        PedalSlot::Comp,
        PedalSlot::SurfyBear,
        PedalSlot::Klon,
        PedalSlot::Overdrive,
        PedalSlot::Rat,
        PedalSlot::Distortion,
        PedalSlot::Fuzz,
        PedalSlot::FuzzFace,
        PedalSlot::Phaser,
        PedalSlot::AmpHead,
        PedalSlot::Flanger,
        PedalSlot::Chorus,
        PedalSlot::Tremolo,
        PedalSlot::Delay,
        PedalSlot::Reverb,
    ];

    pub fn is_pre_amp_default(self) -> bool {
        matches!(
            self,
            PedalSlot::Pitch
                | PedalSlot::Comp
                | PedalSlot::Klon
                | PedalSlot::Overdrive
                | PedalSlot::Rat
                | PedalSlot::Distortion
                | PedalSlot::Fuzz
                | PedalSlot::FuzzFace
                | PedalSlot::Phaser
        )
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => PedalSlot::Comp,
            1 => PedalSlot::Klon,
            2 => PedalSlot::Overdrive,
            3 => PedalSlot::Rat,
            4 => PedalSlot::Distortion,
            5 => PedalSlot::Fuzz,
            6 => PedalSlot::FuzzFace,
            7 => PedalSlot::Phaser,
            8 => PedalSlot::AmpHead,
            9 => PedalSlot::Flanger,
            10 => PedalSlot::Chorus,
            11 => PedalSlot::Tremolo,
            12 => PedalSlot::Delay,
            13 => PedalSlot::SurfyBear,
            14 => PedalSlot::Reverb,
            15 => PedalSlot::Pitch,
            _ => PedalSlot::Reverb,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalboardSettings {
    pub chain: [PedalSlot; 16],
    pub chain_len: usize,
    // 0. DigiTech Drop / Pitch Shifter (Crimson Red) — SHIFT (-12..+12 ST), TONE, MIX
    pub pitch_on: bool,
    pub pitch_shift: f32,
    pub pitch_tone: f32,
    pub pitch_mix: f32,
    // 1. MXR Dyna Comp (Red) — SENS, ATK, OUT
    pub comp_on: bool,
    pub comp_sens: f32,
    pub comp_attack: f32,
    pub comp_level: f32,
    // 2. Klon Centaur (Wide Gold) — GAIN, TREB, OUT
    pub klon_on: bool,
    pub klon_gain: f32,
    pub klon_treble: f32,
    pub klon_out: f32,
    // 3. Ibanez TS-9 Tube Screamer (Green) — DRV, TONE, LVL
    pub od_on: bool,
    pub od_drive: f32,
    pub od_tone: f32,
    pub od_level: f32,
    // 4. ProCo RAT 2 (Black) — DIST, FLTR, VOL
    pub rat_on: bool,
    pub rat_dist: f32,
    pub rat_filter: f32,
    pub rat_vol: f32,
    // 5. Boss DS-1 Distortion (Orange) — DIST, TONE, LVL
    pub dist_on: bool,
    pub dist_gain: f32,
    pub dist_tone: f32,
    pub dist_level: f32,
    // 6. EHX Big Muff Pi (Wide Silver/Red) — SUS, TONE, VOL
    pub fuzz_on: bool,
    pub fuzz_sustain: f32,
    pub fuzz_tone: f32,
    pub fuzz_level: f32,
    // 7. Dunlop Fuzz Face (Round Turquoise) — VOL, FUZZ, BIAS
    pub ff_on: bool,
    pub ff_vol: f32,
    pub ff_fuzz: f32,
    pub ff_bias: f32,
    // 8. MXR Phase 90 (Burnt Orange) — RATE, DPTH, FDBK
    pub phaser_on: bool,
    pub phaser_rate: f32,
    pub phaser_depth: f32,
    pub phaser_fb: f32,
    // 9. Boss BF-2 Flanger (Purple) — MAN, RATE, RES
    pub flanger_on: bool,
    pub flanger_man: f32,
    pub flanger_rate: f32,
    pub flanger_res: f32,
    // 10. EHX Small Clone Chorus (Teal) — RATE, DPTH, MIX
    pub chorus_on: bool,
    pub chorus_rate: f32,
    pub chorus_depth: f32,
    pub chorus_mix: f32,
    // 11. Boss TR-2 Tremolo (Deep Green) — RATE, DPTH, WAVE
    pub trem_on: bool,
    pub trem_rate: f32,
    pub trem_depth: f32,
    pub trem_wave: f32,
    // 12. Roland RE-201 Space Echo / Tape Delay (Wide Dark Green) — TIME, RGN, MIX
    pub delay_on: bool,
    pub delay_time: f32,
    pub delay_fb: f32,
    pub delay_mix: f32,
    // 13. SurfyBear Metal Spring Reverb (Extra-Wide Surf Tank) — DWELL, TONE, MIX
    pub surfy_on: bool,
    pub surfy_dwell: f32,
    pub surfy_tone: f32,
    pub surfy_mix: f32,
    // 14. TC Hall of Fame Reverb (Burgundy) — DEC, TONE, MIX
    pub reverb_on: bool,
    pub reverb_decay: f32,
    pub reverb_tone: f32,
    pub reverb_mix: f32,
}

impl Default for PedalboardSettings {
    fn default() -> Self {
        Self {
            chain: [
                PedalSlot::AmpHead,
                PedalSlot::Pitch,
                PedalSlot::Comp,
                PedalSlot::Klon,
                PedalSlot::Overdrive,
                PedalSlot::Rat,
                PedalSlot::Distortion,
                PedalSlot::Fuzz,
                PedalSlot::FuzzFace,
                PedalSlot::Phaser,
                PedalSlot::Flanger,
                PedalSlot::Chorus,
                PedalSlot::Tremolo,
                PedalSlot::Delay,
                PedalSlot::SurfyBear,
                PedalSlot::Reverb,
            ],
            chain_len: 1,
            pitch_on: false,
            pitch_shift: 0.50,
            pitch_tone: 0.55,
            pitch_mix: 1.0,
            comp_on: false,
            comp_sens: 0.45,
            comp_attack: 0.35,
            comp_level: 0.65,
            klon_on: false,
            klon_gain: 0.42,
            klon_treble: 0.58,
            klon_out: 0.65,
            od_on: false,
            od_drive: 0.48,
            od_tone: 0.58,
            od_level: 0.65,
            rat_on: false,
            rat_dist: 0.60,
            rat_filter: 0.42,
            rat_vol: 0.65,
            dist_on: false,
            dist_gain: 0.62,
            dist_tone: 0.55,
            dist_level: 0.65,
            fuzz_on: false,
            fuzz_sustain: 0.72,
            fuzz_tone: 0.52,
            fuzz_level: 0.65,
            ff_on: false,
            ff_vol: 0.65,
            ff_fuzz: 0.78,
            ff_bias: 0.52,
            phaser_on: false,
            phaser_rate: 0.35,
            phaser_depth: 0.60,
            phaser_fb: 0.35,
            flanger_on: false,
            flanger_man: 0.48,
            flanger_rate: 0.32,
            flanger_res: 0.45,
            chorus_on: false,
            chorus_rate: 0.38,
            chorus_depth: 0.55,
            chorus_mix: 0.50,
            trem_on: false,
            trem_rate: 0.44,
            trem_depth: 0.50,
            trem_wave: 0.25,
            delay_on: false,
            delay_time: 0.42,
            delay_fb: 0.40,
            delay_mix: 0.28,
            surfy_on: false,
            surfy_dwell: 0.68,
            surfy_tone: 0.60,
            surfy_mix: 0.42,
            reverb_on: false,
            reverb_decay: 0.55,
            reverb_tone: 0.58,
            reverb_mix: 0.26,
        }
    }
}

impl PedalboardSettings {
    pub fn active_slice(&self) -> &[PedalSlot] {
        let len = self.chain_len.clamp(1, PedalSlot::MAX_SLOTS);
        &self.chain[..len]
    }

    pub fn contains(&self, slot: PedalSlot) -> bool {
        self.active_slice().contains(&slot)
    }

    pub fn is_slot_enabled(&self, slot: PedalSlot) -> bool {
        match slot {
            PedalSlot::Pitch => self.pitch_on,
            PedalSlot::Comp => self.comp_on,
            PedalSlot::Klon => self.klon_on,
            PedalSlot::Overdrive => self.od_on,
            PedalSlot::Rat => self.rat_on,
            PedalSlot::Distortion => self.dist_on,
            PedalSlot::Fuzz => self.fuzz_on,
            PedalSlot::FuzzFace => self.ff_on,
            PedalSlot::Phaser => self.phaser_on,
            PedalSlot::AmpHead => true,
            PedalSlot::Flanger => self.flanger_on,
            PedalSlot::Chorus => self.chorus_on,
            PedalSlot::Tremolo => self.trem_on,
            PedalSlot::Delay => self.delay_on,
            PedalSlot::SurfyBear => self.surfy_on,
            PedalSlot::Reverb => self.reverb_on,
        }
    }

    pub fn set_slot_enabled(&mut self, slot: PedalSlot, on: bool) {
        match slot {
            PedalSlot::Pitch => self.pitch_on = on,
            PedalSlot::Comp => self.comp_on = on,
            PedalSlot::Klon => self.klon_on = on,
            PedalSlot::Overdrive => self.od_on = on,
            PedalSlot::Rat => self.rat_on = on,
            PedalSlot::Distortion => self.dist_on = on,
            PedalSlot::Fuzz => self.fuzz_on = on,
            PedalSlot::FuzzFace => self.ff_on = on,
            PedalSlot::Phaser => self.phaser_on = on,
            PedalSlot::AmpHead => {}
            PedalSlot::Flanger => self.flanger_on = on,
            PedalSlot::Chorus => self.chorus_on = on,
            PedalSlot::Tremolo => self.trem_on = on,
            PedalSlot::Delay => self.delay_on = on,
            PedalSlot::SurfyBear => self.surfy_on = on,
            PedalSlot::Reverb => self.reverb_on = on,
        }
    }

    pub fn add_pedal(&mut self, slot: PedalSlot) {
        if slot == PedalSlot::AmpHead || self.contains(slot) || self.chain_len >= PedalSlot::MAX_SLOTS {
            self.set_slot_enabled(slot, true);
            return;
        }
        let len = self.chain_len.clamp(1, PedalSlot::MAX_SLOTS - 1);
        let insert_idx = if slot.is_pre_amp_default() {
            self.chain[..len]
                .iter()
                .position(|&s| s == PedalSlot::AmpHead)
                .unwrap_or(len)
        } else {
            len
        };
        for i in (insert_idx..len).rev() {
            self.chain[i + 1] = self.chain[i];
        }
        self.chain[insert_idx] = slot;
        self.chain_len = len + 1;
        self.set_slot_enabled(slot, true);
    }

    pub fn remove_at(&mut self, pos: usize) {
        let len = self.chain_len.clamp(1, PedalSlot::MAX_SLOTS);
        if pos >= len {
            return;
        }
        let slot = self.chain[pos];
        if slot == PedalSlot::AmpHead {
            return;
        }
        self.set_slot_enabled(slot, false);
        for i in pos..(len - 1) {
            self.chain[i] = self.chain[i + 1];
        }
        self.chain_len = (len - 1).max(1);
    }

    pub fn clear_to_empty_custom(&mut self) {
        *self = Self::default();
        self.chain[0] = PedalSlot::AmpHead;
        self.chain_len = 1;
    }

    pub fn compact_to_active(&mut self, full_order: [PedalSlot; 16]) {
        let mut out_len = 0usize;
        for slot in full_order {
            if slot == PedalSlot::AmpHead || self.is_slot_enabled(slot) {
                self.chain[out_len] = slot;
                out_len += 1;
            }
        }
        self.chain_len = out_len.max(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackAmpSettings {
    pub enabled: bool,
    pub tuner_mute: bool,
    pub amp: AmpModel,
    pub cab: CabModel,
    pub gain: f32,     // 0.0 .. 1.0
    pub bass: f32,     // 0.0 .. 1.0
    pub mid: f32,      // 0.0 .. 1.0
    pub treble: f32,   // 0.0 .. 1.0
    pub presence: f32, // 0.0 .. 1.0
    pub master: f32,   // 0.0 .. 1.5
    pub pedals: PedalboardSettings,
}

impl Default for TrackAmpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            tuner_mute: false,
            amp: AmpModel::TwinClean,
            cab: CabModel::Cab2x12Twin,
            gain: 0.30,
            bass: 0.50,
            mid: 0.50,
            treble: 0.55,
            presence: 0.45,
            master: 0.85,
            pedals: PedalboardSettings::default(),
        }
    }
}

pub struct VocalPreset {
    pub category: &'static str,
    pub name: &'static str,
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
    pub delay_on: bool,
    pub delay_div: DelayDiv,
    pub delay_mix: f32,
    pub delay_fb: f32,
    pub reverb_on: bool,
    pub reverb_type: ReverbType,
    pub reverb_decay: f32,
    pub reverb_damp: f32,
    pub reverb_mix: f32,
    pub chorus_on: bool,
    pub chorus_rate: f32,
    pub chorus_depth: f32,
    pub chorus_mix: f32,
    pub chip_on: bool,
    pub chip_crush: f32,
    pub chip_mix: f32,
}

impl VocalPreset {
    pub fn apply_to(&self, fx: &mut TrackFxSettings) {
        fx.eq_low = self.eq_low;
        fx.eq_mid = self.eq_mid;
        fx.eq_high = self.eq_high;
        fx.delay_enabled = self.delay_on;
        fx.delay_div = self.delay_div;
        fx.delay_mix = self.delay_mix;
        fx.delay_fb = self.delay_fb;
        fx.reverb_enabled = self.reverb_on;
        fx.reverb_type = self.reverb_type;
        fx.reverb_decay = self.reverb_decay;
        fx.reverb_damp = self.reverb_damp;
        fx.reverb_mix = self.reverb_mix;
        fx.chorus_enabled = self.chorus_on;
        fx.chorus_rate = self.chorus_rate;
        fx.chorus_depth = self.chorus_depth;
        fx.chorus_mix = self.chorus_mix;
        fx.chip_enabled = self.chip_on;
        fx.chip_crush = self.chip_crush;
        fx.chip_mix = self.chip_mix;
    }
}

pub const VOCAL_PRESETS: [VocalPreset; 30] = [
    // STUDIO / CLEAN (6)
    VocalPreset { category: "STUDIO", name: "01 STUDIO CLEAN", eq_low: -2.0, eq_mid: 1.0, eq_high: 2.5, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.1, delay_fb: 0.2, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.28, reverb_damp: 0.45, reverb_mix: 0.14, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.3, chorus_mix: 0.1, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "STUDIO", name: "02 WARM CONDENSER", eq_low: 1.5, eq_mid: 0.5, eq_high: 2.0, delay_on: false, delay_div: DelayDiv::Quarter, delay_mix: 0.1, delay_fb: 0.2, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.42, reverb_damp: 0.5, reverb_mix: 0.18, chorus_on: false, chorus_rate: 0.8, chorus_depth: 0.2, chorus_mix: 0.1, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "STUDIO", name: "03 BROADCAST RADIO", eq_low: -3.5, eq_mid: 3.5, eq_high: 4.0, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.0, delay_fb: 0.0, reverb_on: false, reverb_type: ReverbType::Room, reverb_decay: 0.2, reverb_damp: 0.5, reverb_mix: 0.08, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "STUDIO", name: "04 PODCAST CRISP", eq_low: -4.0, eq_mid: 2.0, eq_high: 3.5, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.0, delay_fb: 0.0, reverb_on: false, reverb_type: ReverbType::Room, reverb_decay: 0.15, reverb_damp: 0.6, reverb_mix: 0.05, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "STUDIO", name: "05 INTIMATE WHISPER", eq_low: -2.5, eq_mid: 1.5, eq_high: 5.0, delay_on: true, delay_div: DelayDiv::DottedEighth, delay_mix: 0.12, delay_fb: 0.22, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.35, reverb_damp: 0.3, reverb_mix: 0.22, chorus_on: false, chorus_rate: 0.7, chorus_depth: 0.2, chorus_mix: 0.1, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "STUDIO", name: "06 AIRY POP LEAD", eq_low: -3.0, eq_mid: 1.0, eq_high: 4.5, delay_on: true, delay_div: DelayDiv::Quarter, delay_mix: 0.16, delay_fb: 0.28, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.58, reverb_damp: 0.25, reverb_mix: 0.24, chorus_on: true, chorus_rate: 1.1, chorus_depth: 0.25, chorus_mix: 0.16, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },

    // LO-FI / VINTAGE (6)
    VocalPreset { category: "LO-FI", name: "07 LO-FI TELEPHONE", eq_low: -12.0, eq_mid: 7.5, eq_high: -10.0, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.1, delay_fb: 0.2, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.35, reverb_damp: 0.7, reverb_mix: 0.15, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.35, chip_mix: 0.45 },
    VocalPreset { category: "LO-FI", name: "08 AM RADIO 50S", eq_low: -10.0, eq_mid: 6.0, eq_high: -7.5, delay_on: true, delay_div: DelayDiv::Sixteenth, delay_mix: 0.18, delay_fb: 0.12, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.42, reverb_damp: 0.65, reverb_mix: 0.22, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.22, chip_mix: 0.28 },
    VocalPreset { category: "LO-FI", name: "09 VINTAGE TAPE VOX", eq_low: -1.5, eq_mid: 2.5, eq_high: -3.5, delay_on: true, delay_div: DelayDiv::Eighth, delay_mix: 0.22, delay_fb: 0.25, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.48, reverb_damp: 0.6, reverb_mix: 0.20, chorus_on: true, chorus_rate: 0.45, chorus_depth: 0.45, chorus_mix: 0.18, chip_on: false, chip_crush: 0.15, chip_mix: 0.15 },
    VocalPreset { category: "LO-FI", name: "10 BEDROOM CASSETTE", eq_low: -3.0, eq_mid: 2.0, eq_high: -4.0, delay_on: true, delay_div: DelayDiv::DottedEighth, delay_mix: 0.18, delay_fb: 0.32, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.45, reverb_damp: 0.65, reverb_mix: 0.24, chorus_on: true, chorus_rate: 0.55, chorus_depth: 0.55, chorus_mix: 0.25, chip_on: false, chip_crush: 0.2, chip_mix: 0.15 },
    VocalPreset { category: "LO-FI", name: "11 MEGAPHONE GRIT", eq_low: -12.0, eq_mid: 9.0, eq_high: -6.0, delay_on: true, delay_div: DelayDiv::Sixteenth, delay_mix: 0.20, delay_fb: 0.18, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.30, reverb_damp: 0.5, reverb_mix: 0.18, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.50, chip_mix: 0.65 },
    VocalPreset { category: "LO-FI", name: "12 VINYL SOUL", eq_low: 2.0, eq_mid: 1.5, eq_high: -2.5, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.1, delay_fb: 0.2, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.55, reverb_damp: 0.55, reverb_mix: 0.28, chorus_on: false, chorus_rate: 0.8, chorus_depth: 0.25, chorus_mix: 0.1, chip_on: false, chip_crush: 0.15, chip_mix: 0.15 },

    // INDIE / DREAMY (6)
    VocalPreset { category: "INDIE", name: "13 DREAM POP HALL", eq_low: -3.0, eq_mid: 0.0, eq_high: 3.0, delay_on: true, delay_div: DelayDiv::DottedEighth, delay_mix: 0.28, delay_fb: 0.45, reverb_on: true, reverb_type: ReverbType::Hall, reverb_decay: 0.82, reverb_damp: 0.3, reverb_mix: 0.42, chorus_on: true, chorus_rate: 0.9, chorus_depth: 0.48, chorus_mix: 0.28, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "INDIE", name: "14 SHOEGAZE WASH", eq_low: -4.0, eq_mid: -1.0, eq_high: 2.0, delay_on: true, delay_div: DelayDiv::Quarter, delay_mix: 0.35, delay_fb: 0.55, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_decay: 0.88, reverb_damp: 0.22, reverb_mix: 0.55, chorus_on: true, chorus_rate: 1.3, chorus_depth: 0.65, chorus_mix: 0.38, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "INDIE", name: "15 SLAPBACK ELVIS", eq_low: -2.0, eq_mid: 2.5, eq_high: 2.0, delay_on: true, delay_div: DelayDiv::ThirtySecond, delay_mix: 0.35, delay_fb: 0.10, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.40, reverb_damp: 0.45, reverb_mix: 0.18, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "INDIE", name: "16 INDIE DOUBLE", eq_low: -2.5, eq_mid: 1.5, eq_high: 2.5, delay_on: true, delay_div: DelayDiv::ThirtySecond, delay_mix: 0.22, delay_fb: 0.08, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.35, reverb_damp: 0.4, reverb_mix: 0.18, chorus_on: true, chorus_rate: 1.8, chorus_depth: 0.32, chorus_mix: 0.35, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "INDIE", name: "17 CHORUS ANGEL", eq_low: -3.0, eq_mid: 0.5, eq_high: 4.0, delay_on: true, delay_div: DelayDiv::Eighth, delay_mix: 0.20, delay_fb: 0.35, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_decay: 0.78, reverb_damp: 0.2, reverb_mix: 0.38, chorus_on: true, chorus_rate: 1.2, chorus_depth: 0.55, chorus_mix: 0.42, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "INDIE", name: "18 ETHEREAL CATHEDRAL", eq_low: -4.0, eq_mid: 0.0, eq_high: 3.5, delay_on: true, delay_div: DelayDiv::Quarter, delay_mix: 0.25, delay_fb: 0.48, reverb_on: true, reverb_type: ReverbType::Hall, reverb_decay: 0.90, reverb_damp: 0.25, reverb_mix: 0.52, chorus_on: false, chorus_rate: 0.8, chorus_depth: 0.3, chorus_mix: 0.15, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },

    // ROCK / AGGRESSIVE (6)
    VocalPreset { category: "ROCK", name: "19 GARAGE ROCK GRIT", eq_low: -4.0, eq_mid: 4.5, eq_high: 2.0, delay_on: true, delay_div: DelayDiv::Sixteenth, delay_mix: 0.22, delay_fb: 0.18, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.45, reverb_damp: 0.45, reverb_mix: 0.25, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.25, chip_mix: 0.30 },
    VocalPreset { category: "ROCK", name: "20 GRUNGE OVERDRIVE", eq_low: 1.0, eq_mid: 3.5, eq_high: 1.5, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.15, delay_fb: 0.2, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.48, reverb_damp: 0.4, reverb_mix: 0.22, chorus_on: true, chorus_rate: 1.5, chorus_depth: 0.35, chorus_mix: 0.22, chip_on: true, chip_crush: 0.30, chip_mix: 0.35 },
    VocalPreset { category: "ROCK", name: "21 PUNK SHOUT", eq_low: -5.0, eq_mid: 5.5, eq_high: 3.0, delay_on: true, delay_div: DelayDiv::ThirtySecond, delay_mix: 0.18, delay_fb: 0.12, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.32, reverb_damp: 0.5, reverb_mix: 0.16, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.32, chip_mix: 0.38 },
    VocalPreset { category: "ROCK", name: "22 DISTORTED SCREAMER", eq_low: -6.0, eq_mid: 6.5, eq_high: 2.5, delay_on: true, delay_div: DelayDiv::Eighth, delay_mix: 0.15, delay_fb: 0.25, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.50, reverb_damp: 0.45, reverb_mix: 0.20, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.55, chip_mix: 0.58 },
    VocalPreset { category: "ROCK", name: "23 INDUSTRIAL RADIO", eq_low: -8.0, eq_mid: 7.0, eq_high: -2.0, delay_on: true, delay_div: DelayDiv::Sixteenth, delay_mix: 0.28, delay_fb: 0.38, reverb_on: true, reverb_type: ReverbType::Hall, reverb_decay: 0.65, reverb_damp: 0.55, reverb_mix: 0.28, chorus_on: false, chorus_rate: 1.0, chorus_depth: 0.2, chorus_mix: 0.0, chip_on: true, chip_crush: 0.62, chip_mix: 0.72 },
    VocalPreset { category: "ROCK", name: "24 ARENA ROCK LEAD", eq_low: -1.5, eq_mid: 3.0, eq_high: 3.5, delay_on: true, delay_div: DelayDiv::Quarter, delay_mix: 0.24, delay_fb: 0.38, reverb_on: true, reverb_type: ReverbType::Hall, reverb_decay: 0.72, reverb_damp: 0.35, reverb_mix: 0.32, chorus_on: true, chorus_rate: 1.0, chorus_depth: 0.25, chorus_mix: 0.18, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },

    // MODERN / FX (6)
    VocalPreset { category: "MODERN / FX", name: "25 MODERN TRAP VERB", eq_low: -3.5, eq_mid: 1.5, eq_high: 4.5, delay_on: true, delay_div: DelayDiv::DottedEighth, delay_mix: 0.24, delay_fb: 0.42, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.68, reverb_damp: 0.28, reverb_mix: 0.34, chorus_on: true, chorus_rate: 1.4, chorus_depth: 0.28, chorus_mix: 0.20, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "MODERN / FX", name: "26 80S SYNTH POP", eq_low: -2.0, eq_mid: 2.0, eq_high: 3.5, delay_on: true, delay_div: DelayDiv::Eighth, delay_mix: 0.25, delay_fb: 0.35, reverb_on: true, reverb_type: ReverbType::Plate, reverb_decay: 0.70, reverb_damp: 0.20, reverb_mix: 0.36, chorus_on: true, chorus_rate: 1.6, chorus_depth: 0.55, chorus_mix: 0.38, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "MODERN / FX", name: "27 DARK R&B", eq_low: 2.5, eq_mid: -1.5, eq_high: -1.0, delay_on: true, delay_div: DelayDiv::Quarter, delay_mix: 0.22, delay_fb: 0.45, reverb_on: true, reverb_type: ReverbType::Hall, reverb_decay: 0.75, reverb_damp: 0.65, reverb_mix: 0.35, chorus_on: true, chorus_rate: 0.6, chorus_depth: 0.40, chorus_mix: 0.22, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
    VocalPreset { category: "MODERN / FX", name: "28 8-BIT VOCODER", eq_low: -4.0, eq_mid: 3.0, eq_high: 1.0, delay_on: true, delay_div: DelayDiv::Sixteenth, delay_mix: 0.22, delay_fb: 0.30, reverb_on: true, reverb_type: ReverbType::Room, reverb_decay: 0.35, reverb_damp: 0.4, reverb_mix: 0.18, chorus_on: true, chorus_rate: 3.2, chorus_depth: 0.70, chorus_mix: 0.45, chip_on: true, chip_crush: 0.72, chip_mix: 0.85 },
    VocalPreset { category: "MODERN / FX", name: "29 ROBOT BITCRUSH", eq_low: -3.0, eq_mid: 4.0, eq_high: 0.0, delay_on: false, delay_div: DelayDiv::Eighth, delay_mix: 0.1, delay_fb: 0.2, reverb_on: false, reverb_type: ReverbType::Room, reverb_decay: 0.2, reverb_damp: 0.5, reverb_mix: 0.1, chorus_on: true, chorus_rate: 4.5, chorus_depth: 0.80, chorus_mix: 0.55, chip_on: true, chip_crush: 0.82, chip_mix: 0.90 },
    VocalPreset { category: "MODERN / FX", name: "30 DEEP SPACE ECHO", eq_low: -3.0, eq_mid: 0.0, eq_high: 2.5, delay_on: true, delay_div: DelayDiv::DottedEighth, delay_mix: 0.42, delay_fb: 0.68, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_decay: 0.92, reverb_damp: 0.18, reverb_mix: 0.55, chorus_on: true, chorus_rate: 0.5, chorus_depth: 0.45, chorus_mix: 0.25, chip_on: false, chip_crush: 0.0, chip_mix: 0.0 },
];

pub struct AmpPreset {
    pub category: &'static str,
    pub name: &'static str,
    pub amp: AmpModel,
    pub cab: CabModel,
    pub gain: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub presence: f32,
    pub master: f32,
    pub reverb_on: bool,
    pub reverb_type: ReverbType,
    pub reverb_mix: f32,
    pub chorus_on: bool,
    pub chorus_mix: f32,
    pub delay_on: bool,
    pub delay_mix: f32,
}

impl AmpPreset {
    pub fn apply_to(&self, fx: &mut TrackFxSettings) {
        fx.amp.enabled = true;
        fx.amp.amp = self.amp;
        fx.amp.cab = self.cab;
        fx.amp.gain = self.gain;
        fx.amp.bass = self.bass;
        fx.amp.mid = self.mid;
        fx.amp.treble = self.treble;
        fx.amp.presence = self.presence;
        fx.amp.master = self.master;

        // Build dedicated Pedalboard configuration (100% independent of Rack FX!)
        let mut p = PedalboardSettings::default();
        let n = self.name;

        // Choose authentic real-world daisy chain order per song / genre!
        let full_order = if n.contains("ONLY SHALLOW")
            || n.contains("WHEN YOU SLEEP")
            || n.contains("LOVELESS")
            || n.contains("SOMETIMES MBV")
            || n.contains("WHIRR")
        {
            PedalSlot::SHOEGAZE_CHAIN // Hall Verb -> Big Muff -> Amp -> Chorus -> Delay (True MBV Loveless!)
        } else if n.contains("MISIRLOU")
            || n.contains("WICKED GAME")
            || n.contains("SPAGHETTI")
            || n.contains("SURFIN")
            || n.contains("SLEEPWALK")
            || n.contains("TWIN PEAKS")
            || n.contains("CHICHA")
            || n.contains("KHURANG")
        {
            PedalSlot::SURF_CHAIN // SurfyBear Spring Tank -> Amp -> Tremolo -> Tape Echo (True Surf Drip!)
        } else if n.contains("ELEPHANT") || n.contains("SOUVLAKI") || n.contains("FEELS LIKE") {
            PedalSlot::PSYCH_CHAIN // Phase 90 -> Tape Delay -> Fuzz Face -> Amp -> Reverb (Tame Impala / Psych!)
        } else if n.contains("CHERRY")
            || n.contains("SPACE SONG")
            || n.contains("ALISON")
            || n.contains("CHAMBER")
            || n.contains("A FOREST")
            || n.contains("LUSH")
            || n.contains("SEXTAPE")
            || n.contains("CIGARETTES")
        {
            PedalSlot::DREAM_CHAIN // Flanger + Phaser + Chorus + Delay + Reverb all Post-Amp
        } else if n.contains("VOODOO CHILD")
            || n.contains("CHERUB ROCK")
            || n.contains("PURPLE HAZE")
            || n.contains("TODAY SIAMESE")
        {
            PedalSlot::FUZZ_FIRST_CHAIN // Fuzz Face / Big Muff straight from pickups before Comp/Amp
        } else {
            PedalSlot::DEFAULT_CHAIN
        };

        // 0. DigiTech Drop / Pitch Shifter: real drop tunings (B STD baritone, Eb STD, D STD, C# STD, C STD, A STD)
        if n.contains("MK.GEE") || n.contains("DUALITY") {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-5); // B Standard Baritone
            p.pitch_tone = if n.contains("DUALITY") { 0.72 } else if n.contains("ALESIS") || n.contains("I WANT") { 0.48 } else { 0.44 };
            p.pitch_mix = 1.0;
        } else if n.contains("BLIND KORN") {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-7); // A Standard 7-String
            p.pitch_tone = 0.70;
            p.pitch_mix = 1.0;
        } else if n.contains("TOXICITY") || n.contains("GO WITH THE FLOW") || n.contains("DIGITAL BATH") {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-4); // C Standard
            p.pitch_tone = if n.contains("DIGITAL BATH") { 0.52 } else { 0.68 };
            p.pitch_mix = 1.0;
        } else if n.contains("BE QUIET") {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-3); // C# Standard
            p.pitch_tone = 0.66;
            p.pitch_mix = 1.0;
        } else if n.contains("HEART-SHAPED") || n.contains("BLACK HOLE SUN") {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-2); // D Standard
            p.pitch_tone = 0.64;
            p.pitch_mix = 1.0;
        } else if n.contains("MAYONAISE")
            || n.contains("CASTLES MADE")
            || n.contains("BOLD AS LOVE")
            || n.contains("LENNY SRV")
            || n.contains("1979 SMASHING")
            || n.contains("ROOSTER ALICE")
            || n.contains("LONGVIEW GREEN")
        {
            p.pitch_on = true;
            p.pitch_shift = PedalSlot::pitch_norm_for_semitones(-1); // Eb Standard
            p.pitch_tone = 0.62;
            p.pitch_mix = 1.0;
        }

        // 1. MXR Dyna Comp (Red): funk, neo-soul, math rock, country twang, bass & jangle
        if matches!(self.category, "CLEAN" | "ACOUSTIC")
            || n.contains("MK.GEE")
            || n.contains("REDBONE")
            || n.contains("FRANK OCEAN")
            || n.contains("D'ANGELO")
            || n.contains("GET LUCKY")
            || n.contains("LE FREAK")
            || n.contains("SHINE ON")
            || n.contains("DREAMS FLEETWOOD")
            || n.contains("NEON JOHN")
            || n.contains("BREATHE DEEPER")
            || n.contains("AMERICAN FOOTBALL")
            || n.contains("PLAYING GOD")
            || n.contains("TEEN TOWN")
            || n.contains("AEROPLANE")
            || n.contains("SOMETHING BEATLES")
            || n.contains("DARK NECESSITIES")
            || n.contains("P-BASS")
            || n.contains("SLAP")
            || n.contains("BASS VI CHIME")
            || n.contains("VIOLIN BASS")
            || n.contains("HOFNER")
            || n.contains("RICKENBACKER")
            || n.contains("LESS I KNOW")
            || n.contains("MONEY PINK")
            || n.contains("SONIDERA")
            || n.contains("MEN I TRUST")
        {
            p.comp_on = true;
            p.comp_sens = if n.contains("FUNK") || n.contains("SLAP") || n.contains("SULTANS") || n.contains("POLYPHIA") || n.contains("CHIC") || n.contains("GET LUCKY") || n.contains("AEROPLANE") {
                0.68
            } else if n.contains("MK.GEE") || n.contains("REDBONE") {
                0.56
            } else {
                0.44
            };
            p.comp_attack = if n.contains("FUNK") || n.contains("SLAP") || n.contains("CHIC") || n.contains("POLYPHIA") || n.contains("GET LUCKY") || n.contains("AEROPLANE") {
                0.20
            } else if n.contains("MK.GEE") || n.contains("REDBONE") {
                0.28
            } else {
                0.40
            };
            p.comp_level = 0.68;
        }

        // 2. Klon Centaur (Gold): transparent harmonic overdrive on blues, neo-soul, sparkly indie, classic rock, Mk.gee Tascam 424 preamp grit
        if n.contains("LITTLE WING")
            || n.contains("GRAVITY")
            || n.contains("NEVER MEANT")
            || n.contains("YELLOW")
            || n.contains("SLOW DANCING")
            || n.contains("SOMEDAY")
            || n.contains("WHOLE LOTTA")
            || n.contains("SULTANS CRUNCH")
            || n.contains("SMOKE ON THE WATER")
            || n.contains("MK.GEE")
            || n.contains("BAD HABIT")
            || n.contains("BAGS CLAIRO")
            || n.contains("LET IT HAPPEN")
            || n.contains("CRIMEN")
            || n.contains("LABIOS ROTOS")
            || n.contains("BAJAN SPINETTA")
            || n.contains("CASTLES MADE")
            || n.contains("STAIRWAY")
            || n.contains("NEON JOHN")
            || n.contains("JIGSAW FALLING")
            || n.contains("GRACE JEFF")
            || n.contains("HONESTLY AMERICAN")
        {
            p.klon_on = true;
            p.klon_gain = if n.contains("MK.GEE DREAM") || n.contains("ARE YOU LOOKING") {
                0.62
            } else if n.contains("MK.GEE ALESIS") || n.contains("I WANT MK.GEE") {
                0.38
            } else if n.contains("GRAVITY") || n.contains("SLOW DANCING") || n.contains("SOMEDAY") || n.contains("BAD HABIT") || n.contains("NEON JOHN") {
                0.34
            } else {
                0.46
            };
            p.klon_treble = if n.contains("MK.GEE DREAM") || n.contains("ARE YOU LOOKING") {
                0.36
            } else if n.contains("MK.GEE ALESIS") || n.contains("I WANT MK.GEE") {
                0.44
            } else {
                0.62
            };
            p.klon_out = if n.contains("MK.GEE") { 0.66 } else { 0.64 };
        }

        // 3. Ibanez TS-9 Tube Screamer (Green): SRV blues, Plexi boost, metal pre-tighten, garage, rock en espanol
        if n.contains("PRIDE & JOY")
            || n.contains("BACK IN BLACK")
            || n.contains("SWEET CHILD")
            || n.contains("PUPPETS")
            || n.contains("CHOP SUEY")
            || n.contains("LAST NITE")
            || n.contains("KILLING")
            || n.contains("REPTILIA")
            || n.contains("ENANITOS")
            || n.contains("CRAZY TRAIN")
            || n.contains("MY OWN SUMMER")
            || n.contains("HARD TO EXPLAIN")
            || n.contains("DE MUSICA LIGERA")
            || n.contains("BAILANDO SOLO")
            || n.contains("TOXICITY")
            || n.contains("DUALITY")
        {
            p.od_on = true;
            p.od_drive = if self.category == "DISTORTION" { 0.20 } else { 0.50 };
            p.od_tone = if self.category == "DISTORTION" { 0.72 } else { 0.62 };
            p.od_level = 0.65;
        }

        // 4. ProCo RAT 2 (Black): Pixies, Ride, Radiohead, Arctic Monkeys, QOTSA, Nirvana Bleach, Tool Bass, Post-Punk!
        if n.contains("WHERE IS MY MIND")
            || n.contains("LEAVE THEM")
            || n.contains("DO I WANNA KNOW")
            || n.contains("NO ONE KNOWS")
            || n.contains("SEVEN NATION DRIVE")
            || n.contains("VAPOUR TRAIL")
            || n.contains("DIIV")
            || n.contains("TITLE FIGHT")
            || n.contains("FLUORESCENT")
            || n.contains("CREEP")
            || n.contains("PARANOID ANDROID")
            || n.contains("BLEACH")
            || n.contains("IRON MAN")
            || n.contains("R U MINE")
            || n.contains("SCHISM")
            || n.contains("WHEN THE SUN HITS")
            || n.contains("OBSTACLE 1")
            || n.contains("DISORDER JOY")
            || n.contains("TEEN AGE RIOT")
            || n.contains("PUENTE CERATI")
            || n.contains("1979 SMASHING")
            || n.contains("GO WITH THE FLOW")
            || n.contains("NIB SABBATH")
        {
            p.rat_on = true;
            p.rat_dist = if n.contains("DIIV") || n.contains("FLUORESCENT") || n.contains("OBSTACLE 1") || n.contains("1979 SMASHING") {
                0.38
            } else if n.contains("NO ONE KNOWS") || n.contains("BLEACH") || n.contains("IRON MAN") || n.contains("GO WITH THE FLOW") {
                0.66
            } else {
                0.52
            };
            p.rat_filter = if n.contains("DO I WANNA KNOW") || n.contains("R U MINE") { 0.54 } else { 0.40 };
            p.rat_vol = 0.65;
        }

        // 5. Boss DS-1 Distortion (Orange): Kurt Cobain Nirvana grunge, Green Day punk!
        if n.contains("TEEN SPIRIT") || n.contains("TERRITORIAL") || n.contains("AMERICAN IDIOT") || n.contains("HEART-SHAPED") {
            p.dist_on = true;
            p.dist_gain = if n.contains("AMERICAN IDIOT") { 0.48 } else { 0.70 };
            p.dist_tone = 0.56;
            p.dist_level = 0.65;
        }

        // 6. EHX Big Muff Pi (Wide Silver/Red): MBV Loveless, Siamese Dream, Dopesmoker, Gilmour, Dinosaur Jr, Korn!
        if n.contains("CHERUB ROCK")
            || n.contains("TODAY SIAMESE")
            || n.contains("DOPESMOKER")
            || n.contains("FUNERALOPOLIS")
            || n.contains("ONLY SHALLOW")
            || n.contains("WHEN YOU SLEEP")
            || n.contains("LOVELESS")
            || n.contains("SOMETIMES MBV")
            || n.contains("WHIRR")
            || n.contains("SAY IT AIN")
            || n.contains("BALL & BISCUIT")
            || n.contains("HYSTERIA")
            || n.contains("SEVEN NATION SUB")
            || n.contains("TO HERE KNOWS")
            || n.contains("FEEL THE PAIN")
            || n.contains("MAYONAISE")
            || n.contains("COMFORTABLY NUMB")
            || n.contains("BLIND KORN")
        {
            p.fuzz_on = true;
            p.fuzz_sustain = if n.contains("CHERUB ROCK") || n.contains("DOPESMOKER") || n.contains("FUNERALOPOLIS") || n.contains("MAYONAISE") {
                0.74
            } else {
                0.62
            };
            p.fuzz_tone = if n.contains("DOPESMOKER") || n.contains("FUNERALOPOLIS") || n.contains("BLIND KORN") { 0.40 } else { 0.60 };
            p.fuzz_level = 0.64;
        }

        // 7. Dunlop Fuzz Face (Round Turquoise): Hendrix, Funkadelic Maggot Brain, Tame Impala, Muse, Beastie Boys!
        if n.contains("VOODOO CHILD")
            || n.contains("PURPLE HAZE")
            || n.contains("ELEPHANT")
            || n.contains("FEELS LIKE")
            || n.contains("PLUG IN BABY")
            || n.contains("SABOTAGE")
            || n.contains("MAGGOT BRAIN")
        {
            p.ff_on = true;
            p.ff_fuzz = if n.contains("VOODOO CHILD") || n.contains("PURPLE HAZE") || n.contains("MAGGOT BRAIN") { 0.80 } else { 0.72 };
            p.ff_bias = if n.contains("ELEPHANT") || n.contains("FEELS LIKE") { 0.44 } else { 0.56 };
            p.ff_vol = 0.65;
        }

        // 8. MXR Phase 90 (Burnt Orange): Redbone Childish Gambino, Funkadelic, Pink Floyd, Tame Impala, Khruangbin, Radiohead!
        if n.contains("REDBONE FUNK PHASER")
            || n.contains("MAGGOT BRAIN")
            || n.contains("ELEPHANT")
            || n.contains("FEELS LIKE")
            || n.contains("LET IT HAPPEN")
            || n.contains("BREATHE DEEPER")
            || n.contains("CHAMBER")
            || n.contains("SPACE SONG")
            || n.contains("KHURANG")
            || n.contains("WHITE GLOVES")
            || n.contains("SHINE ON")
            || n.contains("PARANOID ANDROID")
            || n.contains("PLUG IN BABY")
            || n.contains("LESS I KNOW")
        {
            p.phaser_on = true;
            p.phaser_rate = if n.contains("REDBONE") {
                0.24
            } else if n.contains("ELEPHANT") || n.contains("PARANOID ANDROID") {
                0.46
            } else {
                0.28
            };
            p.phaser_depth = if n.contains("REDBONE") || n.contains("MAGGOT BRAIN") { 0.72 } else { 0.58 };
            p.phaser_fb = if n.contains("REDBONE") {
                0.44
            } else if n.contains("ELEPHANT") || n.contains("PLUG IN BABY") {
                0.48
            } else {
                0.30
            };
        }

        // 9. Boss BF-2 Flanger (Purple): The Cure, Cocteau Twins, Prince, Hendrix Bold As Love, Caifanes, Joy Division, Peter Hook!
        if n.contains("JUST LIKE HEAVEN")
            || n.contains("A FOREST")
            || n.contains("NEW ORDER")
            || n.contains("CAIFANES")
            || n.contains("AFUERA CAIFANES")
            || n.contains("CHERRY")
            || n.contains("HEAVEN OR LAS VEGAS")
            || n.contains("PICTURES OF YOU")
            || n.contains("SOUVLAKI")
            || n.contains("LUSH")
            || n.contains("JOY POST-PUNK")
            || n.contains("DISORDER JOY")
            || n.contains("WHEN DOVES CRY")
            || n.contains("BOLD AS LOVE")
            || n.contains("AGE OF CONSENT")
            || n.contains("SCHISM")
        {
            p.flanger_on = true;
            p.flanger_man = 0.48;
            p.flanger_rate = if n.contains("JOY POST-PUNK") || n.contains("A FOREST") || n.contains("DISORDER JOY") { 0.36 } else { 0.26 };
            p.flanger_res = if n.contains("SOUVLAKI") || n.contains("A FOREST") || n.contains("BOLD AS LOVE") { 0.58 } else { 0.42 };
        }

        // 10. EHX Small Clone Chorus (Teal Blue)
        if self.chorus_on {
            p.chorus_on = true;
            p.chorus_rate = if n.contains("COME AS YOU ARE") || n.contains("MAC DEMARCO") || n.contains("FREAKING OUT") || n.contains("ODE TO VICEROY") {
                0.54
            } else if n.contains("MK.GEE") || n.contains("REDBONE") {
                0.24
            } else if self.category == "SHOEGAZE" {
                0.40
            } else {
                0.36
            };
            p.chorus_depth = (self.chorus_mix * 1.15).clamp(0.24, 0.80);
            p.chorus_mix = (self.chorus_mix * 1.05).clamp(0.26, 0.72);
        }

        // 11. Boss TR-2 Tremolo (Deep Green): surf, spaghetti western, Twin Peaks, Faye Webster, D'Angelo, Enjambre
        if n.contains("WICKED GAME")
            || n.contains("MISIRLOU")
            || n.contains("SPAGHETTI")
            || n.contains("ALISON")
            || n.contains("SLEEPWALK")
            || n.contains("NO SURPRISES")
            || n.contains("TWIN PEAKS")
            || n.contains("SURFIN")
            || n.contains("UNTITLED D'ANGELO")
            || n.contains("KINGSTON FAYE")
            || n.contains("DULCE SOLEDAD")
        {
            p.trem_on = true;
            p.trem_rate = if n.contains("MISIRLOU") || n.contains("SURFIN") { 0.64 } else { 0.34 };
            p.trem_depth = if n.contains("ALISON") || n.contains("NO SURPRISES") || n.contains("D'ANGELO") { 0.30 } else { 0.54 };
            p.trem_wave = if n.contains("MISIRLOU") || n.contains("TWIN PEAKS") { 0.42 } else { 0.18 };
        }

        // 12. Roland RE-201 Tape Delay (Wide Dark Green)
        if self.delay_on {
            p.delay_on = true;
            p.delay_time = if self.category == "SHOEGAZE" || n.contains("SPACE SONG") || n.contains("CIGARETTES") || n.contains("SODA STEREO") || n.contains("PERSIANA") || n.contains("WEIRD FISHES") {
                0.52
            } else if n.contains("WICKED GAME") || n.contains("SPAGHETTI") || n.contains("CHICHA") || n.contains("WHOLE LOTTA") || n.contains("TIME YOU") {
                0.24 // classic slapback / chicha echo
            } else {
                0.42
            };
            p.delay_fb = if self.category == "SHOEGAZE" || n.contains("CIGARETTES") || n.contains("SHINE ON") { 0.52 } else { 0.38 };
            p.delay_mix = self.delay_mix.clamp(0.14, 0.44);
        }

        // 13. SurfyBear Metal Spring Reverb (Extra-Wide Surf Tank): surf drip, Chicha, Khruangbin, Mac DeMarco, Strokes, King Krule, Enjambre!
        let use_surfy = n.contains("MISIRLOU")
            || n.contains("WICKED GAME")
            || n.contains("SPAGHETTI")
            || n.contains("THIS CHARMING")
            || n.contains("LAST NITE")
            || n.contains("KHURANG")
            || n.contains("WHITE GLOVES")
            || n.contains("TIME YOU & I")
            || n.contains("MAC DEMARCO")
            || n.contains("FREAKING OUT")
            || n.contains("ODE TO VICEROY")
            || n.contains("DARK RED STEVE")
            || n.contains("EASY EASY")
            || n.contains("OBSTACLE 1")
            || n.contains("LA CELULA")
            || n.contains("DULCE SOLEDAD")
            || n.contains("CASTLES MADE")
            || n.contains("LENNY SRV")
            || n.contains("CHICHA")
            || n.contains("SLEEPWALK")
            || n.contains("SOMEDAY")
            || n.contains("TWIN PEAKS")
            || n.contains("FLUORESCENT")
            || n.contains("REPTILIA")
            || n.contains("SAY IT AIN")
            || n.contains("SURFIN")
            || n.contains("PURPLE HAZE")
            || n.contains("BALL & BISCUIT")
            || n.contains("MONEY PINK");
        if use_surfy {
            p.surfy_on = true;
            p.surfy_dwell = if n.contains("MISIRLOU") || n.contains("SPAGHETTI") || n.contains("SURFIN") || n.contains("TWIN PEAKS") {
                0.84
            } else {
                0.62
            };
            p.surfy_tone = if n.contains("MISIRLOU") || n.contains("SURFIN") || n.contains("CHICHA") { 0.74 } else { 0.58 };
            p.surfy_mix = if n.contains("MISIRLOU") || n.contains("WICKED GAME") || n.contains("SURFIN") { 0.50 } else { 0.30 };
        } else if self.reverb_on {
            // 14. TC Hall of Fame Reverb (Burgundy): lush Hall / Cavern / Plate (huge blooming tails on Shoegaze!)
            p.reverb_on = true;
            p.reverb_decay = match self.reverb_type {
                ReverbType::Cavern => if self.category == "SHOEGAZE" { 0.88 } else { 0.82 },
                ReverbType::Hall => if self.category == "SHOEGAZE" { 0.80 } else { 0.72 },
                ReverbType::Plate => 0.58,
                ReverbType::Room => 0.42,
            };
            p.reverb_tone = if n.contains("MK.GEE DREAM") {
                0.38
            } else if n.contains("MK.GEE ALESIS") {
                0.44
            } else {
                match self.reverb_type {
                    ReverbType::Cavern | ReverbType::Plate => 0.68,
                    _ => 0.54,
                }
            };
            p.reverb_mix = if self.category == "SHOEGAZE" {
                (self.reverb_mix * 1.25).clamp(0.36, 0.68)
            } else {
                self.reverb_mix.clamp(0.14, 0.62)
            };
        }

        // Compact the board so only the song's real pedals + AMP & CAB appear on the daisy chain!
        p.compact_to_active(full_order);
        fx.amp.pedals = p;
    }
}

#[derive(Debug, Clone)]
pub struct CustomAmpPreset {
    pub name: String,
    pub settings: TrackAmpSettings,
}

impl CustomAmpPreset {
    fn config_path() -> std::path::PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(appdata)
                    .join("fihhlab")
                    .join("custom_amps.cfg");
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(local)
                    .join("fihhlab")
                    .join("custom_amps.cfg");
            }
            if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(profile)
                    .join("AppData")
                    .join("Roaming")
                    .join("fihhlab")
                    .join("custom_amps.cfg");
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(xdg)
                    .join("fihhlab")
                    .join("custom_amps.cfg");
            }
            if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(home)
                    .join(".config")
                    .join("fihhlab")
                    .join("custom_amps.cfg");
            }
        }
        std::path::PathBuf::from("fihhlab_custom_amps.cfg")
    }

    pub fn serialize_line(&self) -> String {
        let s = self.settings;
        let p = s.pedals;
        let clean_name = self.name.replace(['|', '\r', '\n'], " ");
        let b = |v: bool| if v { 1 } else { 0 };
        let mut buf = format!(
            "V3|{}|{}|{}|{:.3}|{:.3}|{:.3}|{:.3}|{:.3}|{:.3}|{}",
            clean_name, s.amp as u8, s.cab as u8, s.gain, s.bass, s.mid, s.treble, s.presence, s.master, p.chain_len
        );
        for k in 0..PedalSlot::MAX_SLOTS {
            buf.push_str(&format!("|{}", p.chain[k] as u8));
        }
        buf.push_str(&format!(
            "|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{:.3}|{:.3}",
            b(p.comp_on), p.comp_sens, p.comp_attack, p.comp_level,
            b(p.klon_on), p.klon_gain, p.klon_treble, p.klon_out,
            b(p.od_on), p.od_drive, p.od_tone, p.od_level,
            b(p.rat_on), p.rat_dist, p.rat_filter, p.rat_vol,
            b(p.dist_on), p.dist_gain, p.dist_tone, p.dist_level,
            b(p.fuzz_on), p.fuzz_sustain, p.fuzz_tone, p.fuzz_level,
            b(p.ff_on), p.ff_vol, p.ff_fuzz, p.ff_bias,
            b(p.phaser_on), p.phaser_rate, p.phaser_depth, p.phaser_fb,
            b(p.flanger_on), p.flanger_man, p.flanger_rate, p.flanger_res,
            b(p.chorus_on), p.chorus_rate, p.chorus_depth, p.chorus_mix,
            b(p.trem_on), p.trem_rate, p.trem_depth, p.trem_wave,
            b(p.delay_on), p.delay_time, p.delay_fb, p.delay_mix,
            b(p.surfy_on), p.surfy_dwell, p.surfy_tone, p.surfy_mix,
            b(p.reverb_on), p.reverb_decay, p.reverb_tone, p.reverb_mix,
            b(p.pitch_on), p.pitch_shift, p.pitch_tone, p.pitch_mix,
        ));
        buf
    }

    pub fn parse_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.split('|').collect();
        let ver = parts.first().copied()?;
        let (saved_slots, min_len) = match ver {
            "V2" => (15usize, 82usize),
            "V3" => (16usize, 87usize),
            _ => return None,
        };
        if parts.len() < min_len {
            return None;
        }
        let f = |i: usize, d: f32| parts.get(i).and_then(|s| s.parse::<f32>().ok()).unwrap_or(d);
        let u = |i: usize, d: u8| parts.get(i).and_then(|s| s.parse::<u8>().ok()).unwrap_or(d);
        let b = |i: usize| parts.get(i).map_or(false, |s| *s == "1");
        let mut s = TrackAmpSettings::default();
        s.enabled = true;
        s.amp = AmpModel::from_u8(u(2, 1));
        s.cab = CabModel::from_u8(u(3, 2));
        s.gain = f(4, 0.30);
        s.bass = f(5, 0.50);
        s.mid = f(6, 0.50);
        s.treble = f(7, 0.55);
        s.presence = f(8, 0.45);
        s.master = f(9, 0.85);
        let mut p = PedalboardSettings::default();
        p.chain_len = (u(10, 1) as usize).clamp(1, saved_slots.min(PedalSlot::MAX_SLOTS));
        for k in 0..saved_slots.min(PedalSlot::MAX_SLOTS) {
            p.chain[k] = PedalSlot::from_u8(u(11 + k, k as u8));
        }
        let mut idx = 11 + saved_slots;
        let mut next4 = || {
            let res = (b(idx), f(idx + 1, 0.5), f(idx + 2, 0.5), f(idx + 3, 0.5));
            idx += 4;
            res
        };
        (p.comp_on, p.comp_sens, p.comp_attack, p.comp_level) = next4();
        (p.klon_on, p.klon_gain, p.klon_treble, p.klon_out) = next4();
        (p.od_on, p.od_drive, p.od_tone, p.od_level) = next4();
        (p.rat_on, p.rat_dist, p.rat_filter, p.rat_vol) = next4();
        (p.dist_on, p.dist_gain, p.dist_tone, p.dist_level) = next4();
        (p.fuzz_on, p.fuzz_sustain, p.fuzz_tone, p.fuzz_level) = next4();
        (p.ff_on, p.ff_vol, p.ff_fuzz, p.ff_bias) = next4();
        (p.phaser_on, p.phaser_rate, p.phaser_depth, p.phaser_fb) = next4();
        (p.flanger_on, p.flanger_man, p.flanger_rate, p.flanger_res) = next4();
        (p.chorus_on, p.chorus_rate, p.chorus_depth, p.chorus_mix) = next4();
        (p.trem_on, p.trem_rate, p.trem_depth, p.trem_wave) = next4();
        (p.delay_on, p.delay_time, p.delay_fb, p.delay_mix) = next4();
        (p.surfy_on, p.surfy_dwell, p.surfy_tone, p.surfy_mix) = next4();
        (p.reverb_on, p.reverb_decay, p.reverb_tone, p.reverb_mix) = next4();
        if ver == "V3" {
            (p.pitch_on, p.pitch_shift, p.pitch_tone, p.pitch_mix) = next4();
        }
        s.pedals = p;
        Some(Self {
            name: parts[1].to_string(),
            settings: s,
        })
    }

    pub fn load_all() -> Vec<Self> {
        let Ok(text) = std::fs::read_to_string(Self::config_path()) else {
            return Vec::new();
        };
        text.lines().filter_map(Self::parse_line).collect()
    }

    pub fn save_all(list: &[Self]) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut buf = String::new();
        for item in list {
            buf.push_str(&item.serialize_line());
            buf.push('\n');
        }
        let _ = std::fs::write(path, buf);
    }
}

pub const AMP_PRESETS: [AmpPreset; 200] = [
    // CLEAN (8)
    AmpPreset { category: "CLEAN", name: "01 SULTANS GLASS CLEAN", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.48, mid: 0.40, treble: 0.72, presence: 0.64, master: 0.92, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "02 UNDER THE BRIDGE CLEAN", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.28, bass: 0.54, mid: 0.58, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: true, chorus_mix: 0.16, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "03 LITTLE WING BELL", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab2x12Twin, gain: 0.30, bass: 0.58, mid: 0.46, treble: 0.66, presence: 0.58, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.24, chorus_on: true, chorus_mix: 0.18, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "04 REDBONE FUNK STRAT", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.24, bass: 0.40, mid: 0.66, treble: 0.74, presence: 0.68, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.08, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "05 WICKED GAME TWANG", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.48, mid: 0.44, treble: 0.74, presence: 0.66, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.48, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "CLEAN", name: "06 YELLOW JANGLE CHIME", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.32, bass: 0.46, mid: 0.56, treble: 0.74, presence: 0.68, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "07 GRAVITY NEO-SOUL", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.28, bass: 0.64, mid: 0.52, treble: 0.48, presence: 0.38, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "08 THIS CHARMING JANGLE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.28, bass: 0.40, mid: 0.62, treble: 0.78, presence: 0.72, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: true, chorus_mix: 0.22, delay_on: false, delay_mix: 0.0 },

    // CHORUS & DREAM (7)
    AmpPreset { category: "CHORUS", name: "09 COME AS YOU ARE CHORUS", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.56, mid: 0.50, treble: 0.60, presence: 0.52, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: true, chorus_mix: 0.58, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "10 PURPLE RAIN SHIMMER", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.50, mid: 0.54, treble: 0.68, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.44, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "CHORUS", name: "11 JUST LIKE HEAVEN CHORUS", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.28, bass: 0.44, mid: 0.58, treble: 0.72, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.48, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "12 EVERY BREATH CHORUS", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.18, bass: 0.46, mid: 0.56, treble: 0.64, presence: 0.56, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.20, chorus_on: true, chorus_mix: 0.38, delay_on: true, delay_mix: 0.16 },
    AmpPreset { category: "CHORUS", name: "13 SPACE SONG DREAM WASH", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.20, bass: 0.48, mid: 0.44, treble: 0.62, presence: 0.58, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.56, chorus_on: true, chorus_mix: 0.42, delay_on: true, delay_mix: 0.32 },
    AmpPreset { category: "CHORUS", name: "14 CHERRY-COLOURED DREAM", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Alnico, gain: 0.22, bass: 0.42, mid: 0.48, treble: 0.74, presence: 0.70, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.62, chorus_on: true, chorus_mix: 0.54, delay_on: true, delay_mix: 0.38 },
    AmpPreset { category: "CHORUS", name: "15 CHAMBER TAPE CHORUS", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.32, bass: 0.56, mid: 0.58, treble: 0.42, presence: 0.30, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.30, chorus_on: true, chorus_mix: 0.46, delay_on: false, delay_mix: 0.0 },

    // SHOEGAZE (7) — Big Muff / OD into clean/crunch amps + lush, clear high-passed reverb & delay
    AmpPreset { category: "SHOEGAZE", name: "16 ONLY SHALLOW GAZE WALL", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.36, bass: 0.54, mid: 0.60, treble: 0.62, presence: 0.54, master: 0.86, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.42, chorus_on: true, chorus_mix: 0.28, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "SHOEGAZE", name: "17 ALISON SLOWDIVE WASH", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Alnico, gain: 0.24, bass: 0.48, mid: 0.52, treble: 0.66, presence: 0.60, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.48, chorus_on: true, chorus_mix: 0.42, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "SHOEGAZE", name: "18 WHEN YOU SLEEP GLIDE", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Vintage, gain: 0.34, bass: 0.54, mid: 0.64, treble: 0.60, presence: 0.50, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.26, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "SHOEGAZE", name: "19 LEAVE THEM ALL BEHIND", amp: AmpModel::VoxChime, cab: CabModel::Cab4x12Greenback, gain: 0.48, bass: 0.50, mid: 0.64, treble: 0.68, presence: 0.60, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.30, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "SHOEGAZE", name: "20 SOUVLAKI SPACE STATION", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.50, mid: 0.48, treble: 0.64, presence: 0.56, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.46, chorus_on: true, chorus_mix: 0.36, delay_on: true, delay_mix: 0.32 },
    AmpPreset { category: "SHOEGAZE", name: "21 BE QUIET & DRIVE GAZE", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.64, bass: 0.62, mid: 0.58, treble: 0.60, presence: 0.52, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: true, chorus_mix: 0.22, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "SHOEGAZE", name: "22 LOVELESS REVERSE HAZE", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Greenback, gain: 0.38, bass: 0.58, mid: 0.62, treble: 0.56, presence: 0.48, master: 0.84, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.44, chorus_on: true, chorus_mix: 0.30, delay_on: true, delay_mix: 0.26 },

    // CRUNCH & INDIE (7)
    AmpPreset { category: "CRUNCH", name: "23 BACK IN BLACK CRUNCH", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.46, bass: 0.52, mid: 0.72, treble: 0.62, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "24 PRIDE & JOY BLUES", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab2x12Twin, gain: 0.44, bass: 0.54, mid: 0.70, treble: 0.58, presence: 0.50, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "25 LAST NITE GARAGE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.44, bass: 0.44, mid: 0.68, treble: 0.64, presence: 0.56, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "26 WHERE IS MY MIND CRUNCH", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.34, bass: 0.48, mid: 0.62, treble: 0.66, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.30, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "27 MISIRLOU SURF DRIP", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.44, bass: 0.46, mid: 0.46, treble: 0.76, presence: 0.68, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.46, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "28 NEVER MEANT SPARKLE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.38, bass: 0.44, mid: 0.60, treble: 0.72, presence: 0.64, master: 0.88, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "29 DO I WANNA KNOW CRUNCH", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Vintage, gain: 0.54, bass: 0.64, mid: 0.66, treble: 0.54, presence: 0.46, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // DISTORTION & METAL (9) — Tight, articulate gain staging with zero double-distortion mud
    AmpPreset { category: "DISTORTION", name: "30 TEEN SPIRIT GRUNGE", amp: AmpModel::TwinClean, cab: CabModel::Cab4x12Vintage, gain: 0.36, bass: 0.60, mid: 0.58, treble: 0.62, presence: 0.54, master: 0.86, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.10, chorus_on: true, chorus_mix: 0.18, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "31 MASTER OF PUPPETS CHUG", amp: AmpModel::Peavey5150, cab: CabModel::Cab4x12Scooped, gain: 0.72, bass: 0.62, mid: 0.28, treble: 0.72, presence: 0.68, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.05, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "32 ENTER SANDMAN SCOOP", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Scooped, gain: 0.74, bass: 0.66, mid: 0.34, treble: 0.68, presence: 0.64, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.06, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "33 SWEET CHILD LEAD", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.64, bass: 0.52, mid: 0.74, treble: 0.64, presence: 0.60, master: 0.86, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "DISTORTION", name: "34 EVERLONG WALL", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.62, bass: 0.58, mid: 0.66, treble: 0.64, presence: 0.56, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "35 CHOP SUEY MODERN 5150", amp: AmpModel::Peavey5150, cab: CabModel::Cab4x12Scooped, gain: 0.74, bass: 0.52, mid: 0.62, treble: 0.72, presence: 0.72, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.04, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "36 PARANOID CLASSIC STACK", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.72, bass: 0.58, mid: 0.76, treble: 0.58, presence: 0.52, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "37 SEVEN NATION DRIVE", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Vintage, gain: 0.66, bass: 0.68, mid: 0.68, treble: 0.54, presence: 0.46, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "38 KILLING IN THE NAME", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Vintage, gain: 0.68, bass: 0.58, mid: 0.78, treble: 0.66, presence: 0.62, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.08, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // FUZZ & STONER (5) — Authentic Fuzz-into-Marshall / Silicon Fuzz / Doom rigs
    AmpPreset { category: "FUZZ", name: "39 CHERUB ROCK BIG FUZZ", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Vintage, gain: 0.34, bass: 0.62, mid: 0.48, treble: 0.64, presence: 0.56, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "40 VOODOO CHILD SILICON", amp: AmpModel::FuzzFace, cab: CabModel::Cab4x12Greenback, gain: 0.72, bass: 0.56, mid: 0.66, treble: 0.66, presence: 0.58, master: 0.84, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.16 },
    AmpPreset { category: "FUZZ", name: "41 DOPESMOKER DOOM SLUDGE", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Vintage, gain: 0.48, bass: 0.78, mid: 0.68, treble: 0.44, presence: 0.34, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "42 ELEPHANT PSYCH FUZZ", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.38, bass: 0.54, mid: 0.68, treble: 0.64, presence: 0.56, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: true, chorus_mix: 0.22, delay_on: true, delay_mix: 0.16 },
    AmpPreset { category: "FUZZ", name: "43 NO ONE KNOWS STONER", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Greenback, gain: 0.68, bass: 0.68, mid: 0.80, treble: 0.48, presence: 0.40, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.12, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // ACOUSTIC (4)
    AmpPreset { category: "ACOUSTIC", name: "44 BLACKBIRD FINGERSTYLE", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.20, bass: 0.56, mid: 0.52, treble: 0.58, presence: 0.46, master: 0.95, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "45 WONDERWALL STRUM", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.26, bass: 0.46, mid: 0.44, treble: 0.74, presence: 0.68, master: 0.96, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "46 HOTEL 12-STRING SHIMMER", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.22, bass: 0.48, mid: 0.44, treble: 0.72, presence: 0.66, master: 0.94, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.36, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "47 WISH YOU WERE HERE", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.24, bass: 0.60, mid: 0.54, treble: 0.56, presence: 0.48, master: 0.95, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // BASS (9) — Beatles Violin Bass, Squier Bass VI, Ampeg SVT, Fuzz, Post-Punk & Dub
    AmpPreset { category: "BASS", name: "48 BEATLES VIOLIN BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.34, bass: 0.80, mid: 0.62, treble: 0.24, presence: 0.16, master: 0.94, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "49 SQUIER BASS VI CHIME", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.62, mid: 0.56, treble: 0.72, presence: 0.64, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: true, chorus_mix: 0.46, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "50 BASS VI SPAGHETTI TWANG", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.32, bass: 0.60, mid: 0.48, treble: 0.74, presence: 0.66, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.46, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "BASS", name: "51 ANOTHER ONE BITES P-BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.36, bass: 0.76, mid: 0.56, treble: 0.32, presence: 0.24, master: 0.94, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "52 HYSTERIA FUZZ BASS", amp: AmpModel::BassTube, cab: CabModel::Cab8x10Bass, gain: 0.32, bass: 0.72, mid: 0.64, treble: 0.58, presence: 0.52, master: 0.76, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "53 AMPEG SVT 8x10 ROCK", amp: AmpModel::BassTube, cab: CabModel::Cab8x10Bass, gain: 0.52, bass: 0.72, mid: 0.64, treble: 0.50, presence: 0.46, master: 0.90, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "54 HIGHER GROUND SLAP HI-FI", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.28, bass: 0.68, mid: 0.34, treble: 0.76, presence: 0.72, master: 0.95, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "55 FEEL GOOD INC DUB BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.42, bass: 0.88, mid: 0.42, treble: 0.26, presence: 0.18, master: 0.96, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "56 JOY POST-PUNK PICK BASS", amp: AmpModel::BritishCrunch, cab: CabModel::Cab8x10Bass, gain: 0.50, bass: 0.64, mid: 0.70, treble: 0.66, presence: 0.60, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: true, chorus_mix: 0.44, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED CLEAN (10 more -> 18 total) ===
    AmpPreset { category: "CLEAN", name: "57 SLOW DANCING STRAT", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.56, mid: 0.48, treble: 0.66, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "58 CHIC NILE FUNK", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.18, bass: 0.38, mid: 0.62, treble: 0.78, presence: 0.72, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "59 KHURANG BIN THAI SURF", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.52, mid: 0.54, treble: 0.68, presence: 0.60, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.42, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "60 MAC DEMARCO JIZZ JAZZ", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.26, bass: 0.46, mid: 0.58, treble: 0.64, presence: 0.54, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.42, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "61 CUMBIA CHICHA PERUANA", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.44, mid: 0.64, treble: 0.76, presence: 0.68, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.34, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.24 },
    AmpPreset { category: "CLEAN", name: "62 SLEEPWALK LAP STEEL", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.28, bass: 0.58, mid: 0.52, treble: 0.56, presence: 0.44, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.40, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "63 POLYPHIA MATH CLEAN", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.20, bass: 0.42, mid: 0.60, treble: 0.76, presence: 0.70, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.16, chorus_on: true, chorus_mix: 0.18, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "64 RADIOHEAD NO SURPRISES", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.24, bass: 0.48, mid: 0.56, treble: 0.72, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "65 STROKES SOMEDAY CLEAN", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.30, bass: 0.44, mid: 0.66, treble: 0.68, presence: 0.60, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "66 JEFF BUCKLEY HALLELUJAH", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.50, mid: 0.52, treble: 0.70, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.48, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED CHORUS & DREAM (9 more -> 16 total) ===
    AmpPreset { category: "CHORUS", name: "67 A FOREST POST-PUNK", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.48, mid: 0.56, treble: 0.68, presence: 0.60, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: true, chorus_mix: 0.46, delay_on: true, delay_mix: 0.24 },
    AmpPreset { category: "CHORUS", name: "68 DREAMS FLEETWOOD SHIMMER", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.54, mid: 0.54, treble: 0.66, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.30, chorus_on: true, chorus_mix: 0.34, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "69 NEW ORDER AGE OF CONSENT", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.30, bass: 0.44, mid: 0.62, treble: 0.74, presence: 0.66, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.48, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "CHORUS", name: "70 CIGARETTES AFTER SEX", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.52, mid: 0.46, treble: 0.62, presence: 0.54, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.54, chorus_on: true, chorus_mix: 0.32, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "CHORUS", name: "71 MEN I TRUST LAUREN", amp: AmpModel::JazzChorus, cab: CabModel::Cab1x12Open, gain: 0.20, bass: 0.60, mid: 0.54, treble: 0.44, presence: 0.34, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: true, chorus_mix: 0.36, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "72 CLAIRO BEDROOM CHORUS", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.28, bass: 0.56, mid: 0.58, treble: 0.46, presence: 0.34, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.40, delay_on: true, delay_mix: 0.16 },
    AmpPreset { category: "CHORUS", name: "73 SODA STEREO PERSIANA", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.46, mid: 0.56, treble: 0.72, presence: 0.66, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.36, chorus_on: true, chorus_mix: 0.50, delay_on: true, delay_mix: 0.26 },
    AmpPreset { category: "CHORUS", name: "74 CAIFANES AFUERA CHORUS", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.34, bass: 0.50, mid: 0.62, treble: 0.70, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: true, chorus_mix: 0.44, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "CHORUS", name: "75 TWIN PEAKS BARITONE", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.62, mid: 0.50, treble: 0.64, presence: 0.54, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.46, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED SHOEGAZE (9 more -> 16 total) ===
    AmpPreset { category: "SHOEGAZE", name: "76 SOMETIMES MBV WALL", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Vintage, gain: 0.36, bass: 0.62, mid: 0.60, treble: 0.52, presence: 0.42, master: 0.84, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.46, chorus_on: true, chorus_mix: 0.24, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "SHOEGAZE", name: "77 SUGAR FOR THE PILL", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.50, mid: 0.52, treble: 0.68, presence: 0.62, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.50, chorus_on: true, chorus_mix: 0.38, delay_on: true, delay_mix: 0.32 },
    AmpPreset { category: "SHOEGAZE", name: "78 VAPOUR TRAIL RIDE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.38, bass: 0.48, mid: 0.64, treble: 0.70, presence: 0.62, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.40, chorus_on: true, chorus_mix: 0.34, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "SHOEGAZE", name: "79 LUSH SWEETNESS GAZE", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Alnico, gain: 0.30, bass: 0.46, mid: 0.56, treble: 0.72, presence: 0.66, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.46, chorus_on: true, chorus_mix: 0.42, delay_on: true, delay_mix: 0.28 },
    AmpPreset { category: "SHOEGAZE", name: "80 WHIRR SWAY WALL", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Vintage, gain: 0.38, bass: 0.60, mid: 0.56, treble: 0.58, presence: 0.48, master: 0.84, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.44, chorus_on: true, chorus_mix: 0.28, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "SHOEGAZE", name: "81 NOTHING BENT NAIL GAZE", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.60, bass: 0.60, mid: 0.58, treble: 0.62, presence: 0.54, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.36, chorus_on: true, chorus_mix: 0.26, delay_on: true, delay_mix: 0.18 },
    AmpPreset { category: "SHOEGAZE", name: "82 DIIV DOUSED JANGLE", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.32, bass: 0.44, mid: 0.60, treble: 0.74, presence: 0.66, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.36, delay_on: true, delay_mix: 0.24 },
    AmpPreset { category: "SHOEGAZE", name: "83 DEFTONES SEXTAPE WASH", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.54, mid: 0.48, treble: 0.64, presence: 0.58, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.52, chorus_on: true, chorus_mix: 0.40, delay_on: true, delay_mix: 0.32 },
    AmpPreset { category: "SHOEGAZE", name: "84 TITLE FIGHT CEILING", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.44, bass: 0.56, mid: 0.64, treble: 0.62, presence: 0.54, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.34, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED CRUNCH & INDIE (10 more -> 17 total) ===
    AmpPreset { category: "CRUNCH", name: "85 FLUORESCENT ADOLESCENT", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.42, bass: 0.48, mid: 0.66, treble: 0.66, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "86 REPTILIA STROKES CRUNCH", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.46, bass: 0.46, mid: 0.70, treble: 0.66, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "87 CREEP RADIOHEAD CRUNCH", amp: AmpModel::VoxChime, cab: CabModel::Cab4x12Vintage, gain: 0.48, bass: 0.54, mid: 0.68, treble: 0.64, presence: 0.56, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "88 PARANOID ANDROID BITE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.46, bass: 0.48, mid: 0.72, treble: 0.68, presence: 0.60, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "89 WHOLE LOTTA LOVE PLEXI", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab4x12Greenback, gain: 0.44, bass: 0.54, mid: 0.70, treble: 0.62, presence: 0.54, master: 0.76, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.16 },
    AmpPreset { category: "CRUNCH", name: "90 SULTANS CRUNCH LEAD", amp: AmpModel::BritishCrunch, cab: CabModel::Cab2x12Twin, gain: 0.48, bass: 0.50, mid: 0.64, treble: 0.68, presence: 0.60, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "91 SMOKE ON THE WATER", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.54, bass: 0.58, mid: 0.76, treble: 0.60, presence: 0.54, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "92 SAY IT AIN'T SO WEEZER", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Vintage, gain: 0.42, bass: 0.58, mid: 0.62, treble: 0.62, presence: 0.54, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "93 SURFIN USA VENTURES", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.36, bass: 0.48, mid: 0.46, treble: 0.78, presence: 0.70, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.50, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "94 ENANITOS VERDES LAMENTO", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.52, bass: 0.52, mid: 0.70, treble: 0.64, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.24, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED DISTORTION & METAL (10 more -> 19 total) ===
    AmpPreset { category: "DISTORTION", name: "95 SMELLS LIKE BLEACH RAT", amp: AmpModel::TwinClean, cab: CabModel::Cab4x12Vintage, gain: 0.38, bass: 0.60, mid: 0.62, treble: 0.60, presence: 0.52, master: 0.86, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.08, chorus_on: true, chorus_mix: 0.18, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "96 TERRITORIAL PISSINGS", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Vintage, gain: 0.44, bass: 0.56, mid: 0.66, treble: 0.68, presence: 0.60, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "97 CRAZY TRAIN 80S LEAD", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.68, bass: 0.52, mid: 0.74, treble: 0.70, presence: 0.66, master: 0.84, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.22, chorus_on: true, chorus_mix: 0.22, delay_on: true, delay_mix: 0.18 },
    AmpPreset { category: "DISTORTION", name: "98 WALK PANTERA SCOOP", amp: AmpModel::Peavey5150, cab: CabModel::Cab4x12Scooped, gain: 0.78, bass: 0.64, mid: 0.22, treble: 0.76, presence: 0.74, master: 0.82, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "99 BLIND KORN 7-STRING", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Scooped, gain: 0.76, bass: 0.74, mid: 0.26, treble: 0.68, presence: 0.66, master: 0.82, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "100 MY OWN SUMMER DEFTONES", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.70, bass: 0.64, mid: 0.62, treble: 0.66, presence: 0.60, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.12, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "101 IRON MAN SABBATH", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Greenback, gain: 0.54, bass: 0.66, mid: 0.76, treble: 0.54, presence: 0.46, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "102 AMERICAN IDIOT PUNK", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Vintage, gain: 0.52, bass: 0.54, mid: 0.72, treble: 0.68, presence: 0.62, master: 0.84, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.06, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "103 PLUG IN BABY MUSE", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Vintage, gain: 0.40, bass: 0.58, mid: 0.68, treble: 0.64, presence: 0.58, master: 0.78, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "104 R U MINE HEAVY RIFF", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Greenback, gain: 0.56, bass: 0.66, mid: 0.72, treble: 0.56, presence: 0.48, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED FUZZ & STONER (6 more -> 11 total) ===
    AmpPreset { category: "FUZZ", name: "105 TODAY SIAMESE MUFF", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Vintage, gain: 0.34, bass: 0.60, mid: 0.52, treble: 0.64, presence: 0.56, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "106 FEELS LIKE WE ONLY GO", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.36, bass: 0.56, mid: 0.66, treble: 0.64, presence: 0.56, master: 0.84, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: true, chorus_mix: 0.24, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "FUZZ", name: "107 PURPLE HAZE OCTAVE FUZZ", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.40, bass: 0.56, mid: 0.70, treble: 0.68, presence: 0.62, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "108 FUNERALOPOLIS WIZARD", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Vintage, gain: 0.46, bass: 0.80, mid: 0.66, treble: 0.42, presence: 0.32, master: 0.82, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "109 SABOTAGE FUZZ RIFF", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.38, bass: 0.60, mid: 0.70, treble: 0.62, presence: 0.54, master: 0.76, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "FUZZ", name: "110 BALL & BISCUIT MUFF", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.36, bass: 0.58, mid: 0.66, treble: 0.64, presence: 0.56, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED ACOUSTIC (3 more -> 7 total) ===
    AmpPreset { category: "ACOUSTIC", name: "111 ELLIOTT SMITH DOUBLE", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.22, bass: 0.52, mid: 0.56, treble: 0.62, presence: 0.52, master: 0.94, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: true, chorus_mix: 0.16, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "112 NICK DRAKE PINK MOON", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.18, bass: 0.62, mid: 0.54, treble: 0.44, presence: 0.34, master: 0.94, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "113 MTV UNPLUGGED ACOUSTIC", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.24, bass: 0.56, mid: 0.50, treble: 0.68, presence: 0.60, master: 0.94, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.28, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === EXPANDED BASS (7 more -> 16 total) ===
    AmpPreset { category: "BASS", name: "114 SEVEN NATION SUB BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.30, bass: 0.78, mid: 0.60, treble: 0.46, presence: 0.38, master: 0.76, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "115 COME TOGETHER HOFNER", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.34, bass: 0.82, mid: 0.58, treble: 0.30, presence: 0.22, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "116 ROUNDABOUT RICKENBACKER", amp: AmpModel::BritishCrunch, cab: CabModel::Cab8x10Bass, gain: 0.44, bass: 0.62, mid: 0.72, treble: 0.72, presence: 0.66, master: 0.88, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "117 THE LESS I KNOW BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.36, bass: 0.74, mid: 0.64, treble: 0.52, presence: 0.44, master: 0.90, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "118 MONEY PINK FLOYD BASS", amp: AmpModel::BassTube, cab: CabModel::Cab8x10Bass, gain: 0.34, bass: 0.72, mid: 0.62, treble: 0.54, presence: 0.46, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "119 SCHISM TOOL BASS", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.28, bass: 0.64, mid: 0.68, treble: 0.66, presence: 0.58, master: 0.68, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "120 CUMBIA SONIDERA BABY BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.28, bass: 0.86, mid: 0.54, treble: 0.26, presence: 0.18, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === MK.GEE BARITONE / TASCAM 424 PREAMP ===
    AmpPreset { category: "CHORUS", name: "121 MK.GEE DREAM POLICE", amp: AmpModel::JazzChorus, cab: CabModel::Cab1x12Open, gain: 0.34, bass: 0.62, mid: 0.66, treble: 0.38, presence: 0.28, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.36, chorus_on: true, chorus_mix: 0.44, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "122 MK.GEE ALESIS BARITONE", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.28, bass: 0.60, mid: 0.62, treble: 0.46, presence: 0.34, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.30, chorus_on: true, chorus_mix: 0.34, delay_on: false, delay_mix: 0.0 },

    // === FUNK / NEO-SOUL / PSYCHEDELIC R&B (10) ===
    AmpPreset { category: "CHORUS", name: "123 REDBONE FUNK PHASER", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.68, mid: 0.64, treble: 0.42, presence: 0.30, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.28, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "124 REDBONE SUB BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.32, bass: 0.86, mid: 0.60, treble: 0.32, presence: 0.22, master: 0.90, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "125 MAGGOT BRAIN FUNKADELIC", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.30, bass: 0.60, mid: 0.64, treble: 0.56, presence: 0.48, master: 0.82, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.26 },
    AmpPreset { category: "CLEAN", name: "126 PINK + WHITE FRANK OCEAN", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.20, bass: 0.58, mid: 0.56, treble: 0.54, presence: 0.42, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: true, chorus_mix: 0.28, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "127 BAD HABIT STEVE LACY", amp: AmpModel::JazzChorus, cab: CabModel::Cab1x12Open, gain: 0.26, bass: 0.54, mid: 0.64, treble: 0.56, presence: 0.48, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: true, chorus_mix: 0.32, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "128 DARK RED STEVE LACY", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.36, bass: 0.62, mid: 0.60, treble: 0.48, presence: 0.38, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "129 UNTITLED D'ANGELO SOUL", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.24, bass: 0.66, mid: 0.58, treble: 0.42, presence: 0.32, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.28, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "130 GET LUCKY NILE RODGERS", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.18, bass: 0.38, mid: 0.62, treble: 0.78, presence: 0.74, master: 0.92, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "131 WHEN DOVES CRY PRINCE", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.46, mid: 0.64, treble: 0.72, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "132 LE FREAK CHIC STRAT", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.20, bass: 0.36, mid: 0.66, treble: 0.76, presence: 0.72, master: 0.92, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.12, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === MK.GEE / MODERN INDIE / BEDROOM / DREAM (12) ===
    AmpPreset { category: "CHORUS", name: "133 ARE YOU LOOKING UP MK.GEE", amp: AmpModel::JazzChorus, cab: CabModel::Cab1x12Open, gain: 0.36, bass: 0.64, mid: 0.68, treble: 0.36, presence: 0.26, master: 0.88, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.40, chorus_on: true, chorus_mix: 0.48, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "134 I WANT MK.GEE BARITONE", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.26, bass: 0.62, mid: 0.60, treble: 0.44, presence: 0.32, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: true, chorus_mix: 0.30, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "CHORUS", name: "135 FREAKING OUT MAC DEMARCO", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.24, bass: 0.48, mid: 0.60, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.52, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "136 ODE TO VICEROY DEMARCO", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.30, bass: 0.56, mid: 0.58, treble: 0.50, presence: 0.42, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.56, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "137 KINGSTON FAYE WEBSTER", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.20, bass: 0.60, mid: 0.54, treble: 0.52, presence: 0.42, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.36, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "138 BAGS CLAIRO INDIE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.28, bass: 0.54, mid: 0.60, treble: 0.58, presence: 0.48, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "139 EASY EASY KING KRULE", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.64, mid: 0.52, treble: 0.44, presence: 0.34, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.42, chorus_on: true, chorus_mix: 0.36, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "140 WHITE GLOVES KHRUANGBIN", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.56, mid: 0.58, treble: 0.56, presence: 0.48, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "141 TIME YOU & I KHRUANGBIN", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.54, mid: 0.60, treble: 0.62, presence: 0.54, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "CHORUS", name: "142 LET IT HAPPEN TAME IMPALA", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.32, bass: 0.54, mid: 0.62, treble: 0.58, presence: 0.50, master: 0.88, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.36, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.28 },
    AmpPreset { category: "CHORUS", name: "143 BREATHE DEEPER TAME", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.56, mid: 0.60, treble: 0.56, presence: 0.46, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.32, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "144 HARD TO EXPLAIN STROKES", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.46, bass: 0.48, mid: 0.68, treble: 0.64, presence: 0.58, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === SHOEGAZE / POST-PUNK / DREAMWALL (12) ===
    AmpPreset { category: "SHOEGAZE", name: "145 TO HERE KNOWS WHEN MBV", amp: AmpModel::TwinClean, cab: CabModel::Cab4x12Greenback, gain: 0.34, bass: 0.54, mid: 0.60, treble: 0.64, presence: 0.58, master: 0.78, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.54, chorus_on: true, chorus_mix: 0.42, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "SHOEGAZE", name: "146 WHEN THE SUN HITS SLOWDIVE", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Alnico, gain: 0.32, bass: 0.52, mid: 0.58, treble: 0.66, presence: 0.60, master: 0.82, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.52, chorus_on: true, chorus_mix: 0.46, delay_on: true, delay_mix: 0.34 },
    AmpPreset { category: "SHOEGAZE", name: "147 SUGAR FOR THE PILL SLOWDIVE", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.54, mid: 0.52, treble: 0.62, presence: 0.54, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.54, chorus_on: true, chorus_mix: 0.44, delay_on: true, delay_mix: 0.32 },
    AmpPreset { category: "SHOEGAZE", name: "148 HEAVEN OR LAS VEGAS COCTEAU", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Alnico, gain: 0.22, bass: 0.44, mid: 0.52, treble: 0.74, presence: 0.68, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.56, chorus_on: true, chorus_mix: 0.52, delay_on: true, delay_mix: 0.36 },
    AmpPreset { category: "CHORUS", name: "149 PICTURES OF YOU THE CURE", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.48, mid: 0.58, treble: 0.68, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.46, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "150 LOVESONG THE CURE", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.52, mid: 0.60, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.48, delay_on: true, delay_mix: 0.20 },
    AmpPreset { category: "CRUNCH", name: "151 OBSTACLE 1 INTERPOL", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.38, bass: 0.46, mid: 0.64, treble: 0.74, presence: 0.68, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "152 DISORDER JOY DIVISION", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.34, bass: 0.44, mid: 0.66, treble: 0.72, presence: 0.66, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "SHOEGAZE", name: "153 HEAD IN CEILING TITLE FIGHT", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.44, bass: 0.56, mid: 0.62, treble: 0.58, presence: 0.50, master: 0.80, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.42, chorus_on: true, chorus_mix: 0.38, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "154 TEEN AGE RIOT SONIC YOUTH", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.38, bass: 0.48, mid: 0.66, treble: 0.72, presence: 0.66, master: 0.82, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "155 FEEL THE PAIN DINOSAUR JR", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.46, bass: 0.58, mid: 0.62, treble: 0.64, presence: 0.58, master: 0.76, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "SHOEGAZE", name: "156 MAYONAISE PUMPKINS", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.42, bass: 0.60, mid: 0.58, treble: 0.62, presence: 0.54, master: 0.76, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.34, delay_on: false, delay_mix: 0.0 },

    // === ROCK EN ESPANOL / LATINOAMERICA (12) ===
    AmpPreset { category: "CRUNCH", name: "157 DE MUSICA LIGERA SODA", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.56, bass: 0.56, mid: 0.66, treble: 0.64, presence: 0.58, master: 0.84, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "158 PERSIANA AMERICANA SODA", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.48, mid: 0.58, treble: 0.70, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.30, chorus_on: true, chorus_mix: 0.48, delay_on: true, delay_mix: 0.24 },
    AmpPreset { category: "ACOUSTIC", name: "159 TE PARA TRES CERATI", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.22, bass: 0.58, mid: 0.54, treble: 0.60, presence: 0.50, master: 0.94, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "160 CRIMEN GUSTAVO CERATI", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.36, bass: 0.54, mid: 0.62, treble: 0.64, presence: 0.56, master: 0.88, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "SHOEGAZE", name: "161 PUENTE CERATI SHOEGAZE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.40, bass: 0.52, mid: 0.64, treble: 0.68, presence: 0.62, master: 0.82, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.42, chorus_on: true, chorus_mix: 0.36, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "CRUNCH", name: "162 AFUERA CAIFANES", amp: AmpModel::BritishCrunch, cab: CabModel::Cab4x12Greenback, gain: 0.52, bass: 0.54, mid: 0.64, treble: 0.64, presence: 0.56, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.30, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "CHORUS", name: "163 LA CELULA QUE EXPLOTA", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.54, mid: 0.58, treble: 0.66, presence: 0.58, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.42, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "164 SONE ZOE DREAM", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.52, mid: 0.56, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.46, chorus_on: true, chorus_mix: 0.44, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "CLEAN", name: "165 LABIOS ROTOS ZOE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.30, bass: 0.54, mid: 0.60, treble: 0.62, presence: 0.54, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.32, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.22 },
    AmpPreset { category: "CLEAN", name: "166 DULCE SOLEDAD ENJAMBRE", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.28, bass: 0.54, mid: 0.58, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.30, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "167 BAILANDO SOLO BUNKERS", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.46, bass: 0.50, mid: 0.66, treble: 0.68, presence: 0.62, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "168 BAJAN SPINETTA", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.42, bass: 0.58, mid: 0.64, treble: 0.58, presence: 0.50, master: 0.88, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === CLASSIC ROCK / BLUES / GRUNGE / ALT-90S (16) ===
    AmpPreset { category: "CLEAN", name: "169 SHINE ON YOU CRAZY FLOYD", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.26, bass: 0.56, mid: 0.58, treble: 0.68, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.42, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.28 },
    AmpPreset { category: "DISTORTION", name: "170 COMFORTABLY NUMB GILMOUR", amp: AmpModel::TwinClean, cab: CabModel::Cab4x12Greenback, gain: 0.32, bass: 0.58, mid: 0.64, treble: 0.62, presence: 0.56, master: 0.78, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.38, chorus_on: true, chorus_mix: 0.26, delay_on: true, delay_mix: 0.30 },
    AmpPreset { category: "CLEAN", name: "171 CASTLES MADE OF SAND HENDRIX", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.30, bass: 0.58, mid: 0.56, treble: 0.64, presence: 0.56, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.24, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "172 BOLD AS LOVE HENDRIX", amp: AmpModel::PlexiLead, cab: CabModel::Cab4x12Greenback, gain: 0.46, bass: 0.58, mid: 0.64, treble: 0.66, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.30, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "173 STAIRWAY TO HEAVEN PAGE", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.44, bass: 0.52, mid: 0.66, treble: 0.66, presence: 0.60, master: 0.88, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.26, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.18 },
    AmpPreset { category: "CLEAN", name: "174 DREAMS FLEETWOOD MAC", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.58, mid: 0.56, treble: 0.58, presence: 0.48, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.22, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "175 LENNY SRV CLEAN", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.28, bass: 0.62, mid: 0.58, treble: 0.60, presence: 0.52, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.28, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "176 NEON JOHN MAYER", amp: AmpModel::TwinClean, cab: CabModel::Cab1x12Open, gain: 0.26, bass: 0.58, mid: 0.60, treble: 0.66, presence: 0.58, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.20, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "177 WEIRD FISHES RADIOHEAD", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.26, bass: 0.48, mid: 0.58, treble: 0.70, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.34, chorus_on: false, chorus_mix: 0.0, delay_on: true, delay_mix: 0.26 },
    AmpPreset { category: "CRUNCH", name: "178 JIGSAW FALLING RADIOHEAD", amp: AmpModel::TweedDeluxe, cab: CabModel::Cab1x12Open, gain: 0.38, bass: 0.52, mid: 0.64, treble: 0.62, presence: 0.54, master: 0.88, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "179 GRACE JEFF BUCKLEY", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.30, bass: 0.52, mid: 0.60, treble: 0.68, presence: 0.62, master: 0.90, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.44, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "180 HALLELUJAH BUCKLEY CLEAN", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.22, bass: 0.56, mid: 0.54, treble: 0.64, presence: 0.56, master: 0.92, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.48, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CRUNCH", name: "181 1979 SMASHING PUMPKINS", amp: AmpModel::VoxChime, cab: CabModel::Cab2x12Alnico, gain: 0.36, bass: 0.52, mid: 0.64, treble: 0.66, presence: 0.58, master: 0.86, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.18, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "182 HEART-SHAPED BOX NIRVANA", amp: AmpModel::TwinClean, cab: CabModel::Cab4x12Greenback, gain: 0.32, bass: 0.58, mid: 0.62, treble: 0.66, presence: 0.58, master: 0.82, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: true, chorus_mix: 0.38, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "183 BLACK HOLE SUN SOUNDGARDEN", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.56, bass: 0.62, mid: 0.58, treble: 0.60, presence: 0.52, master: 0.82, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.28, chorus_on: true, chorus_mix: 0.36, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "184 ROOSTER ALICE IN CHAINS", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.58, bass: 0.64, mid: 0.62, treble: 0.56, presence: 0.48, master: 0.82, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.26, chorus_on: true, chorus_mix: 0.30, delay_on: false, delay_mix: 0.0 },

    // === DROP-TUNED HEAVY / METAL / MATH ROCK (8) ===
    AmpPreset { category: "DISTORTION", name: "185 BE QUIET & DRIVE DEFTONES", amp: AmpModel::Peavey5150, cab: CabModel::Cab4x12Vintage, gain: 0.66, bass: 0.62, mid: 0.56, treble: 0.64, presence: 0.58, master: 0.78, reverb_on: true, reverb_type: ReverbType::Hall, reverb_mix: 0.30, chorus_on: true, chorus_mix: 0.26, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CHORUS", name: "186 DIGITAL BATH DEFTONES", amp: AmpModel::JazzChorus, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.56, mid: 0.54, treble: 0.64, presence: 0.56, master: 0.88, reverb_on: true, reverb_type: ReverbType::Cavern, reverb_mix: 0.46, chorus_on: true, chorus_mix: 0.38, delay_on: true, delay_mix: 0.28 },
    AmpPreset { category: "DISTORTION", name: "187 TOXICITY SOAD DROP C", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.68, bass: 0.60, mid: 0.62, treble: 0.66, presence: 0.60, master: 0.78, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "188 DUALITY SLIPKNOT DROP B", amp: AmpModel::Peavey5150, cab: CabModel::Cab4x12Vintage, gain: 0.72, bass: 0.58, mid: 0.64, treble: 0.68, presence: 0.62, master: 0.76, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "189 BLIND KORN 7-STRING A", amp: AmpModel::RectoHighGain, cab: CabModel::Cab4x12Vintage, gain: 0.62, bass: 0.72, mid: 0.42, treble: 0.68, presence: 0.62, master: 0.74, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "DISTORTION", name: "190 GO WITH THE FLOW QOTSA", amp: AmpModel::OrangeDoom, cab: CabModel::Cab4x12Greenback, gain: 0.54, bass: 0.64, mid: 0.72, treble: 0.52, presence: 0.44, master: 0.78, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.14, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "ACOUSTIC", name: "191 PLAYING GOD POLYPHIA", amp: AmpModel::AcousticPreamp, cab: CabModel::AcousticBody, gain: 0.24, bass: 0.48, mid: 0.64, treble: 0.74, presence: 0.68, master: 0.92, reverb_on: true, reverb_type: ReverbType::Plate, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "CLEAN", name: "192 HONESTLY AMERICAN FOOTBALL", amp: AmpModel::TwinClean, cab: CabModel::Cab2x12Twin, gain: 0.24, bass: 0.50, mid: 0.60, treble: 0.68, presence: 0.60, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.22, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },

    // === ICONIC BASS TONES (8) ===
    AmpPreset { category: "BASS", name: "193 TEEN TOWN JACO FRETLESS", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.26, bass: 0.64, mid: 0.76, treble: 0.56, presence: 0.48, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.12, chorus_on: true, chorus_mix: 0.20, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "194 AGE OF CONSENT HOOK BASS", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.30, bass: 0.58, mid: 0.68, treble: 0.72, presence: 0.64, master: 0.90, reverb_on: true, reverb_type: ReverbType::Room, reverb_mix: 0.16, chorus_on: true, chorus_mix: 0.44, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "195 AEROPLANE FLEA SLAP", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.28, bass: 0.70, mid: 0.52, treble: 0.76, presence: 0.70, master: 0.90, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "196 SOMETHING BEATLES BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.30, bass: 0.80, mid: 0.60, treble: 0.34, presence: 0.24, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "197 DARK NECESSITIES FLEA", amp: AmpModel::BassModern, cab: CabModel::Cab8x10Bass, gain: 0.30, bass: 0.72, mid: 0.66, treble: 0.68, presence: 0.60, master: 0.90, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "198 NIB SABBATH GEEZER BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.42, bass: 0.74, mid: 0.66, treble: 0.56, presence: 0.46, master: 0.78, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "199 LONGVIEW GREEN DAY BASS", amp: AmpModel::BassTube, cab: CabModel::Cab8x10Bass, gain: 0.38, bass: 0.68, mid: 0.70, treble: 0.64, presence: 0.56, master: 0.88, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
    AmpPreset { category: "BASS", name: "200 LOS MIRLOS CUMBIA BASS", amp: AmpModel::BassTube, cab: CabModel::Cab1x15Warm, gain: 0.26, bass: 0.88, mid: 0.54, treble: 0.28, presence: 0.20, master: 0.92, reverb_on: false, reverb_type: ReverbType::Room, reverb_mix: 0.0, chorus_on: false, chorus_mix: 0.0, delay_on: false, delay_mix: 0.0 },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_amp_preset_round_trip_preserves_all_14_pedals_and_chain() {
        let mut s = TrackAmpSettings::default();
        s.enabled = true;
        s.amp = AmpModel::OrangeDoom;
        s.cab = CabModel::Cab4x12Greenback;
        s.gain = 0.64;
        s.bass = 0.72;
        s.mid = 0.58;
        s.treble = 0.49;
        s.presence = 0.41;
        s.master = 0.83;

        let mut p = PedalboardSettings::default();
        p.clear_to_empty_custom();
        p.add_pedal(PedalSlot::Pitch);
        p.add_pedal(PedalSlot::SurfyBear);
        p.add_pedal(PedalSlot::Rat);
        p.add_pedal(PedalSlot::Flanger);
        p.add_pedal(PedalSlot::Delay);
        // Move SurfyBear before AmpHead (custom daisy chain!)
        let sb_pos = p.active_slice().iter().position(|&x| x == PedalSlot::SurfyBear).unwrap();
        p.chain.swap(sb_pos, 0);
        p.pitch_shift = 7.0 / 24.0;
        p.pitch_tone = 0.44;
        p.pitch_mix = 1.0;
        p.surfy_dwell = 0.87;
        p.surfy_tone = 0.71;
        p.surfy_mix = 0.63;
        p.rat_dist = 0.59;
        p.rat_filter = 0.37;
        p.rat_vol = 0.74;
        p.flanger_man = 0.52;
        p.flanger_rate = 0.29;
        p.flanger_res = 0.66;
        p.delay_time = 0.48;
        p.delay_fb = 0.81;
        p.delay_mix = 0.54;
        s.pedals = p;

        let orig = CustomAmpPreset {
            name: "MY SURF GAZE TEST".to_string(),
            settings: s,
        };
        let line = orig.serialize_line();
        let parsed = CustomAmpPreset::parse_line(&line).expect("parse_line failed");

        assert_eq!(parsed.name, "MY SURF GAZE TEST");
        assert_eq!(parsed.settings.amp, AmpModel::OrangeDoom);
        assert_eq!(parsed.settings.cab, CabModel::Cab4x12Greenback);
        assert_eq!(parsed.settings.pedals.chain_len, p.chain_len);
        assert_eq!(parsed.settings.pedals.active_slice(), p.active_slice());
        assert!(parsed.settings.pedals.pitch_on);
        assert_eq!(PedalSlot::pitch_semitones(parsed.settings.pedals.pitch_shift), -5);
        assert!(parsed.settings.pedals.surfy_on);
        assert!((parsed.settings.pedals.surfy_dwell - 0.87).abs() < 0.002);
        assert!(parsed.settings.pedals.rat_on);
        assert!((parsed.settings.pedals.rat_filter - 0.37).abs() < 0.002);
        assert!(parsed.settings.pedals.flanger_on);
        assert!((parsed.settings.pedals.flanger_res - 0.66).abs() < 0.002);
        assert!(parsed.settings.pedals.delay_on);
        assert!((parsed.settings.pedals.delay_fb - 0.81).abs() < 0.002);
    }
}

