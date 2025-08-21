// Debug detallado para comparar audio con ZXTune
use crate::spc::SpcFile;
use crate::spc700::Spc700Emulator;

pub fn debug_audio_comparison() {
    println!("🔍 DEBUGGING AUDIO COMPARISON WITH ZXTUNE");
    
    // Cargar el archivo SPC
    let spc = match SpcFile::from_file("ejemplo.spc") {
        Ok(spc) => spc,
        Err(e) => {
            println!("❌ Error loading SPC file: {}", e);
            return;
        }
    };
    
    let mut emulator = Spc700Emulator::new();
    emulator.load_spc(&spc);
    
    // Simular algunos ciclos de ejecución
    println!("🔄 Executing CPU cycles...");
    for cycle in 0..1000 {
        emulator.execute_cycle();
        
        // Cada ~32 ciclos, actualizar DSP (como en audio real)
        if cycle % 32 == 0 {
            emulator.dsp.update_dsp_voices(&emulator.dsp_registers, &emulator.ram);
            
            // Debug detallado cada 100 ciclos
            if cycle % 320 == 0 {
                println!("\n🎵 CYCLE {} - DSP STATE:", cycle);
                debug_dsp_state(&emulator, cycle);
            }
        }
    }
}

fn debug_dsp_state(emulator: &Spc700Emulator, cycle: usize) {
    println!("📊 DSP REGISTERS:");
    println!("  KON (0x4C): 0x{:02X}", emulator.dsp_registers[0x4C]);
    println!("  KOFF (0x5C): 0x{:02X}", emulator.dsp_registers[0x5C]);
    println!("  ENDX (0x7C): 0x{:02X}", emulator.dsp_registers[0x7C]);
    println!("  MVOL-L (0x0C): 0x{:02X}", emulator.dsp_registers[0x0C]);
    println!("  MVOL-R (0x1C): 0x{:02X}", emulator.dsp_registers[0x1C]);
    println!("  FLGP (0x6C): 0x{:02X}", emulator.dsp_registers[0x6C]);
    
    println!("\n🎶 VOICE STATES:");
    for i in 0..4 {
        let voice = &emulator.dsp.voices[i];
        let base_reg = i * 0x10;
        
        println!("  V{}: key_on={}, adsr_state={:?}, env_level={}", 
                 i, voice.key_on, voice.adsr_state, voice.adsr_level);
        println!("    pitch=0x{:04X}, vol={}|{}, src={}", 
                 voice.pitch, voice.left_vol, voice.right_vol, voice.source);
        println!("    sample_addr=0x{:04X}, sample_pos={}", 
                 voice.sample_addr, voice.sample_pos);
        println!("    adsr1=0x{:02X}, adsr2=0x{:02X}, gain=0x{:02X}", 
                 voice.adsr1, voice.adsr2, voice.gain);
        
        // Verificar BRR data
        if voice.sample_addr as usize + 8 < emulator.ram.len() {
            print!("    BRR: ");
            for j in 0..9 {
                print!("{:02X} ", emulator.ram[voice.sample_addr as usize + j]);
            }
            println!();
        }
        
        // Simular decodificación BRR
        if voice.sample_addr as usize + 8 < emulator.ram.len() {
            let brr_block = &emulator.ram[voice.sample_addr as usize..voice.sample_addr as usize + 9];
            let header = brr_block[0];
            let shift = header >> 4;
            let filter = (header >> 2) & 3;
            let end_flag = (header & 1) != 0;
            let loop_flag = (header & 2) != 0;
            
            println!("    BRR Header: shift={}, filter={}, end={}, loop={}", 
                     shift, filter, end_flag, loop_flag);
            
            // Decodificar primer sample
            let nybble = (brr_block[1] & 0xF0) >> 4;
            let sample_raw = ((nybble as i8) << 4) >> 4;  // Sign extend
            let sample_shifted = (sample_raw as i32) << shift;
            println!("    First sample: nybble=0x{:X}, raw={}, shifted={}", 
                     nybble, sample_raw, sample_shifted);
        }
    }
    
    println!("\n🎚️ CALCULATED VOLUMES:");
    for i in 0..4 {
        let voice = &emulator.dsp.voices[i];
        if voice.key_on {
            let env_vol = voice.adsr_level as f32 / 2048.0;  // ADSR level to 0.0-1.0
            let left_vol = (voice.left_vol as f32 / 127.0) * env_vol;
            let right_vol = (voice.right_vol as f32 / 127.0) * env_vol;
            println!("  V{}: env_vol={:.3}, final_vol={:.3}|{:.3}", 
                     i, env_vol, left_vol, right_vol);
        }
    }
    
    println!("\n🔊 SIMULATION TEST:");
    // Simular renderizado de audio
    let mut total_left = 0.0f32;
    let mut total_right = 0.0f32;
    let mut active_voices = 0;
    
    for i in 0..4 {
        let voice = &emulator.dsp.voices[i];
        if voice.key_on && voice.adsr_level > 0 {
            active_voices += 1;
            
            // Simular sample value (usamos un valor de prueba)
            let sample_value = 1000.0;  // Valor de prueba
            
            let env_factor = voice.adsr_level as f32 / 2048.0;
            let left_sample = sample_value * (voice.left_vol as f32 / 127.0) * env_factor;
            let right_sample = sample_value * (voice.right_vol as f32 / 127.0) * env_factor;
            
            total_left += left_sample;
            total_right += right_sample;
            
            println!("  V{}: sample={:.1}, env={:.3}, final={:.1}|{:.1}", 
                     i, sample_value, env_factor, left_sample, right_sample);
        }
    }
    
    println!("  TOTAL: left={:.1}, right={:.1}, active_voices={}", 
             total_left, total_right, active_voices);
    
    // Aplicar master volume
    let master_left = emulator.dsp_registers[0x0C] as i8 as f32 / 127.0;
    let master_right = emulator.dsp_registers[0x1C] as i8 as f32 / 127.0;
    let final_left = total_left * master_left;
    let final_right = total_right * master_right;
    
    println!("  MASTER: vol={:.3}|{:.3}, final={:.1}|{:.1}", 
             master_left, master_right, final_left, final_right);
}