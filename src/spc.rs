use std::fs::File;
use std::io::Read;
use anyhow::{bail, Result};

#[derive(Debug)]
#[allow(dead_code)]
pub struct SpcFile {
    pub header: SpcHeader,
    pub ram: [u8; 0x10000],      // 64KB RAM
    pub dsp_registers: [u8; 128], // DSP registers
    pub extra_ram: [u8; 64],      // Extra RAM
    pub raw_data: Vec<u8>,        // Datos completos del archivo para acceso a BRR
    pub extended_id666: Option<Vec<u8>>, // Extended ID666 data
}

#[derive(Debug)]
#[allow(dead_code)]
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

#[allow(dead_code)]
impl SpcFile {
    pub fn from_file(path: &str) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;
        
        Self::parse(&buffer)
    }
    
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 0x10200 {
            bail!("Archivo SPC demasiado pequeño");
        }
        
        let expected_sig = b"SNES-SPC700 Sound File Data";
        if &data[0..27] != expected_sig {
            bail!("Signature SPC inválida");
        }
        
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
                if data.len() >= 256 {
                    tag.copy_from_slice(&data[46..256]);
                }
                tag
            },
        };
        
        let mut ram = [0u8; 0x10000];
        ram.copy_from_slice(&data[0x100..0x10100]);
        
        let mut dsp_registers = [0u8; 128];
        dsp_registers.copy_from_slice(&data[0x10100..0x10180]);
        
        let mut extra_ram = [0u8; 64];
        if data.len() >= 0x10200 {
            extra_ram.copy_from_slice(&data[0x10180..0x101C0]);
        }
        
        let extended_id666 = if data.len() > 0x101C0 {
            Some(data[0x101C0..].to_vec())
        } else {
            None
        };
        
        Ok(SpcFile {
            header,
            ram,
            dsp_registers,
            extra_ram,
            raw_data: data.to_vec(),  // Guardar datos completos del archivo
            extended_id666,
        })
    }
    
    pub fn is_binary_tag(&self) -> bool {
        if self.header.id666_tag.len() >= 143 {
            let date_area = &self.header.id666_tag[123..134];
            let null_count = date_area.iter().filter(|&&b| b == 0).count();
            let high_bytes = date_area.iter().filter(|&&b| b > 127).count();
            return null_count > 5 || high_bytes > 2;
        }
        false
    }
    
    pub fn get_extended_field(&self, field_name: &str) -> Option<String> {
        if let Some(ref ext_data) = self.extended_id666 {
            let mut pos = 0;
            while pos + 6 < ext_data.len() {
                let chunk_id = &ext_data[pos..pos + 4];
                pos += 4;
                let chunk_size = u16::from_le_bytes([ext_data[pos], ext_data[pos + 1]]) as usize;
                pos += 2;
                if pos + chunk_size > ext_data.len() { break; }
                
                let chunk_name = String::from_utf8_lossy(chunk_id);
                if chunk_name.trim_end_matches('\0') == field_name {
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
        if let Some(title) = self.get_extended_field("song") {
            if !title.is_empty() { return title; }
        }
        String::from_utf8_lossy(&self.header.id666_tag[0..32]).trim_end_matches('\0').trim().to_string()
    }
    
    pub fn get_game_title(&self) -> String {
        if let Some(game) = self.get_extended_field("game") {
            if !game.is_empty() { return game; }
        }
        String::from_utf8_lossy(&self.header.id666_tag[32..64]).trim_end_matches('\0').trim().to_string()
    }
    
    pub fn get_artist(&self) -> String {
        if let Some(artist) = self.get_extended_field("artist") {
            if !artist.is_empty() { return artist; }
        }
        if let Some(composer) = self.get_extended_field("composer") {
            if !composer.is_empty() { return composer; }
        }
        if self.header.id666_tag.len() >= 96 {
            String::from_utf8_lossy(&self.header.id666_tag[64..96]).trim_end_matches('\0').trim().to_string()
        } else {
            String::new()
        }
    }
    
    pub fn get_dumper(&self) -> String {
        if self.header.id666_tag.len() >= 112 {
            String::from_utf8_lossy(&self.header.id666_tag[96..112]).trim_end_matches('\0').trim().to_string()
        } else {
            String::new()
        }
    }
    
    pub fn get_date(&self) -> String {
        if self.header.id666_tag.len() >= 123 {
            String::from_utf8_lossy(&self.header.id666_tag[112..123]).trim_end_matches('\0').trim().to_string()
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
        
        if let Some(ref ext_data) = self.extended_id666 {
            println!("\n=== Extended ID666 encontrado ===");
            println!("Tamaño: {} bytes", ext_data.len());
            self.print_extended_chunks();
        } else {
            println!("\n=== No hay Extended ID666 ===");
        }
    }
    
    fn print_extended_chunks(&self) {
        if let Some(ref ext_data) = self.extended_id666 {
            println!("Chunks encontrados:");
            let mut pos = 0;
            while pos + 6 < ext_data.len() {
                let chunk_id = String::from_utf8_lossy(&ext_data[pos..pos + 4]);
                pos += 4;
                let chunk_size = u16::from_le_bytes([ext_data[pos], ext_data[pos + 1]]) as usize;
                pos += 2;
                if pos + chunk_size > ext_data.len() { break; }
                
                let chunk_data = &ext_data[pos..pos + chunk_size];
                let chunk_content = String::from_utf8_lossy(chunk_data).trim_end_matches('\0').to_string();
                
                println!("  '{}' ({}): '{}'", chunk_id.trim_end_matches('\0'), chunk_size, chunk_content);
                pos += chunk_size;
            }
        }
    }
}
