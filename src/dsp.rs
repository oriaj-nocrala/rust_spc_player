

// Tabla de interpolación Gaussian de ZXTune
// interleved_gauss [i] = gauss [(i & 1) * 256 + 255 - (i >> 1 & 0xFF)]
static INTERLEVED_GAUSS: [i16; 512] = [
 370,1305, 366,1305, 362,1304, 358,1304, 354,1304, 351,1304, 347,1304, 343,1303,
 339,1303, 336,1303, 332,1302, 328,1302, 325,1301, 321,1300, 318,1300, 314,1299,
 311,1298, 307,1297, 304,1297, 300,1296, 297,1295, 293,1294, 290,1293, 286,1292,
 283,1291, 280,1290, 276,1288, 273,1287, 270,1286, 267,1284, 263,1283, 260,1282,
 257,1280, 254,1279, 251,1277, 248,1275, 245,1274, 242,1272, 239,1270, 236,1269,
 233,1267, 230,1265, 227,1263, 224,1261, 221,1259, 218,1257, 215,1255, 212,1253,
 210,1251, 207,1248, 204,1246, 201,1244, 199,1241, 196,1239, 193,1237, 191,1234,
 188,1232, 186,1229, 183,1227, 180,1224, 178,1221, 175,1219, 173,1216, 171,1213,
 168,1210, 166,1207, 163,1205, 161,1202, 159,1199, 156,1196, 154,1193, 152,1190,
 150,1186, 147,1183, 145,1180, 143,1177, 141,1174, 139,1170, 137,1167, 134,1164,
 132,1160, 130,1157, 128,1153, 126,1150, 124,1146, 122,1143, 120,1139, 118,1136,
 117,1132, 115,1128, 113,1125, 111,1121, 109,1117, 107,1113, 106,1109, 104,1106,
 102,1102, 100,1098,  99,1094,  97,1090,  95,1086,  94,1082,  92,1078,  90,1074,
  89,1070,  87,1066,  86,1061,  84,1057,  83,1053,  81,1049,  80,1045,  78,1040,
  77,1036,  76,1032,  74,1027,  73,1023,  71,1019,  70,1014,  69,1010,  67,1005,
  66,1001,  65, 997,  64, 992,  62, 988,  61, 983,  60, 978,  59, 974,  58, 969,
  56, 965,  55, 960,  54, 955,  53, 951,  52, 946,  51, 941,  50, 937,  49, 932,
  48, 927,  47, 923,  46, 918,  45, 913,  44, 908,  43, 904,  42, 899,  41, 894,
  40, 889,  39, 884,  38, 880,  37, 875,  36, 870,  36, 865,  35, 860,  34, 855,
  33, 851,  32, 846,  32, 841,  31, 836,  30, 831,  29, 826,  29, 821,  28, 816,
  27, 811,  27, 806,  26, 802,  25, 797,  24, 792,  24, 787,  23, 782,  23, 777,
  22, 772,  21, 767,  21, 762,  20, 757,  20, 752,  19, 747,  19, 742,  18, 737,
  17, 732,  17, 728,  16, 723,  16, 718,  15, 713,  15, 708,  15, 703,  14, 698,
  14, 693,  13, 688,  13, 683,  12, 678,  12, 674,  11, 669,  11, 664,  11, 659,
  10, 654,  10, 649,  10, 644,   9, 640,   9, 635,   9, 630,   8, 625,   8, 620,
   8, 615,   7, 611,   7, 606,   7, 601,   6, 596,   6, 592,   6, 587,   6, 582,
   5, 577,   5, 573,   5, 568,   5, 563,   4, 559,   4, 554,   4, 550,   4, 545,
   4, 540,   3, 536,   3, 531,   3, 527,   3, 522,   3, 517,   2, 513,   2, 508,
   2, 504,   2, 499,   2, 495,   2, 491,   2, 486,   1, 482,   1, 477,   1, 473,
   1, 469,   1, 464,   1, 460,   1, 456,   1, 451,   1, 447,   1, 443,   1, 439,
   0, 434,   0, 430,   0, 426,   0, 422,   0, 418,   0, 414,   0, 410,   0, 405,
   0, 401,   0, 397,   0, 393,   0, 389,   0, 385,   0, 381,   0, 378,   0, 374,
];

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum AdsrState {
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
pub enum GainMode {
    Linear,
    Bent,
    Direct,
}

#[allow(dead_code)]
#[derive(Clone)]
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
    pub kon_delay: u8,  // Delay counter para inicialización como ZXTune
    pub gain_mode: GainMode,
    pub sample_addr: u16,
    pub brr_offset: u8,  // Offset dentro del bloque BRR actual (como ZXTune)
    pub sample_pos: usize,
    pub decoded_block: [i32; 24],  // Buffer de 24 samples como ZXTune (2x para simplificar wrap)
    pub brr_samples: [i32; 24],    // ZXTune BRR circular buffer (buf[brr_buf_size*2])
    pub interp_pos: u32,  // Posición de interpolación como ZXTune (0x4000 = decode threshold)
    pub buf_pos: usize,   // Índice base en el buffer
    pub brr_buf_pos: usize, // Current position in BRR circular buffer (ZXTune: buf_pos)
}

impl Voice {
    pub fn new() -> Self {
        Self {
            left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, 
            prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, 
            kon_delay: 0, gain_mode: GainMode::Linear, sample_addr: 0, brr_offset: 1, sample_pos: 0, decoded_block: [0; 24], brr_samples: [0; 24],
            interp_pos: 0, buf_pos: 0, brr_buf_pos: 0
        }
    }
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct Dsp {
    pub voices: [Voice; 8],
    // Echo system basado en ZXTune
    pub echo_buffer: [i16; 65536],  // Buffer completo de echo en RAM
    pub echo_ptr: usize,
    pub echo_start_addr: u16,       // ESA register (0x6D)
    pub echo_delay_length: u8,      // EDL register (0x7D) 
    pub echo_feedback: i8,          // EFB register (0x0D)
    pub echo_volume_left: i8,       // EVOL-L register (0x2C)
    pub echo_volume_right: i8,      // EVOL-R register (0x3C)
    pub echo_enable: u8,            // EON register (0x4D) - qué voces tienen echo
    pub fir_coeffs: [i8; 8],        // FIR filter coefficients (0x0F, 0x1F, 0x2F, 0x3F, 0x4F, 0x5F, 0x6F, 0x7F)
    pub endx_register: u8,           // ENDX register (0x7C) - tracks which voices hit end bit
    pub echo_history: [[i16; 2]; 8], // Historia de 8 samples para FIR filter (L/R)
    pub echo_hist_pos: usize,       // Posición actual en historia
    
    // ADSR counter system como ZXTune
    pub counter: u32,               // Global counter for rate timing
}

#[allow(dead_code)]
impl Dsp {
    pub fn new() -> Self {
        Self {
            voices: [Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new(), Voice::new()],
            echo_buffer: [0; 65536],
            echo_ptr: 0,
            echo_start_addr: 0,
            echo_delay_length: 0,
            echo_feedback: 0,
            echo_volume_left: 0,
            echo_volume_right: 0,
            echo_enable: 0,
            fir_coeffs: [0; 8],
            endx_register: 0,
            echo_history: [[0; 2]; 8],
            echo_hist_pos: 0,
            counter: 0,
        }
    }

    // ZXTune ADSR counter system - exactamente como en la referencia
    const COUNTER_MASK: [u32; 32] = [
        // RATE( rate, div ) -> (rate >= div ? rate / div * 8 - 1 : rate - 1)
        1,      2047,   1535,   // RATE(2,2), RATE(2048,4), RATE(1536,3)
        1023,   1023,   767,    // RATE(1280,5), RATE(1024,4), RATE(768,3)
        639,    511,    511,    // RATE(640,5), RATE(512,4), RATE(512,3)
        383,    341,    255,    // RATE(384,3), RATE(342,3), RATE(256,4)
        255,    191,    171,    // RATE(256,3), RATE(192,3), RATE(171,3)
        127,    127,    127,    // RATE(128,4), RATE(128,3), RATE(128,2)
        95,     84,     63,     // RATE(96,3), RATE(85,3), RATE(64,4)
        63,     63,     47,     // RATE(64,3), RATE(64,2), RATE(48,3)
        38,     31,     31,     // RATE(38,3), RATE(32,4), RATE(32,3)
        31,     23,     22,     // RATE(32,2), RATE(24,3), RATE(23,3)
        15,     15              // RATE(16,4), RATE(16,3)
    ];
    
    // Función para verificar si el contador permite actualizar el envelope
    fn read_counter(&self, rate: u8) -> bool {
        if rate == 0 {
            return false;
        }
        let mask = Self::COUNTER_MASK[(rate & 0x1F) as usize];
        (self.counter & mask) == 0
    }
    
    // Incrementar el contador global cada muestra DSP
    pub fn update_counter(&mut self) {
        self.counter = self.counter.wrapping_add(1);
    }

    // Implementación de echo basada en ZXTune SPC DSP
    pub fn process_echo(&mut self, left_sample: i16, right_sample: i16) -> (i16, i16) {
        // Actualizar posición en historia de echo
        self.echo_hist_pos = (self.echo_hist_pos + 1) % 8;
        
        // Guardar samples actuales en historia
        self.echo_history[self.echo_hist_pos][0] = left_sample;
        self.echo_history[self.echo_hist_pos][1] = right_sample;
        
        // Calcular echo buffer address (ESA * 0x100 + offset)
        let echo_buffer_size = (self.echo_delay_length & 0x0F) as usize * 0x800;
        if echo_buffer_size == 0 {
            return (left_sample, right_sample);
        }
        
        let echo_addr = (self.echo_start_addr as usize * 0x100 + self.echo_ptr * 4) % 65536;
        
        // Leer samples de echo del buffer
        let echo_left = if echo_addr + 1 < self.echo_buffer.len() {
            ((self.echo_buffer[echo_addr] as i16) << 8) | (self.echo_buffer[echo_addr + 1] as i16)
        } else { 0 };
        
        let echo_right = if echo_addr + 3 < self.echo_buffer.len() {
            ((self.echo_buffer[echo_addr + 2] as i16) << 8) | (self.echo_buffer[echo_addr + 3] as i16)
        } else { 0 };
        
        // Aplicar 8-tap FIR filter
        let mut fir_left = 0i32;
        let mut fir_right = 0i32;
        
        for i in 0..8 {
            let hist_idx = (self.echo_hist_pos + 8 - i) % 8;
            fir_left += (self.echo_history[hist_idx][0] as i32) * (self.fir_coeffs[i] as i32);
            fir_right += (self.echo_history[hist_idx][1] as i32) * (self.fir_coeffs[i] as i32);
        }
        
        // Normalizar FIR (shift right 7 bits como en ZXTune)
        fir_left >>= 7;
        fir_right >>= 7;
        
        // Aplicar feedback
        let feedback_left = echo_left as i32 + ((fir_left * self.echo_feedback as i32) >> 7);
        let feedback_right = echo_right as i32 + ((fir_right * self.echo_feedback as i32) >> 7);
        
        // Clamp a 16-bit
        let clamped_left = feedback_left.clamp(-32768, 32767) as i16;
        let clamped_right = feedback_right.clamp(-32768, 32767) as i16;
        
        // Escribir de vuelta al buffer de echo
        if echo_addr + 3 < self.echo_buffer.len() {
            self.echo_buffer[echo_addr] = (clamped_left >> 8) as i16;
            self.echo_buffer[echo_addr + 1] = (clamped_left & 0xFF) as i16;
            self.echo_buffer[echo_addr + 2] = (clamped_right >> 8) as i16;
            self.echo_buffer[echo_addr + 3] = (clamped_right & 0xFF) as i16;
        }
        
        // Avanzar echo pointer
        self.echo_ptr = (self.echo_ptr + 1) % (echo_buffer_size / 4);
        
        // Mezclar echo con señal original
        let echo_out_left = ((fir_left * self.echo_volume_left as i32) >> 7).clamp(-32768, 32767) as i16;
        let echo_out_right = ((fir_right * self.echo_volume_right as i32) >> 7).clamp(-32768, 32767) as i16;
        
        let final_left = left_sample.saturating_add(echo_out_left);
        let final_right = right_sample.saturating_add(echo_out_right);
        
        (final_left, final_right)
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
        // Debug: verify this function is called
        if voice_index == 0 {
            static mut UPDATE_ADSR_COUNT: u32 = 0;
            unsafe {
                UPDATE_ADSR_COUNT += 1;
                let count = UPDATE_ADSR_COUNT;
                if count % 1000 == 0 {
                    println!("🎚️ update_adsr called {} times for V0", count);
                }
            }
        }
        
        let voice_adsr1 = self.voices[voice_index].adsr1;
        let voice_adsr2 = self.voices[voice_index].adsr2;
        let voice_key_on = self.voices[voice_index].key_on;
        let voice_adsr_state = self.voices[voice_index].adsr_state;
        let voice_adsr_level = self.voices[voice_index].adsr_level;
        
        if !voice_key_on {
            self.voices[voice_index].adsr_state = AdsrState::Release;
        }
        
        match voice_adsr_state {
            AdsrState::Attack => {
                // Extraer rate del ADSR1 (bits 0-3), exactamente como ZXTune
                let rate = (voice_adsr1 & 0x0F) * 2 + 1;
                let can_update = self.read_counter(rate);
                
                // Debug ADSR timing para voice 0 - CRITICAL rate 31 issue
                if voice_index == 0 {
                    static mut ADSR_DEBUG_COUNT: u32 = 0;
                    unsafe {
                        ADSR_DEBUG_COUNT += 1;
                        if ADSR_DEBUG_COUNT % 100 == 0 {  // More frequent debug
                            let mask = Self::COUNTER_MASK[(rate & 0x1F) as usize];
                            println!("🎚️ V0 ADSR: rate={}, counter={}, mask={}, remainder={}, can_update={}, level={}", 
                                    rate, self.counter, mask, self.counter & mask, can_update, voice_adsr_level);
                        }
                    }
                }
                
                if can_update {
                    // ZXTune: usa 0x20 para rate < 31, 0x400 para rate == 31
                    let increment = if rate < 31 { 0x20 } else { 0x400 };
                    self.voices[voice_index].adsr_level = (voice_adsr_level + increment).min(0x7FF);
                    
                    if voice_index == 0 {
                        println!("📈 V0 ADSR ATTACK: level {} -> {}", voice_adsr_level, self.voices[voice_index].adsr_level);
                    }
                    
                    if self.voices[voice_index].adsr_level >= 0x7FF {
                        self.voices[voice_index].adsr_state = AdsrState::Decay;
                        if voice_index == 0 {
                            println!("🎚️ V0 ADSR: Attack -> Decay at level {}", self.voices[voice_index].adsr_level);
                        }
                    }
                }
            }
            AdsrState::Decay => {
                // Extraer rate del ADSR1 (bits 3-6), plus 0x10 offset como ZXTune
                let rate = ((voice_adsr1 >> 3) & 0x0E) + 0x10;
                if self.read_counter(rate) {
                    // ZXTune: exponential decay
                    if voice_adsr_level > 0 {
                        self.voices[voice_index].adsr_level = voice_adsr_level.saturating_sub(1);
                        self.voices[voice_index].adsr_level -= self.voices[voice_index].adsr_level >> 8;
                    }
                    
                    // Calcular sustain level del ADSR2 (bits 5-7)
                    let sustain_level = (((voice_adsr2 >> 5) & 0x07) as u16) << 8;
                    if self.voices[voice_index].adsr_level <= sustain_level {
                        self.voices[voice_index].adsr_state = AdsrState::Sustain;
                    }
                }
            }
            AdsrState::Sustain => {
                // Extraer rate del ADSR2 (bits 0-4) como ZXTune
                let rate = voice_adsr2 & 0x1F;
                if self.read_counter(rate) {
                    // ZXTune: mismo exponential decay que decay phase
                    if voice_adsr_level > 0 {
                        self.voices[voice_index].adsr_level = voice_adsr_level.saturating_sub(1);
                        self.voices[voice_index].adsr_level -= self.voices[voice_index].adsr_level >> 8;
                    }
                }
            }
            AdsrState::Release => {
                // ZXTune: fixed decrement of 8, no rate control
                self.voices[voice_index].adsr_level = voice_adsr_level.saturating_sub(8);
            }
        }
    }

    // ZXTune BRR decoder - matches exactly the reference implementation
    pub fn decode_brr(&mut self, voice_index: usize, ram: &[u8], brr_header: u8, brr_byte: u8) {
        let voice = &mut self.voices[voice_index];
        
        // Arrange the four input nybbles in 0xABCD order for easy decoding (ZXTune)
        let addr = (voice.sample_addr + voice.brr_offset as u16 + 1) & 0xFFFF;
        let next_byte = if (addr as usize) < ram.len() { ram[addr as usize] } else { 0 };
        let nybbles = (brr_byte as u32) * 0x100 + (next_byte as u32);
        
        // Write to next four samples in circular buffer (ZXTune)
        let buf_pos = voice.brr_buf_pos;
        if (voice.brr_buf_pos + 4) >= 12 {
            voice.brr_buf_pos = 0;
        } else {
            voice.brr_buf_pos += 4;
        }
        
        // Decode four samples (ZXTune exact implementation)
        let mut nybbles_shifted = nybbles;
        for i in 0..4 {
            // Extract nybble and sign-extend
            let s = ((nybbles_shifted as i16) >> 12) as i32;
            nybbles_shifted <<= 4;
            
            // Shift sample based on header
            let shift = brr_header >> 4;
            let mut sample = (s << shift) >> 1;
            if shift >= 0xD { // handle invalid range
                sample = (sample >> 25) << 11; // same as: s = (s < 0 ? -0x800 : 0)
            }
            
            // Apply IIR filter (8 is the most commonly used)
            let filter = brr_header & 0x0C;
            let p1 = voice.brr_samples[(buf_pos + i + 12 - 1) % 24];
            let p2 = voice.brr_samples[(buf_pos + i + 12 - 2) % 24] >> 1;
            
            if filter >= 8 {
                sample += p1;
                sample -= p2;
                if filter == 8 { // s += p1 * 0.953125 - p2 * 0.46875
                    sample += p2 >> 4;
                    sample += (p1 * -3) >> 6;
                } else { // s += p1 * 0.8984375 - p2 * 0.40625
                    sample += (p1 * -13) >> 7;
                    sample += (p2 * 3) >> 4;
                }
            } else if filter != 0 { // s += p1 * 0.46875
                sample += p1 >> 1;
                sample += (-p1) >> 5;
            }
            
            // Clamp and store sample (ZXTune CLAMP16)
            if sample < -32768 || sample > 32767 {
                sample = if sample < 0 { -32768 } else { 32767 };
            }
            sample = (sample as i16) as i32 * 2;
            
            // Store in circular buffer with duplicate for wrap-around
            voice.brr_samples[(buf_pos + i) % 24] = sample;
            voice.brr_samples[((buf_pos + i) % 24) + 12] = sample; // second copy simplifies wrap-around
            
            // Debug decoded samples
            if voice_index < 2 && i == 0 {
                println!("🎼 BRR DECODE V{}: sample[{}] = {}", voice_index, buf_pos + i, sample);
            }
        }
    }



    pub fn update_dsp_voices(&mut self, dsp_registers: &[u8], ram: &[u8]) {
        let key_on = dsp_registers[0x4C];
        let sample_dir = (dsp_registers[0x5D] as u16) * 0x100;

        for i in 0..8 {
            // Update voice parameters from DSP registers
            self.voices[i].left_vol = dsp_registers[i * 16];
            self.voices[i].right_vol = dsp_registers[i * 16 + 1];
            self.voices[i].pitch = u16::from_le_bytes([dsp_registers[i * 16 + 2], dsp_registers[i * 16 + 3]]);
            self.voices[i].source = dsp_registers[i * 16 + 4];
            self.voices[i].adsr1 = dsp_registers[i * 16 + 5];
            self.voices[i].adsr2 = dsp_registers[i * 16 + 6];
            self.voices[i].gain = dsp_registers[i * 16 + 7];
            
            // Calculate sample address from source
            let sample_table_addr = sample_dir + (self.voices[i].source as u16 * 4);
            let sample_start_addr = if ((sample_table_addr + 1) as usize) < ram.len() {
                let low = ram[sample_table_addr as usize];
                let high = ram[(sample_table_addr + 1) as usize];
                (low as u16) | ((high as u16) << 8)
            } else {
                0x1E00
            };
            
            self.voices[i].sample_addr = sample_start_addr;
            
            // Handle key on/off (like ZXTune)
            if (key_on >> i) & 1 != 0 {
                if !self.voices[i].key_on {
                    self.voices[i].key_on = true;
                    self.voices[i].kon_delay = 5; // Like ZXTune
                    self.voices[i].adsr_state = AdsrState::Attack;
                    self.voices[i].adsr_level = 0;
                    self.voices[i].sample_pos = 0;
                    self.voices[i].brr_offset = 1;
                    self.voices[i].interp_pos = 0; // Start at beginning like ZXTune
                    self.voices[i].buf_pos = 0;
                    self.voices[i].brr_buf_pos = 0;
                    self.voices[i].brr_samples = [0; 24]; // Clear buffer
                    
                    println!("🎹 KON V{}: sample_addr=0x{:04X}, pitch=0x{:04X}, vol={}|{}", 
                            i, self.voices[i].sample_addr, self.voices[i].pitch, 
                            self.voices[i].left_vol, self.voices[i].right_vol);
                }
            }
            
            // Handle key off (KOFF register) - only KOFF should disable voices
            let key_off = dsp_registers[0x5C];
            if (key_off >> i) & 1 != 0 {
                self.voices[i].key_on = false;
                self.voices[i].adsr_state = AdsrState::Release;
                self.voices[i].kon_delay = 0;
            }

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
        if self.echo_delay_length != new_echo_delay {
            self.echo_delay_length = new_echo_delay;
            self.echo_ptr = 0;
        }
    }
    
    // Update KON delay for all voices (called once per DSP sample like ZXTune)
    pub fn update_kon_delay(&mut self) {
        // REMOVED: KON delay is now handled only in render_voice() to avoid double decrement
        // Each voice's kon_delay is decremented when that voice is rendered
    }

    // Render voice using proper Gaussian interpolation like ZXTune
    pub fn render_voice(&mut self, voice_idx: usize, ram: &[u8], dsp_registers: &[u8]) -> i16 {
        // CRITICAL DEBUG - First line to verify function is called
        if voice_idx == 0 {
            static mut V0_RENDER_COUNT: u32 = 0;
            unsafe {
                V0_RENDER_COUNT += 1;
                let count = V0_RENDER_COUNT;
                if count % 100 == 0 {
                    println!("🚨 render_voice(V0) called {} times", count);
                }
            }
        }
        
        // Update ADSR envelope for this voice
        self.update_adsr(voice_idx);
        
        // ABSOLUTE DEBUG - First thing in function
        static mut ABSOLUTE_CALL_COUNT: u32 = 0;
        unsafe {
            ABSOLUTE_CALL_COUNT += 1;
            if ABSOLUTE_CALL_COUNT % 1000 == 0 {
                let count = ABSOLUTE_CALL_COUNT;
                eprintln!("🚨 render_voice called {} times total", count);
            }
        }
        
        // Debug: ensure this function is called
        if voice_idx == 0 {
            static mut CALL_COUNT: u32 = 0;
            unsafe {
                CALL_COUNT += 1;
                if CALL_COUNT % 100 == 0 {
                    let count = CALL_COUNT; // Copy value to avoid mutable ref
                    let key_on = self.voices[voice_idx].key_on;
                    let kon_delay = self.voices[voice_idx].kon_delay;
                    eprintln!("🎵 RENDER_VOICE V0 #{}: key_on={}, kon_delay={}", count, key_on, kon_delay);
                }
            }
        }
        
        // Debug: print voice state occasionally
        static mut DEBUG_COUNTER: u32 = 0;
        unsafe {
            DEBUG_COUNTER += 1;
            if DEBUG_COUNTER % 1000 == 0 && voice_idx == 0 { // Solo V0, más frecuente
                println!("🎵 V{}: key_on={}, kon_delay={}, adsr_level={}, state={:?}, interp_pos=0x{:04X}, sample_addr=0x{:04X}", 
                        voice_idx, self.voices[voice_idx].key_on, 
                        self.voices[voice_idx].kon_delay, self.voices[voice_idx].adsr_level,
                        self.voices[voice_idx].adsr_state, self.voices[voice_idx].interp_pos,
                        self.voices[voice_idx].sample_addr);
            }
        }
        
        // Handle KON delay exactly like ZXTune
        if self.voices[voice_idx].kon_delay > 0 {
            self.voices[voice_idx].kon_delay -= 1;
            
            // Debug KON delay
            if voice_idx == 0 {
                static mut KON_DEBUG_COUNT: u32 = 0;
                unsafe {
                    KON_DEBUG_COUNT += 1;
                    if KON_DEBUG_COUNT % 100 == 0 {
                        eprintln!("⏳ V0 KON DELAY: remaining={}", self.voices[voice_idx].kon_delay);
                    }
                }
            }
            
            // Setup BRR at phase 4 (when kon_delay becomes 4)
            if self.voices[voice_idx].kon_delay == 4 {
                // Reset BRR decoder state like ZXTune
                self.voices[voice_idx].brr_offset = 1;
                self.voices[voice_idx].buf_pos = 0;
                self.voices[voice_idx].brr_buf_pos = 0;
                self.voices[voice_idx].brr_samples = [0; 24];
            }
            
            // During KON delay: envelope = 0, no audio generation
            return 0;
        }
        
        // Check if voice is actually on
        if !self.voices[voice_idx].key_on {
            return 0;
        }
        
        // Update ADSR envelope (only AFTER KON delay like ZXTune)
        self.update_adsr(voice_idx);
        
        // Get envelope value (like ZXTune checks env != 0)
        let env = self.voices[voice_idx].adsr_level;
        
        // Debug envelope occasionally
        static mut ENV_DEBUG_COUNTER: u32 = 0;
        unsafe {
            ENV_DEBUG_COUNTER += 1;
            if ENV_DEBUG_COUNTER % 1000 == 0 && voice_idx == 0 {
                println!("🎚️ V{}: env={}, interp_pos=0x{:04X}, pitch=0x{:04X}", 
                        voice_idx, env, self.voices[voice_idx].interp_pos, self.voices[voice_idx].pitch);
            }
        }
        
        if env == 0 {
            return 0;
        }
        
        // Store old position for BRR decode check (like ZXTune)
        let old_pos = self.voices[voice_idx].interp_pos;
        
        // Apply pitch advancement exactly like ZXTune
        let pitch = self.voices[voice_idx].pitch;
        let interp_pos = old_pos + pitch as u32;  // Don't mask old_pos - let it accumulate
        let interp_pos = if interp_pos > 0x7FFF { 0x7FFF } else { interp_pos };
        self.voices[voice_idx].interp_pos = interp_pos;
        
        // BRR decode if necessary (ZXTune uses 0x4000 threshold, not 0x1000!)
        if old_pos >= 0x4000 {
            // BRR decode triggered
            self.decode_next_brr_samples(voice_idx, ram, dsp_registers);
            
            // Debug: occasionally show BRR samples being decoded
            static mut BRR_DEBUG_COUNTER: u32 = 0;
            unsafe {
                BRR_DEBUG_COUNTER += 1;
                if BRR_DEBUG_COUNTER % 100 == 0 && voice_idx < 2 {
                    let samples = &self.voices[voice_idx].brr_samples[0..8];
                    println!("🎼 V{} BRR decoded: [{}, {}, {}, {}, {}, {}, {}, {}]", 
                            voice_idx, samples[0], samples[1], samples[2], samples[3],
                            samples[4], samples[5], samples[6], samples[7]);
                }
            }
        }
        
        // Gaussian interpolation exactly like ZXTune
        let mut output = 0i32;
        
        // Make pointers into gaussian based on fractional position between samples
        let offset = ((self.voices[voice_idx].interp_pos >> 3) & 0x1FE) as usize;
        if offset >= 512 {
            return 0;
        }
        
        let fwd0 = INTERLEVED_GAUSS[offset] as i32;
        let fwd1 = INTERLEVED_GAUSS[offset + 1] as i32;
        let rev1 = INTERLEVED_GAUSS[510 - offset + 1] as i32;
        let rev0 = INTERLEVED_GAUSS[510 - offset] as i32;
        
        // Get sample buffer position exactly like ZXTune: &v->buf_pos [(unsigned) v->interp_pos >> 12]
        let sample_index = (self.voices[voice_idx].interp_pos >> 12) as usize;
        let buf_base = self.voices[voice_idx].brr_buf_pos;
        
        // Get 4 samples from BRR buffer (with wrap handling like ZXTune's 2x buffer)
        let in0 = self.voices[voice_idx].brr_samples[(buf_base + sample_index) % 24] as i32;
        let in1 = self.voices[voice_idx].brr_samples[(buf_base + sample_index + 1) % 24] as i32;
        let in2 = self.voices[voice_idx].brr_samples[(buf_base + sample_index + 2) % 24] as i32;
        let in3 = self.voices[voice_idx].brr_samples[(buf_base + sample_index + 3) % 24] as i32;
        
        // Debug: occasionally show interpolation inputs
        static mut INTERP_DEBUG_COUNTER: u32 = 0;
        unsafe {
            INTERP_DEBUG_COUNTER += 1;
            if INTERP_DEBUG_COUNTER % 2000 == 0 && voice_idx == 0 && (in0 != 0 || in1 != 0 || in2 != 0 || in3 != 0) {
                println!("🎯 V{} interp: idx={}, samples=[{}, {}, {}, {}], offset={}", 
                        voice_idx, sample_index, in0, in1, in2, in3, offset);
            }
        }
        
        // 4-point Gaussian interpolation exactly like ZXTune
        output = (fwd0 * in0 + fwd1 * in1 + rev1 * in2 + rev0 * in3) >> 11;
        
        // Apply envelope exactly like ZXTune
        output = (output * env as i32) >> 11;
        
        // Debug removed to prevent audio thread issues
        
        output.clamp(-32768, 32767) as i16
    }
    
    // Decode next BRR samples exactly like ZXTune - using proper state variables
    fn decode_next_brr_samples(&mut self, voice_idx: usize, ram: &[u8], dsp_registers: &[u8]) {
        // Read BRR header and byte exactly like ZXTune V3b
        let voice = &mut self.voices[voice_idx];
        let brr_byte_addr = (voice.sample_addr + voice.brr_offset as u16) & 0xFFFF;
        let brr_header_addr = voice.sample_addr;
        
        let brr_byte = if (brr_byte_addr as usize) < ram.len() { 
            ram[brr_byte_addr as usize] 
        } else { 0 };
        let brr_header = if (brr_header_addr as usize) < ram.len() { 
            ram[brr_header_addr as usize] 
        } else { 0 };
        
        // BRR reading
        
        // Decode BRR using ZXTune implementation
        self.decode_brr(voice_idx, ram, brr_header, brr_byte);
        
        // CRITICAL: Reset interp_pos after BRR decode to prevent infinite loop
        let voice = &mut self.voices[voice_idx];
        voice.interp_pos = voice.interp_pos.saturating_sub(0x4000);
        
        // Advance brr_offset like ZXTune V4
        voice.brr_offset += 2;
        
        // Check if we've reached end of block (9 bytes total: 1 header + 8 data)
        if voice.brr_offset >= 9 {
            // Start decoding next BRR block
            voice.sample_addr = (voice.sample_addr + 9) & 0xFFFF;
            
            // Check for loop (end bit in header)
            if brr_header & 1 != 0 {
                // Set ENDX bit for this voice (like ZXTune)
                self.endx_register |= 1 << voice_idx;
                
                // Check loop bit (bit 1) in header
                if brr_header & 2 != 0 {
                    // Loop to loop address from sample directory
                    let sample_dir_base = (dsp_registers[0x5D] as u16) << 8;
                    let source_id = voice.source;
                    let loop_addr_offset = sample_dir_base + (source_id as u16 * 4) + 2;
                    
                    if (loop_addr_offset as usize + 1) < ram.len() {
                        let loop_addr = ram[loop_addr_offset as usize] as u16 | 
                                       ((ram[loop_addr_offset as usize + 1] as u16) << 8);
                        voice.sample_addr = loop_addr;
                        voice.brr_offset = 0; // Start from header
                    }
                } else {
                    // No loop - voice should stop/mute but keep ENDX set
                    // ZXTune keeps advancing but with muted output
                    voice.brr_offset = 1; // Reset offset, skip header
                }
            } else {
                voice.brr_offset = 1; // Reset offset, skip header
            }
        }
    }
}