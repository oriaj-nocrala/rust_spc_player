use crate::dsp::{Voice, AdsrState, GainMode};
use crate::spc::SpcFile;

#[allow(dead_code)]
pub enum AddressingMode {
    Immediate,
    Direct,
    Absolute,
    Indirect,
    IndexedX,
    IndexedY,
}

#[allow(dead_code)]
pub struct Spc700Emulator {
    pub ram: [u8; 0x10000],
    pub dsp_registers: [u8; 128],
    pub voices: [Voice; 8],
    pub echo_buffer: [i16; 8192],
    pub echo_ptr: usize,
    pub echo_feedback: i8,
    pub echo_delay: u8,
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub psw: u8,
    pub sp: u8,
    pub carry: bool,
    pub zero: bool,
    pub negative: bool,
}

#[allow(dead_code)]
impl Spc700Emulator {
    pub fn new() -> Self {
        Self {
            ram: [0; 0x10000],
            dsp_registers: [0; 128],
            voices: [Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new()],
            echo_buffer: [0; 8192],
            echo_ptr: 0,
            echo_feedback: 0,
            echo_delay: 0,
            pc: 0,
            a: 0,
            x: 0,
            y: 0,
            psw: 0,
            sp: 0,
            carry: false,
            zero: false,
            negative: false,
        }
    }
    
    pub fn load_spc(&mut self, spc: &SpcFile) {
        self.ram = spc.ram;
        self.dsp_registers = spc.dsp_registers;
        self.pc = spc.header.pc_register;
        self.a = spc.header.a_register;
        self.x = spc.header.x_register;
        self.y = spc.header.y_register;
        self.psw = spc.header.psw_register;
        self.sp = spc.header.sp_register;
    }

    fn set_flags(&mut self, value: u8) {
        self.zero = value == 0;
        self.negative = (value & 0x80) != 0;
    }
    
    pub fn get_operand(&mut self, addressing_mode: AddressingMode) -> u16 {
        match addressing_mode {
            AddressingMode::Immediate => {
                let operand = self.ram[self.pc as usize];
                self.pc = self.pc.wrapping_add(1);
                operand as u16
            }
            AddressingMode::Direct => {
                let operand = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                operand
            }
            AddressingMode::Absolute => {
                let low_byte = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                let high_byte = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                (high_byte << 8) | low_byte
            }
            AddressingMode::Indirect => {
                let address = self.get_operand(AddressingMode::Absolute);
                let low_byte = self.ram[address as usize] as u16;
                let high_byte = self.ram[(address + 1) as usize] as u16;
                (high_byte << 8) | low_byte
            }
            AddressingMode::IndexedX => {
                let address = self.get_operand(AddressingMode::Absolute);
                address.wrapping_add(self.x as u16)
            }
            AddressingMode::IndexedY => {
                let address = self.get_operand(AddressingMode::Absolute);
                address.wrapping_add(self.y as u16)
            }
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

    pub fn update_dsp_voices(&mut self) {
        let key_on = self.dsp_registers[0x4C];
        let sample_dir = (self.dsp_registers[0x5D] as u16) << 8;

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

            self.voices[i].left_vol = self.dsp_registers[i * 16];
            self.voices[i].right_vol = self.dsp_registers[i * 16 + 1];
            self.voices[i].pitch = u16::from_le_bytes([self.dsp_registers[i * 16 + 2], self.dsp_registers[i * 16 + 3]]);
            self.voices[i].source = self.dsp_registers[i * 16 + 4];
            self.voices[i].adsr1 = self.dsp_registers[i * 16 + 5];
            self.voices[i].adsr2 = self.dsp_registers[i * 16 + 6];
            self.voices[i].gain = self.dsp_registers[i * 16 + 7];

            self.voices[i].gain_mode = match (self.voices[i].gain >> 5) & 3 {
                0 => GainMode::Linear,
                1 => GainMode::Bent,
                2 => GainMode::Direct,
                _ => unreachable!(),
            };
            self.voices[i].env = self.dsp_registers[i * 16 + 8];
            self.voices[i].out = self.dsp_registers[i * 16 + 9];
        }

        self.echo_feedback = self.dsp_registers[0x7C] as i8;
        let new_echo_delay = self.dsp_registers[0x7D];
        if self.echo_delay != new_echo_delay {
            self.echo_delay = new_echo_delay;
            self.echo_ptr = 0;
        }
    }

    pub fn execute_cycle(&mut self) {
        let opcode = self.ram[self.pc as usize];
        self.pc = self.pc.wrapping_add(1);

        match opcode {
            0x00 => { /* NOP */ }
            0x8F => { // MOV A, #imm
                let operand = self.get_operand(AddressingMode::Immediate);
                self.a = operand as u8;
            }
            0xCD => { // MOV X, #imm
                let operand = self.get_operand(AddressingMode::Immediate);
                self.x = operand as u8;
            }
            0x8D => { // MOV Y, #imm
                let operand = self.get_operand(AddressingMode::Immediate);
                self.y = operand as u8;
            }
            _ => { /* Instrucción no implementada */ }
        }
    }
}
