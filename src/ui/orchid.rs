use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrchidBase {
    Dim,
    Min,
    Maj,
    Sus,
}

impl OrchidBase {
    pub const ALL: [OrchidBase; 4] = [
        OrchidBase::Dim,
        OrchidBase::Min,
        OrchidBase::Maj,
        OrchidBase::Sus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrchidBase::Dim => "DIM",
            OrchidBase::Min => "MIN",
            OrchidBase::Maj => "MAJ",
            OrchidBase::Sus => "SUS",
        }
    }

    pub fn key_hint(self) -> &'static str {
        match self {
            OrchidBase::Dim => "1",
            OrchidBase::Min => "2",
            OrchidBase::Maj => "3",
            OrchidBase::Sus => "4",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrchidMode {
    Chord,
    Strum,
    Slop,
    Arp,
    Harp,
    Pattern,
}

impl OrchidMode {
    pub const ALL: [OrchidMode; 6] = [
        OrchidMode::Chord,
        OrchidMode::Strum,
        OrchidMode::Slop,
        OrchidMode::Arp,
        OrchidMode::Harp,
        OrchidMode::Pattern,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrchidMode::Chord => "CHORD",
            OrchidMode::Strum => "STRUM",
            OrchidMode::Slop => "SLOP",
            OrchidMode::Arp => "ARP",
            OrchidMode::Harp => "HARP",
            OrchidMode::Pattern => "PAT",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrchidArpDir {
    Up,
    Down,
    UpDown,
    Random,
}

impl OrchidArpDir {
    pub const ALL: [OrchidArpDir; 4] = [
        OrchidArpDir::Up,
        OrchidArpDir::Down,
        OrchidArpDir::UpDown,
        OrchidArpDir::Random,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrchidArpDir::Up => "UP",
            OrchidArpDir::Down => "DN",
            OrchidArpDir::UpDown => "U/D",
            OrchidArpDir::Random => "RND",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&d| d == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrchidDiv {
    Quarter,
    Eighth,
    Sixteenth,
    Triplet,
}

impl OrchidDiv {
    pub const ALL: [OrchidDiv; 4] = [
        OrchidDiv::Quarter,
        OrchidDiv::Eighth,
        OrchidDiv::Sixteenth,
        OrchidDiv::Triplet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrchidDiv::Quarter => "1/4",
            OrchidDiv::Eighth => "1/8",
            OrchidDiv::Sixteenth => "1/16",
            OrchidDiv::Triplet => "1/8T",
        }
    }

    pub fn beats(self) -> f32 {
        match self {
            OrchidDiv::Quarter => 1.0,
            OrchidDiv::Eighth => 0.5,
            OrchidDiv::Sixteenth => 0.25,
            OrchidDiv::Triplet => 1.0 / 3.0,
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&d| d == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OrchidPattern {
    Pulse,
    Synco,
    House,
    Stab,
}

impl OrchidPattern {
    pub const ALL: [OrchidPattern; 4] = [
        OrchidPattern::Pulse,
        OrchidPattern::Synco,
        OrchidPattern::House,
        OrchidPattern::Stab,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrchidPattern::Pulse => "PULSE",
            OrchidPattern::Synco => "SYNCO",
            OrchidPattern::House => "HOUSE",
            OrchidPattern::Stab => "STAB",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// 16-step (16th note) gate pattern: true = hit chord, false = rest
    pub fn steps(self) -> [bool; 16] {
        match self {
            OrchidPattern::Pulse => [
                true, false, true, false, true, false, true, false,
                true, false, true, false, true, false, true, false,
            ],
            OrchidPattern::Synco => [
                true, false, false, true, false, false, true, false,
                false, true, false, false, true, false, true, false,
            ],
            OrchidPattern::House => [
                true, false, false, true, false, false, true, false,
                false, false, true, false, true, false, false, false,
            ],
            OrchidPattern::Stab => [
                true, false, false, false, false, false, true, false,
                false, true, false, false, false, false, true, false,
            ],
        }
    }
}

pub const VOICING_NAMES: [&str; 9] = [
    "CLOSE",
    "INV 1",
    "INV 2",
    "DROP 2",
    "OPEN",
    "SHELL",
    "LOW",
    "HIGH",
    "WIDE",
];

pub struct OrchidState {
    pub enabled: bool,
    // Latched (clicked) chord type & extensions (None = free note-by-note play!)
    pub base_locked: Option<OrchidBase>,
    pub ext_6_locked: bool,
    pub ext_m7_locked: bool,
    pub ext_maj7_locked: bool,
    pub ext_9_locked: bool,
    // Live-held keyboard overrides (active while held)
    pub base_held: Option<OrchidBase>,
    pub ext_6_held: bool,
    pub ext_m7_held: bool,
    pub ext_maj7_held: bool,
    pub ext_9_held: bool,

    pub voicing: u8, // 0..=8
    pub mode: OrchidMode,
    pub amount: f32, // 0.0..=1.0 (strum speed / slop humanize / harp speed)
    pub arp_dir: OrchidArpDir,
    pub div: OrchidDiv,
    pub pattern: OrchidPattern,
    pub bass_on: bool,
    pub hold: bool,
    pub prev_shift_down: bool,

    // Runtime playback state
    pub active_root: Option<i32>,
    pub last_chord_sig: (i32, u8, u8, u8, bool),
    pub sounding_notes: Vec<i32>,
    pub bass_note: Option<i32>,
    pub pending_on: Vec<(Instant, i32)>,
    pub arp_step: usize,
    pub arp_next_at: Option<Instant>,
    pub arp_last_note: Option<i32>,
    pub pat_step: usize,
    pub pat_next_at: Option<Instant>,
    pub pat_gate_off_at: Option<Instant>,
    pub rng_state: u32,
}

impl Default for OrchidState {
    fn default() -> Self {
        Self {
            enabled: false,
            base_locked: None,
            ext_6_locked: false,
            ext_m7_locked: false,
            ext_maj7_locked: false,
            ext_9_locked: false,
            base_held: None,
            ext_6_held: false,
            ext_m7_held: false,
            ext_maj7_held: false,
            ext_9_held: false,
            voicing: 0,
            mode: OrchidMode::Chord,
            amount: 0.35,
            arp_dir: OrchidArpDir::Up,
            div: OrchidDiv::Eighth,
            pattern: OrchidPattern::Synco,
            bass_on: true,
            hold: false,
            prev_shift_down: false,
            active_root: None,
            last_chord_sig: (-1, 0, 0, 0, false),
            sounding_notes: Vec::with_capacity(12),
            bass_note: None,
            pending_on: Vec::with_capacity(16),
            arp_step: 0,
            arp_next_at: None,
            arp_last_note: None,
            pat_step: 0,
            pat_next_at: None,
            pat_gate_off_at: None,
            rng_state: 0x5EED_F1AA,
        }
    }
}

impl OrchidState {
    pub fn effective_base(&self) -> Option<OrchidBase> {
        self.base_held.or(self.base_locked)
    }

    pub fn effective_base_or_maj(&self) -> OrchidBase {
        self.effective_base().unwrap_or(OrchidBase::Maj)
    }

    pub fn has_chord_active(&self) -> bool {
        self.effective_base().is_some() || self.ext_mask() != 0
    }

    pub fn effective_exts(&self) -> (bool, bool, bool, bool) {
        (
            self.ext_6_locked || self.ext_6_held,
            self.ext_m7_locked || self.ext_m7_held,
            self.ext_maj7_locked || self.ext_maj7_held,
            self.ext_9_locked || self.ext_9_held,
        )
    }

    pub fn ext_mask(&self) -> u8 {
        let (e6, em7, emaj7, e9) = self.effective_exts();
        (e6 as u8) | ((em7 as u8) << 1) | ((emaj7 as u8) << 2) | ((e9 as u8) << 3)
    }

    pub fn voicing_label(&self) -> &'static str {
        VOICING_NAMES[(self.voicing as usize).min(VOICING_NAMES.len() - 1)]
    }

    pub fn is_animating(&self) -> bool {
        self.enabled
            && (!self.pending_on.is_empty()
                || !self.sounding_notes.is_empty()
                || self.bass_note.is_some()
                || self.active_root.is_some())
    }

    fn next_rand_01(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x & 0x00FF_FFFF) as f32 / 16_777_215.0
    }

    pub fn chord_name(&self, root_midi: i32) -> String {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let root = NAMES[(root_midi.rem_euclid(12)) as usize];
        let base = self.effective_base_or_maj();
        let (e6, em7, emaj7, e9) = self.effective_exts();

        let suffix = match base {
            OrchidBase::Maj => match (e6, em7, emaj7, e9) {
                (false, false, false, false) => "",
                (true, false, false, false) => "6",
                (true, false, false, true) => "6/9",
                (false, true, false, false) => "7",
                (false, true, false, true) => "9",
                (false, false, true, false) => "maj7",
                (false, false, true, true) => "maj9",
                (false, false, false, true) => "add9",
                (false, true, true, _) => "11",
                (true, false, true, _) => "maj13",
                (true, true, _, _) => "13",
            },
            OrchidBase::Min => match (e6, em7, emaj7, e9) {
                (false, false, false, false) => "m",
                (true, false, false, false) => "m6",
                (true, false, false, true) => "m6/9",
                (false, true, false, false) => "m7",
                (false, true, false, true) => "m9",
                (false, false, true, false) => "m(maj7)",
                (false, false, true, true) => "m(maj9)",
                (false, false, false, true) => "m(add9)",
                (false, true, true, _) => "m11",
                (true, true, _, _) => "m13",
                (true, false, true, _) => "m(maj13)",
            },
            OrchidBase::Dim => match (e6, em7, emaj7, e9) {
                (false, false, false, false) => "dim",
                (true, false, false, _) => "dim7",
                (true, true, false, _) => "m7b5(13)",
                (false, true, false, false) => "m7b5",
                (false, true, false, true) => "m9b5",
                (_, _, true, _) => "dim(maj7)",
                (false, false, false, true) => "dim(add9)",
            },
            OrchidBase::Sus => match (e6, em7, emaj7, e9) {
                (false, false, false, false) => "sus4",
                (false, false, false, true) => "sus2",
                (true, false, false, _) => "sus4(6)",
                (false, true, false, false) => "7sus4",
                (false, true, false, true) => "9sus4",
                (false, false, true, _) => "maj7sus4",
                (true, false, true, _) => "maj13sus4",
                (false, true, true, _) => "11sus4",
                (true, true, _, _) => "13sus4",
            },
        };
        format!("{}{}", root, suffix)
    }

    pub fn build_voicing(&self, root_midi: i32) -> Vec<i32> {
        let base = self.effective_base_or_maj();
        let (e6, em7, emaj7, e9) = self.effective_exts();

        let mut ivs: Vec<i32> = match base {
            OrchidBase::Maj => vec![0, 4, 7],
            OrchidBase::Min => vec![0, 3, 7],
            OrchidBase::Dim => vec![0, 3, 6],
            OrchidBase::Sus => {
                if e9 && !em7 && !emaj7 && !e6 {
                    vec![0, 2, 7] // sus2
                } else {
                    vec![0, 5, 7] // sus4
                }
            }
        };

        if e6 {
            ivs.push(9);
        }
        if em7 {
            ivs.push(10);
        }
        if emaj7 {
            ivs.push(11);
        }
        if e9 && !(base == OrchidBase::Sus && !em7 && !emaj7 && !e6) {
            ivs.push(14);
        }
        if em7 && emaj7 {
            // Secret combo: 11th tension
            ivs.push(17);
        }

        let mut notes: Vec<i32> = ivs
            .into_iter()
            .map(|iv| (root_midi + iv).clamp(36, 96))
            .collect();
        notes.sort_unstable();
        notes.dedup();

        // Apply Orchid Voicing Dial (0..=8)
        match self.voicing {
            0 => {} // CLOSE
            1 => {
                // INV 1: move lowest note up an octave
                if notes.len() >= 3 {
                    notes[0] = (notes[0] + 12).min(96);
                }
            }
            2 => {
                // INV 2: move lowest two notes up an octave
                if notes.len() >= 3 {
                    notes[0] = (notes[0] + 12).min(96);
                    notes[1] = (notes[1] + 12).min(96);
                }
            }
            3 => {
                // DROP 2: drop second-highest voice down an octave
                if notes.len() >= 3 {
                    let idx = notes.len() - 2;
                    notes[idx] = (notes[idx] - 12).max(36);
                }
            }
            4 => {
                // OPEN: raise the 3rd (index 1) up an octave
                if notes.len() >= 3 {
                    notes[1] = (notes[1] + 12).min(96);
                }
            }
            5 => {
                // SHELL (Neo-soul / warm): keep root, 3rd, top extension, add octave root or 9th
                if notes.len() >= 4 {
                    notes.remove(2); // drop the 5th for clean neo-soul shell
                } else if notes.len() == 3 {
                    let n1 = (notes[1] + 12).min(96);
                    notes[1] = n1;
                }
            }
            6 => {
                // LOW: warm register down an octave
                for n in &mut notes {
                    *n = (*n - 12).max(36);
                }
            }
            7 => {
                // HIGH: bright shimmer register + octave top
                for n in &mut notes {
                    *n = (*n + 12).min(96);
                }
            }
            _ => {
                // WIDE (8): spread across 2 octaves
                if notes.len() >= 3 {
                    let top = (notes[0] + 12).min(96);
                    notes[1] = (notes[1] + 12).min(96);
                    notes.push(top);
                }
            }
        }

        notes.sort_unstable();
        notes.dedup();
        notes
    }

    pub fn compute_bass_midi(root_midi: i32) -> i32 {
        let mut b = root_midi - 12;
        while b > 52 {
            b -= 12;
        }
        while b < 28 {
            b += 12;
        }
        b
    }

    /// Release all currently sounding Orchid notes and clear scheduled triggers.
    pub fn release_all(&mut self, out_offs: &mut Vec<i32>) {
        self.pending_on.clear();
        for n in self.sounding_notes.drain(..) {
            out_offs.push(n);
        }
        if let Some(b) = self.bass_note.take() {
            out_offs.push(b);
        }
        if let Some(a) = self.arp_last_note.take() {
            if !out_offs.contains(&a) {
                out_offs.push(a);
            }
        }
        self.active_root = None;
        self.arp_next_at = None;
        self.pat_next_at = None;
        self.pat_gate_off_at = None;
        self.last_chord_sig = (-1, 0, 0, 0, false);
    }

    /// Per-frame tick. Returns `(notes_on, notes_off)` to send to `TransportCmd`.
    pub fn update(
        &mut self,
        pressed_root: Option<i32>,
        bpm: f32,
    ) -> (Vec<i32>, Vec<i32>) {
        let mut ons = Vec::new();
        let mut offs = Vec::new();
        let now = Instant::now();

        // Decide effective target root considering HOLD latch
        let target_root = if let Some(r) = pressed_root {
            Some(r)
        } else if self.hold {
            self.active_root
        } else {
            None
        };

        let Some(root) = target_root else {
            if self.active_root.is_some()
                || !self.sounding_notes.is_empty()
                || self.bass_note.is_some()
                || !self.pending_on.is_empty()
            {
                self.release_all(&mut offs);
            }
            return (ons, offs);
        };

        let sig = (
            root,
            self.effective_base_or_maj() as u8,
            self.ext_mask(),
            self.voicing,
            self.bass_on,
        );
        let chord_changed = sig != self.last_chord_sig;

        if chord_changed {
            // Retrigger cleanly when root, chord quality, extensions, voicing, or bass changes
            self.pending_on.clear();
            for n in self.sounding_notes.drain(..) {
                offs.push(n);
            }
            if let Some(b) = self.bass_note.take() {
                offs.push(b);
            }
            if let Some(a) = self.arp_last_note.take() {
                if !offs.contains(&a) {
                    offs.push(a);
                }
            }

            self.active_root = Some(root);
            self.last_chord_sig = sig;
            let notes = self.build_voicing(root);

            if self.bass_on {
                let bm = Self::compute_bass_midi(root);
                self.bass_note = Some(bm);
                ons.push(bm);
            }

            match self.mode {
                OrchidMode::Chord => {
                    for &n in &notes {
                        self.sounding_notes.push(n);
                        ons.push(n);
                    }
                }
                OrchidMode::Strum => {
                    // Spread notes sequentially: 10ms .. 85ms per note
                    let step_ms = 10.0 + self.amount * 75.0;
                    for (idx, &n) in notes.iter().enumerate() {
                        if idx == 0 {
                            self.sounding_notes.push(n);
                            ons.push(n);
                        } else {
                            let delay = Duration::from_secs_f32((idx as f32 * step_ms) / 1000.0);
                            self.pending_on.push((now + delay, n));
                        }
                    }
                }
                OrchidMode::Slop => {
                    // Humanized random micro-timing jitter (0..55ms)
                    let max_ms = 6.0 + self.amount * 50.0;
                    for (idx, &n) in notes.iter().enumerate() {
                        if idx == 0 {
                            self.sounding_notes.push(n);
                            ons.push(n);
                        } else {
                            let jitter = self.next_rand_01() * max_ms;
                            let delay = Duration::from_secs_f32(jitter / 1000.0);
                            self.pending_on.push((now + delay, n));
                        }
                    }
                }
                OrchidMode::Harp => {
                    // 2-octave sweeping harp arpeggio
                    let mut harp_notes = notes.clone();
                    for &n in &notes {
                        let hi = n + 12;
                        if hi <= 104 {
                            harp_notes.push(hi);
                        }
                    }
                    let step_ms = 18.0 + (1.0 - self.amount) * 58.0;
                    for (idx, &n) in harp_notes.iter().enumerate() {
                        if idx == 0 {
                            self.sounding_notes.push(n);
                            ons.push(n);
                        } else {
                            let delay = Duration::from_secs_f32((idx as f32 * step_ms) / 1000.0);
                            self.pending_on.push((now + delay, n));
                        }
                    }
                }
                OrchidMode::Arp => {
                    self.arp_step = 0;
                    self.arp_next_at = Some(now);
                }
                OrchidMode::Pattern => {
                    self.pat_step = 0;
                    self.pat_next_at = Some(now);
                    self.pat_gate_off_at = None;
                }
            }
        }

        // Flush due scheduled note-ons (Strum / Slop / Harp)
        if !self.pending_on.is_empty() {
            let mut remaining = Vec::with_capacity(self.pending_on.len());
            for (at, n) in self.pending_on.drain(..) {
                if now >= at {
                    if !self.sounding_notes.contains(&n) {
                        self.sounding_notes.push(n);
                    }
                    ons.push(n);
                } else {
                    remaining.push((at, n));
                }
            }
            self.pending_on = remaining;
        }

        // BPM-synced Arpeggiator
        if self.mode == OrchidMode::Arp {
            if let Some(next_at) = self.arp_next_at {
                if now >= next_at {
                    let notes = self.build_voicing(root);
                    if !notes.is_empty() {
                        if let Some(prev) = self.arp_last_note.take() {
                            self.sounding_notes.retain(|&x| x != prev);
                            offs.push(prev);
                        }
                        let len = notes.len();
                        let pick_idx = match self.arp_dir {
                            OrchidArpDir::Up => self.arp_step % len,
                            OrchidArpDir::Down => (len - 1) - (self.arp_step % len),
                            OrchidArpDir::UpDown => {
                                if len <= 1 {
                                    0
                                } else {
                                    let cycle = (len - 1) * 2;
                                    let pos = self.arp_step % cycle;
                                    if pos < len { pos } else { cycle - pos }
                                }
                            }
                            OrchidArpDir::Random => {
                                ((self.next_rand_01() * len as f32) as usize).min(len - 1)
                            }
                        };
                        let note = notes[pick_idx];
                        self.arp_last_note = Some(note);
                        self.sounding_notes.push(note);
                        ons.push(note);
                        self.arp_step = self.arp_step.wrapping_add(1);
                    }
                    let sec_per_beat = 60.0 / bpm.clamp(40.0, 260.0);
                    let step_dur = Duration::from_secs_f32((sec_per_beat * self.div.beats()).max(0.04));
                    self.arp_next_at = Some(now + step_dur);
                }
            }
        }

        // BPM-synced Pattern Mode
        if self.mode == OrchidMode::Pattern {
            if let Some(off_at) = self.pat_gate_off_at {
                if now >= off_at {
                    for n in self.sounding_notes.drain(..) {
                        offs.push(n);
                    }
                    self.pat_gate_off_at = None;
                }
            }
            if let Some(next_at) = self.pat_next_at {
                if now >= next_at {
                    let steps = self.pattern.steps();
                    let hit = steps[self.pat_step % 16];
                    let sec_per_16th = (60.0 / bpm.clamp(40.0, 260.0)) * 0.25;
                    if hit {
                        for n in self.sounding_notes.drain(..) {
                            offs.push(n);
                        }
                        let notes = self.build_voicing(root);
                        for &n in &notes {
                            self.sounding_notes.push(n);
                            ons.push(n);
                        }
                        let gate = (0.35 + self.amount * 0.55) * sec_per_16th;
                        self.pat_gate_off_at = Some(now + Duration::from_secs_f32(gate.max(0.03)));
                    }
                    self.pat_step = (self.pat_step + 1) % 16;
                    self.pat_next_at = Some(now + Duration::from_secs_f32(sec_per_16th.max(0.04)));
                }
            }
        }

        (ons, offs)
    }
}
