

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

#[allow(dead_code)]
pub struct Dsp {
    pub voices: [Voice; 8],
    pub echo_buffer: [i16; 8192],
    pub echo_ptr: usize,
    pub echo_feedback: i8,
    pub echo_delay: u8,
}

#[allow(dead_code)]
impl Dsp {
    pub fn new() -> Self {
        Self {
            voices: [Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new()],
            echo_buffer: [0; 8192],
            echo_ptr: 0,
            echo_feedback: 0,
            echo_delay: 0,
        }
    }

    pub fn apply_echo(&mut self, sample: i16) -> i16 {
        let echo_sample = self.echo_buffer[self.echo_ptr];
        let new_sample = sample.saturating_add(echo_sample.saturating_mul(self.echo_feedback as i16) >> 7);
        self.echo_buffer[self.echo_ptr] = new_sample;
        self.echo_ptr = (self.echo_ptr + 1) % (self.echo_delay as usize * 1024);
        new_sample
    }

    pub fn apply_gain(&self, voice_index: usize) -> u16 {
        let voice = &self.voices[voice_index];
        let gain = voice.gain as u16 & 0x1F;

        match voice.gain_mode {
            GainMode::Linear => (voice.adsr_level * gain) >> 5,
            GainMode::Bent => {
                let bent_gain = (gain.wrapping_sub(16)) as i16;
                if bent_gain > 0 {
                    (voice.adsr_level * bent_gain as u16) >> 5
                } else {
                    0
                }
            }
            GainMode::Direct => gain << 6,
        }
    }

    pub fn update_adsr(&mut self, voice_index: usize) {
        let voice = &mut self.voices[voice_index];

        match voice.adsr_state {
            AdsrState::Attack => {
                voice.adsr_level += voice.adsr1 as u16 & 0x0F;
                if voice.adsr_level >= 0x7FF {
                    voice.adsr_level = 0x7FF;
                    voice.adsr_state = AdsrState::Decay;
                }
            }
            AdsrState::Decay => {
                voice.adsr_level -= (voice.adsr_level * ((voice.adsr1 as u16 >> 4) & 0x07)) >> 8;
                if voice.adsr_level <= (voice.adsr2 as u16 & 0xE0) << 3 {
                    voice.adsr_state = AdsrState::Sustain;
                }
            }
            AdsrState::Sustain => {
                voice.adsr_level -= (voice.adsr_level * (voice.adsr2 as u16 & 0x1F)) >> 8;
            }
            AdsrState::Release => {
                voice.adsr_level = 0;
            }
        }
    }

    pub fn decode_brr_block(&mut self, voice_index: usize, brr_block: &[u8]) -> [i16; 16] {
        let mut decoded_samples = [0i16; 16];
        let header = brr_block[0];
        let shift = header >> 4;
        let filter = (header >> 2) & 3;

        for i in 0..8 {
            let sample1 = ((brr_block[i + 1] & 0xF0) as i8) >> 4;
            let sample2 = (((brr_block[i + 1] & 0x0F) << 4) as i8) >> 4;

            decoded_samples[i * 2] = self.decode_sample(voice_index, sample1, shift, filter);
            decoded_samples[i * 2 + 1] = self.decode_sample(voice_index, sample2, shift, filter);
        }

        decoded_samples
    }

    fn decode_sample(&mut self, voice_index: usize, sample: i8, shift: u8, filter: u8) -> i16 {
        let decoded_sample = (sample as i32) << shift;
        let voice = &mut self.voices[voice_index];

        let p1 = voice.prev1 as i32;
        let p2 = voice.prev2 as i32;

        let prediction = match filter {
            0 => 0,
            1 => (p1 * 15) >> 4,
            2 => ((p1 * 61) >> 5) - ((p2 * 15) >> 4),
            3 => ((p1 * 115) >> 6) - ((p2 * 13) >> 4),
            _ => unreachable!(),
        };

        let final_sample = (decoded_sample + prediction).clamp(-32768, 32767) as i16;

        voice.prev2 = voice.prev1;
        voice.prev1 = final_sample;

        final_sample
    }

    pub fn update_dsp_voices(&mut self, dsp_registers: &[u8]) {
        let key_on = dsp_registers[0x4C];
        let sample_dir = (dsp_registers[0x5D] as u16) << 8;

        for i in 0..8 {
            if (key_on >> i) & 1 != 0 {
                if !self.voices[i].key_on {
                    self.voices[i].key_on = true;
                    self.voices[i].adsr_state = AdsrState::Attack;
                    self.voices[i].sample_addr = sample_dir + (self.voices[i].source as u16 * 4);
                    self.voices[i].sample_pos = 0;
                }
            } else {
                self.voices[i].key_on = false;
                self.voices[i].adsr_state = AdsrState::Release;
            }

            self.voices[i].left_vol = dsp_registers[i * 16];
            self.voices[i].right_vol = dsp_registers[i * 16 + 1];
            self.voices[i].pitch = u16::from_le_bytes([dsp_registers[i * 16 + 2], dsp_registers[i * 16 + 3]]);
            self.voices[i].source = dsp_registers[i * 16 + 4];
            self.voices[i].adsr1 = dsp_registers[i * 16 + 5];
            self.voices[i].adsr2 = dsp_registers[i * 16 + 6];
            self.voices[i].gain = dsp_registers[i * 16 + 7];

            self.voices[i].gain_mode = match (self.voices[i].gain >> 5) & 3 {
                0 => GainMode::Linear,
                1 => GainMode::Bent,
                2 => GainMode::Direct,
                _ => unreachable!(),
            };
            self.voices[i].env = dsp_registers[i * 16 + 8];
            self.voices[i].out = dsp_registers[i * 16 + 9];
        }

        self.echo_feedback = dsp_registers[0x7C] as i8;
        let new_echo_delay = dsp_registers[0x7D];
        if self.echo_delay != new_echo_delay {
            self.echo_delay = new_echo_delay;
            self.echo_ptr = 0;
        }
    }
}