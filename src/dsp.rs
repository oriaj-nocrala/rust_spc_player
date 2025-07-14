pub enum AdsrState {
    Attack,
    Decay,
    Sustain,
    Release,
}

pub enum GainMode {
    Linear,
    Bent,
    Direct,
}

#[allow(dead_code)]
pub struct Voice {
    pub left_vol: u8,
    pub right_vol: u8,
    pub pitch: u16,
    pub source: u8,
    pub adsr1: u8,
    pub adsr2: u8,
    pub gain: u8,
    pub env: u8,
    pub out: u8,
    pub prev1: i16,
    pub prev2: i16,
    pub adsr_state: AdsrState,
    pub adsr_level: u16,
    pub key_on: bool,
    pub gain_mode: GainMode,
    pub sample_addr: u16,
    pub sample_pos: usize,
    pub decoded_block: [i16; 16],
}

impl Voice {
    pub fn new() -> Self {
        Self {
            left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, 
            prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, 
            gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16]
        }
    }
}
