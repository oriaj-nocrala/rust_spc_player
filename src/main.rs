
use anyhow::{Context};
use clap::Parser;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::fs::File;
use std::io::Read;

#[derive(Debug)]
pub struct SpcFile {
    pub header: SpcHeader,
    pub ram: [u8; 0x10000],      // 64KB RAM
    pub dsp_registers: [u8; 128], // DSP registers
    pub extra_ram: [u8; 64],      // Extra RAM
    pub extended_id666: Option<Vec<u8>>, // Extended ID666 data
}

#[derive(Debug)]
pub struct SpcHeader {
    pub signature: [u8; 27],      // "SNES-SPC700 Sound File Data"
    pub version: u8,              // Versión del formato
    pub pc_register: u16,         // Program Counter
    pub a_register: u8,           // Registro A
    pub x_register: u8,           // Registro X
    pub y_register: u8,           // Registro Y
    pub psw_register: u8,         // Processor Status Word
    pub sp_register: u8,          // Stack Pointer
    pub id666_tag: [u8; 210],     // Información de la canción (ID666)
}

impl SpcFile {
    pub fn from_file(path: &str) -> anyhow::Result<Self> {
        let mut file = File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;
        
        Self::parse(&buffer)
    }
    
    pub fn parse(data: &[u8]) -> anyhow::Result<Self> {
        if data.len() < 0x10200 {
            anyhow::bail!("Archivo SPC demasiado pequeño");
        }
        
        // Verificar signature
        let expected_sig = b"SNES-SPC700 Sound File Data";
        if &data[0..27] != expected_sig {
            anyhow::bail!("Signature SPC inválida");
        }
        
        // Parsear header
        let header = SpcHeader {
            signature: {
                let mut sig = [0u8; 27];
                sig.copy_from_slice(&data[0..27]);
                sig
            },
            version: data[35],
            pc_register: u16::from_le_bytes([data[37], data[38]]),
            a_register: data[39],
            x_register: data[40],
            y_register: data[41],
            psw_register: data[42],
            sp_register: data[43],
            id666_tag: {
                let mut tag = [0u8; 210];
                // El ID666 tag empieza en el offset 46 y tiene 210 bytes
                if data.len() >= 256 {
                    tag.copy_from_slice(&data[46..256]);
                }
                tag
            },
        };
        
        // Extraer RAM (64KB)
        let mut ram = [0u8; 0x10000];
        ram.copy_from_slice(&data[0x100..0x10100]);
        
        // Extraer registros DSP
        let mut dsp_registers = [0u8; 128];
        dsp_registers.copy_from_slice(&data[0x10100..0x10180]);
        
        // Extraer RAM extra
        let mut extra_ram = [0u8; 64];
        if data.len() >= 0x10200 {
            extra_ram.copy_from_slice(&data[0x10180..0x101C0]);
        }
        
        // Buscar Extended ID666
        let extended_id666 = if data.len() > 0x101C0 {
            // Extended ID666 empieza después del extra RAM
            Some(data[0x101C0..].to_vec())
        } else {
            None
        };
        
        Ok(SpcFile {
            header,
            ram,
            dsp_registers,
            extra_ram,
            extended_id666,
        })
    }
    
    pub fn is_binary_tag(&self) -> bool {
        // En el formato binario, el byte en la posición 210 del tag (offset 256 del archivo) 
        // debería ser 26 para indicar formato binario
        // Pero también podemos detectarlo viendo si hay caracteres no ASCII en campos de texto
        
        // Método alternativo: verificar si el campo de fecha (que debería ser texto)
        // contiene valores que parecen binarios
        if self.header.id666_tag.len() >= 143 {
            let date_area = &self.header.id666_tag[123..134]; // área de fecha en formato texto
            // Si encontramos muchos bytes null o valores altos, probablemente es binario
            let null_count = date_area.iter().filter(|&&b| b == 0).count();
            let high_bytes = date_area.iter().filter(|&&b| b > 127).count();
            return null_count > 5 || high_bytes > 2;
        }
        false
    }
    
    pub fn get_extended_field(&self, field_name: &str) -> Option<String> {
        if let Some(ref ext_data) = self.extended_id666 {
            let mut pos = 0;
            
            while pos + 4 < ext_data.len() {
                // Leer el ID del chunk (4 bytes)
                let chunk_id = &ext_data[pos..pos + 4];
                pos += 4;
                
                if pos + 2 > ext_data.len() {
                    break;
                }
                
                // Leer el tamaño del chunk (2 bytes, little endian)
                let chunk_size = u16::from_le_bytes([ext_data[pos], ext_data[pos + 1]]) as usize;
                pos += 2;
                
                if pos + chunk_size > ext_data.len() {
                    break;
                }
                
                // Comparar el chunk ID con el campo que buscamos
                let chunk_name = String::from_utf8_lossy(chunk_id);
                if chunk_name.trim_end_matches('\0') == field_name {
                    // Encontramos el campo, extraer el string
                    let field_data = &ext_data[pos..pos + chunk_size];
                    return Some(String::from_utf8_lossy(field_data)
                        .trim_end_matches('\0')
                        .to_string());
                }
                
                pos += chunk_size;
            }
        }
        None
    }
    
    pub fn get_song_title(&self) -> String {
        // Primero intentar Extended ID666
        if let Some(title) = self.get_extended_field("song") {
            if !title.is_empty() {
                return title;
            }
        }
        
        // Fallback al ID666 estándar
        let title_bytes = &self.header.id666_tag[0..32];
        String::from_utf8_lossy(title_bytes)
            .trim_end_matches('\0')
            .trim()
            .to_string()
    }
    
    pub fn get_game_title(&self) -> String {
        // Primero intentar Extended ID666
        if let Some(game) = self.get_extended_field("game") {
            if !game.is_empty() {
                return game;
            }
        }
        
        // Fallback al ID666 estándar
        let game_bytes = &self.header.id666_tag[32..64];
        String::from_utf8_lossy(game_bytes)
            .trim_end_matches('\0')
            .trim()
            .to_string()
    }
    
    pub fn get_artist(&self) -> String {
        // Primero intentar Extended ID666
        if let Some(artist) = self.get_extended_field("artist") {
            if !artist.is_empty() {
                return artist;
            }
        }
        
        // También intentar "composer" como alternativa
        if let Some(composer) = self.get_extended_field("composer") {
            if !composer.is_empty() {
                return composer;
            }
        }
        
        // Fallback al ID666 estándar
        if self.header.id666_tag.len() >= 96 {
            let artist_bytes = &self.header.id666_tag[64..96];
            String::from_utf8_lossy(artist_bytes)
                .trim_end_matches('\0')
                .trim()
                .to_string()
        } else {
            String::new()
        }
    }
    
    pub fn get_dumper(&self) -> String {
        // El dumper está en los bytes 96-111 del ID666 (16 bytes)
        if self.header.id666_tag.len() >= 112 {
            let dumper_bytes = &self.header.id666_tag[96..112];
            String::from_utf8_lossy(dumper_bytes)
                .trim_end_matches('\0')
                .trim()
                .to_string()
        } else {
            String::new()
        }
    }
    
    pub fn get_date(&self) -> String {
        // La fecha está en los bytes 112-122 del ID666 (11 bytes)
        if self.header.id666_tag.len() >= 123 {
            let date_bytes = &self.header.id666_tag[112..123];
            String::from_utf8_lossy(date_bytes)
                .trim_end_matches('\0')
                .trim()
                .to_string()
        } else {
            String::new()
        }
    }
    
    pub fn print_info(&self) {
        println!("=== Información del archivo SPC ===");
        println!("Versión: {}", self.header.version);
        println!("PC: 0x{:04X}", self.header.pc_register);
        println!("A: 0x{:02X}", self.header.a_register);
        println!("X: 0x{:02X}", self.header.x_register);
        println!("Y: 0x{:02X}", self.header.y_register);
        println!("PSW: 0x{:02X}", self.header.psw_register);
        println!("SP: 0x{:02X}", self.header.sp_register);
        
        println!("\n=== Información de la música ===");
        println!("Título: '{}'", self.get_song_title());
        println!("Juego: '{}'", self.get_game_title());
        println!("Artista: '{}'", self.get_artist());
        println!("Dumper: '{}'", self.get_dumper());
        println!("Fecha: '{}'", self.get_date());
        
        // Información sobre Extended ID666
        if let Some(ref ext_data) = self.extended_id666 {
            println!("\n=== Extended ID666 encontrado ===");
            println!("Tamaño: {} bytes", ext_data.len());
            
            // Analizar chunks del Extended ID666
            self.print_extended_chunks();
        } else {
            println!("\n=== No hay Extended ID666 ===");
        }
        
        // Debug del ID666 estándar
        println!("\n=== Análisis ID666 estándar ===");
        println!("Bytes 0-31 (Título): '{}'", 
            String::from_utf8_lossy(&self.header.id666_tag[0..32]).trim_end_matches('\0'));
        println!("Bytes 32-63 (Juego): '{}'", 
            String::from_utf8_lossy(&self.header.id666_tag[32..64]).trim_end_matches('\0'));
        
        if self.header.id666_tag.len() >= 96 {
            println!("Bytes 64-95 (Artista): '{}'", 
                String::from_utf8_lossy(&self.header.id666_tag[64..96]).trim_end_matches('\0'));
        }
    }
    
    pub fn print_extended_chunks(&self) {
        if let Some(ref ext_data) = self.extended_id666 {
            println!("Chunks encontrados:");
            let mut pos = 0;
            
            while pos + 6 < ext_data.len() {
                // Leer chunk ID (4 bytes)
                let chunk_id = &ext_data[pos..pos + 4];
                let chunk_name = String::from_utf8_lossy(chunk_id);
                pos += 4;
                
                // Leer tamaño (2 bytes)
                let chunk_size = u16::from_le_bytes([ext_data[pos], ext_data[pos + 1]]) as usize;
                pos += 2;
                
                if pos + chunk_size > ext_data.len() {
                    break;
                }
                
                // Leer datos del chunk
                let chunk_data = &ext_data[pos..pos + chunk_size];
                let chunk_content = String::from_utf8_lossy(chunk_data).trim_end_matches('\0').to_string();
                
                println!("  '{}' ({}): '{}'", 
                    chunk_name.trim_end_matches('\0'), 
                    chunk_size, 
                    chunk_content
                );
                
                pos += chunk_size;
            }
        }
    }
}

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

pub enum AddressingMode {
    Immediate,
    Direct,
    Absolute,
    Indirect,
    IndexedX,
    IndexedY,
}

// Estructura básica para un emulador SPC700 (muy simplificado)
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

impl Spc700Emulator {
    pub fn new() -> Self {
        Self {
            ram: [0; 0x10000],
            dsp_registers: [0; 128],
            voices: [
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
                Voice { left_vol: 0, right_vol: 0, pitch: 0, source: 0, adsr1: 0, adsr2: 0, gain: 0, env: 0, out: 0, prev1: 0, prev2: 0, adsr_state: AdsrState::Release, adsr_level: 0, key_on: false, gain_mode: GainMode::Linear, sample_addr: 0, sample_pos: 0, decoded_block: [0; 16] },
            ],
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

    fn apply_echo(&mut self, sample: i16) -> i16 {
        let echo_sample = self.echo_buffer[self.echo_ptr];
        let new_sample = sample.saturating_add(echo_sample.saturating_mul(self.echo_feedback as i16) >> 7);
        self.echo_buffer[self.echo_ptr] = new_sample;
        self.echo_ptr = (self.echo_ptr + 1) % (self.echo_delay as usize * 1024);
        new_sample
    }

    fn apply_gain(&self, voice_index: usize) -> u16 {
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

    fn update_adsr(&mut self, voice_index: usize) {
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

    fn decode_brr_block(&mut self, voice_index: usize, brr_block: &[u8]) -> [i16; 16] {
        let mut decoded_samples = [0i16; 16];
        let header = brr_block[0];
        let shift = header >> 4;
        let filter = (header >> 2) & 3;
        let _end = (header & 2) != 0;
        let _loop_ = (header & 1) != 0;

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

    fn update_dsp_voices(&mut self) {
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

    // Función muy básica para ejecutar un ciclo
    // En un emulador real esto sería mucho más complejo
    pub fn execute_cycle(&mut self) {
        // Leer instrucción en PC
        let opcode = self.ram[self.pc as usize];
        
        // Ejemplo muy básico de algunas instrucciones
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
            0xE4 => { // MOV A, addr
                let address = self.get_operand(AddressingMode::Direct);
                self.a = self.ram[address as usize];
            }
            0xF4 => { // MOV X, addr
                let address = self.get_operand(AddressingMode::Direct);
                self.x = self.ram[address as usize];
            }
            0xE0 => { // MOV Y, addr
                let address = self.get_operand(AddressingMode::Direct);
                self.y = self.ram[address as usize];
            }
            0xC4 => { // MOV addr, A
                let address = self.get_operand(AddressingMode::Direct);
                self.ram[address as usize] = self.a;
            }
            0xD4 => { // MOV addr, X
                let address = self.get_operand(AddressingMode::Direct);
                self.ram[address as usize] = self.x;
            }
            0xC0 => { // MOV addr, Y
                let address = self.get_operand(AddressingMode::Direct);
                self.ram[address as usize] = self.y;
            }
            0x88 => { // ADC A, #imm
                let operand = self.get_operand(AddressingMode::Immediate) as u8;
                let (result, carry) = self.a.overflowing_add(operand);
                self.a = result + (self.carry as u8);
                self.carry = carry || (self.a < result);
                self.a = result;
                self.carry = carry;
                self.set_flags(self.a);
            }
            0xA8 => { // SBC A, #imm
                let operand = self.get_operand(AddressingMode::Immediate) as u8;
                let (result, borrow) = self.a.overflowing_sub(operand);
                self.a = result - (self.carry as u8);
                self.carry = borrow || (self.a > result);
                self.a = result;
                self.carry = borrow;
                self.set_flags(self.a);
            }
            0x98 => { // ADC A, addr
                let address = self.get_operand(AddressingMode::Direct);
                let operand = self.ram[address as usize];
                let (result, carry) = self.a.overflowing_add(operand);
                self.a = result + (self.carry as u8);
                self.carry = carry || (self.a < result);
                self.a = result;
                self.carry = carry;
                self.set_flags(self.a);
            }
            0xB8 => { // SBC A, addr
                let address = self.get_operand(AddressingMode::Direct);
                let operand = self.ram[address as usize];
                let (result, borrow) = self.a.overflowing_sub(operand);
                self.a = result - (self.carry as u8);
                self.carry = borrow || (self.a > result);
                self.a = result;
                self.carry = borrow;
                self.set_flags(self.a);
            }
            0x90 => { // BCC
                let offset = self.get_operand(AddressingMode::Immediate) as i8;
                if !self.carry {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xB0 => { // BCS
                let offset = self.get_operand(AddressingMode::Immediate) as i8;
                if self.carry {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xD0 => { // BNE
                let offset = self.get_operand(AddressingMode::Immediate) as i8;
                if !self.zero {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xF0 => { // BEQ
                let offset = self.get_operand(AddressingMode::Immediate) as i8;
                if self.zero {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xFC => { /* INC Y */ self.y = self.y.wrapping_add(1); }
            0x3C => { /* ROL A */ 
                let carry = (self.a & 0x80) != 0;
                self.a = (self.a << 1) | if carry { 1 } else { 0 };
            }
            _ => { /* Instrucción no implementada */ }
        }
    }
    
    pub fn render_audio(&mut self, buffer: &mut [f32]) {
        self.update_dsp_voices();

        // En un emulador real, aquí se ejecutarían ciclos de SPC700
        // y se simularía el DSP para generar las muestras de audio.
        
        // Por ahora, solo ejecutamos ciclos de la CPU para avanzar el estado.
        // La cantidad de ciclos a ejecutar dependerá del sample rate y del buffer size.
        let cycles_to_run = buffer.len() * 1024; // Estimación simple
        
        for _ in 0..cycles_to_run {
            self.execute_cycle();
        }
        
        for sample in buffer.iter_mut() {
            let mut mixed_sample = 0i16;
            for i in 0..8 {
                // Decodificar un bloque BRR para la primera voz
                let brr_block_address = self.voices[i].source as usize * 9;
                let brr_block = self.ram[brr_block_address..brr_block_address + 9].to_vec();
                let decoded_samples = self.decode_brr_block(i, &brr_block);

                self.update_adsr(i);
                let gain = self.apply_gain(i);
                let amplitude = gain as f32 / 2047.0;
                mixed_sample = mixed_sample.saturating_add((decoded_samples[0] as f32 * amplitude) as i16);
            }

            *sample = self.apply_echo(mixed_sample) as f32 / 32768.0;
        }
    }
}



#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// The SPC file to play
    path: String,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Ejemplo de uso
    match SpcFile::from_file(&cli.path) {
        Ok(spc) => {
            spc.print_info();
            
            // Crear emulador y cargar el archivo
            let mut emulator = Spc700Emulator::new();
            emulator.load_spc(&spc);
            
            println!("Archivo SPC cargado correctamente");

            // Configurar cpal para la salida de audio
            let host = cpal::default_host();
            let device = host.default_output_device().context("No se encontró dispositivo de salida de audio")?;
            let config = device.default_output_config()?.into();
            
            // Crear y ejecutar el stream de audio
            let stream = device.build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    // Renderizar audio del emulador
                    emulator.render_audio(data);
                },
                |err| eprintln!("Error en el stream de audio: {}", err),
                None
            )?;
            
            stream.play()?;
            
            println!("Reproduciendo... Presiona Ctrl+C para salir.");
            
            // Mantener el programa vivo mientras se reproduce el audio
            std::thread::sleep(std::time::Duration::from_secs(60)); // Reproducir por 60s

        }
        Err(e) => {
            eprintln!("Error al cargar archivo SPC: {}", e);
        }
    }
    
    Ok(())
}
