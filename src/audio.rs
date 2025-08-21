use crate::spc700::Spc700Emulator;
use crate::dsp::Dsp;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use anyhow::Context;

// Función para debug del DSP sin audio
pub fn render_dsp_debug(emulator: &mut Spc700Emulator) {
    // Debug output equivalente a ZXTune - solo primeras 4 voces y primeros 100 ciclos
    static mut DEBUG_CYCLE_COUNT: usize = 0;
    unsafe {
        if DEBUG_CYCLE_COUNT < 100 {
            // Debug DSP registers raw values para voice 0
            if DEBUG_CYCLE_COUNT == 0 {
                println!("🔍 DSP REGISTERS V0: [0x00]=0x{:02X} [0x01]=0x{:02X} [0x02]=0x{:02X} [0x03]=0x{:02X} [0x04]=0x{:02X}", 
                        emulator.dsp_registers[0], emulator.dsp_registers[1], 
                        emulator.dsp_registers[2], emulator.dsp_registers[3], emulator.dsp_registers[4]);
                println!("🔍 DSP REGISTERS V1: [0x10]=0x{:02X} [0x11]=0x{:02X} [0x12]=0x{:02X} [0x13]=0x{:02X} [0x14]=0x{:02X}", 
                        emulator.dsp_registers[0x10], emulator.dsp_registers[0x11], 
                        emulator.dsp_registers[0x12], emulator.dsp_registers[0x13], emulator.dsp_registers[0x14]);
            }
            
            for voice_idx in 0..4 {
                let voice = &emulator.dsp.voices[voice_idx];
                println!("🎵 NUESTRO VOICE V{}: pitch=0x{:04X} vol={}|{} src={} env={} brr=0x{:04X}",
                        voice_idx, voice.pitch, voice.left_vol, voice.right_vol, voice.source, voice.env, voice.sample_addr);
            }
            DEBUG_CYCLE_COUNT += 1;
        }
    }
    
    // Actualizar DSP sin generar audio
    for voice_idx in 0..8 {
        emulator.dsp.update_adsr(voice_idx);
    }
}

// Estructura para manejar el pitch y posición en samples (estilo ZXTune)
struct VoicePitchState {
    interp_pos: u32,  // Posición de interpolación como ZXTune
    block_sample_index: usize,
    needs_new_block: bool,
}

static mut VOICE_PITCH_STATES: [VoicePitchState; 8] = [
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
    VoicePitchState { interp_pos: 0, block_sample_index: 0, needs_new_block: true },
];

fn get_brr_block(dsp: &Dsp, voice_idx: usize, spc_data: &[u8]) -> Result<[u8; 9], &'static str> {
    let voice = &dsp.voices[voice_idx];
    let sample_addr = voice.sample_addr as usize;
    
    // Los datos BRR están en el archivo SPC después de la RAM (offset 0x100)
    // sample_addr es la dirección relativa dentro del espacio de 64KB
    // Pero los datos reales están en el archivo SPC original
    let file_offset = 0x100 + sample_addr;
    
    if file_offset + 8 >= spc_data.len() {
        return Err("BRR address out of bounds in SPC file");
    }
    
    let mut block = [0u8; 9];
    for i in 0..9 {
        if file_offset + i < spc_data.len() {
            block[i] = spc_data[file_offset + i];
        }
    }
    
    // DEBUG: Verificar si obtenemos datos BRR reales del archivo
    if voice_idx == 0 {
        static mut FIRST_CALL: bool = true;
        unsafe {
            if FIRST_CALL {
                eprintln!("FIRST BRR READ: V{} addr=0x{:04X} -> file_offset=0x{:04X} = [{:02X} {:02X} {:02X} {:02X}]", 
                         voice_idx, sample_addr, file_offset, 
                         block[0], block[1], block[2], block[3]);
                FIRST_CALL = false;
            }
        }
    }
    
    Ok(block)
}


fn get_next_brr_sample(dsp: &mut Dsp, voice_idx: usize, ram: &[u8]) -> i16 {
    unsafe {
        let pitch_state = &mut VOICE_PITCH_STATES[voice_idx];
        
        // Si necesitamos un nuevo bloque BRR, decodificarlo
        if pitch_state.needs_new_block {
            let sample_addr = dsp.voices[voice_idx].sample_addr + dsp.voices[voice_idx].sample_pos as u16;
            
            // Verificar que la dirección esté en rango válido
            if sample_addr as usize + 8 < ram.len() {
                let brr_block = &ram[sample_addr as usize..sample_addr as usize + 9];
                // Old BRR decoder - now using ZXTune implementation in DSP
                // let decoded_block = dsp.decode_brr_block(voice_idx, brr_block);
                // TODO: Remove old BRR decoding code
                
                // Verificar si es el final de la muestra (bit END en header)
                let header = brr_block[0];
                if (header & 0x01) != 0 {
                    // END bit set - loop o parar
                    if (header & 0x02) != 0 {
                        // LOOP bit set - volver al inicio
                        dsp.voices[voice_idx].sample_pos = 0;
                    } else {
                        // Parar la voz
                        dsp.voices[voice_idx].key_on = false;
                        return 0;
                    }
                } else {
                    // Avanzar al siguiente bloque (9 bytes)
                    dsp.voices[voice_idx].sample_pos += 9;
                }
            }
            
            pitch_state.needs_new_block = false;
            pitch_state.block_sample_index = 0;
        }
        
        // Obtener el sample actual del bloque decodificado
        let current_sample = dsp.voices[voice_idx].decoded_block[pitch_state.block_sample_index] as i16;
        
        // Aplicar pitch estilo ZXTune
        let pitch = dsp.voices[voice_idx].pitch as u32 & 0x3FFF;
        let old_pos = pitch_state.interp_pos;
        let mut interp_pos = (old_pos & 0x3FFF) + pitch;
        if interp_pos > 0x7FFF {
            interp_pos = 0x7FFF;
        }
        pitch_state.interp_pos = interp_pos;
        
        // Debug temporal para ver valores de interpolación
        static mut DEBUG_INTERP_COUNT: usize = 0;
        unsafe {
            DEBUG_INTERP_COUNT += 1;
            if DEBUG_INTERP_COUNT % 10000 == 0 && voice_idx == 0 {
                println!("🔍 V0 INTERP: old_pos=0x{:04X}, new_pos=0x{:04X}, block_idx={}, needs_new={}", 
                        old_pos, interp_pos, pitch_state.block_sample_index, pitch_state.needs_new_block);
            }
        }
        
        // BRR decode si es necesario (como ZXTune)
        if old_pos >= 0x4000 {
            pitch_state.block_sample_index += 1;
            
            // Si hemos procesado todos los 12 samples del bloque, necesitamos uno nuevo
            if pitch_state.block_sample_index >= 12 {
                pitch_state.needs_new_block = true;
            }
        }
        
        current_sample
    }
}

pub fn render_audio(emulator: &mut Spc700Emulator, buffer: &mut [f32]) {
    // ✨ HÍBRIDO: Dejar que CPU active voces, pero forzar después de timeout
    static mut SAMPLE_COUNTER: usize = 0;
    static mut VOICE_FORCED: bool = false;
    
    unsafe {
        SAMPLE_COUNTER += buffer.len();
        
        // Si después de 2 segundos no hay voces activas, forzar como backup
        if SAMPLE_COUNTER > 88200 && !VOICE_FORCED { // 2 segundos a 44.1kHz
            let voices_active = emulator.dsp_registers[0x4C] != 0;
            if !voices_active {
                println!("🔄 TIMEOUT: Forzando voces después de 2s sin activación natural");
                emulator.dsp_registers[0x4C] = 0x0F; // Backup activation
                println!("🔍 FORCED: KEY_ON register = 0x{:02X}", emulator.dsp_registers[0x4C]);
                VOICE_FORCED = true;
            }
        }
    }
    
    // Persistir voces forzadas (evitar que CPU las desactive)
    unsafe {
        if VOICE_FORCED {
            emulator.dsp_registers[0x4C] = 0x0F; // Mantener forzado
        }
    }
    
    // Actualizar DSP con los registros actuales
    emulator.dsp.update_dsp_voices(&emulator.dsp_registers, &emulator.ram);
    
    // KON delay is updated per sample in the loop below
    
    // Permitir que las voces del SPC se activen naturalmente
    static mut SAMPLE_COUNT: usize = 0;
    unsafe {
        SAMPLE_COUNT += 1;
        if SAMPLE_COUNT == 1 {
            println!("🎵 Reproduciendo Chrono Trigger con BRR real");
    
    // Habilitar debugging
    emulator.enable_debug();
            for i in 0..8 {
                if emulator.dsp.voices[i].key_on {
                    println!("🎼 Voz {} activa: pitch={}, vol={}|{}, source={}", 
                             i, emulator.dsp.voices[i].pitch, emulator.dsp.voices[i].left_vol, 
                             emulator.dsp.voices[i].right_vol, emulator.dsp.voices[i].source);
                }
            }
        }
        
        // Detectar cuando se activen nuevas voces
        if SAMPLE_COUNT % 22050 == 0 && SAMPLE_COUNT > 22050 {
            let mut active_voices = 0;
            println!("🎶 Estado de voces:");
            for i in 0..8 {
                if emulator.dsp.voices[i].key_on {
                    active_voices += 1;
                    let voice = &emulator.dsp.voices[i];
                    let source = voice.source;
                    let original_pitch = voice.pitch as f32;
                    let (adjusted_pitch, instrument_type) = if source >= 30 && original_pitch < 3000.0 {
                        (original_pitch / 2.0, "🥁PERCUSIÓN")
                    } else if original_pitch > 8000.0 {
                        (original_pitch / 32.0, "🎵MELÓDICO")
                    } else if original_pitch > 4000.0 {
                        (original_pitch / 16.0, "🎵MELÓDICO")
                    } else {
                        (original_pitch / 8.0, "🎵MELÓDICO")
                    };
                    println!("   Voz {}: {} pitch={}→{:.0}, vol={}|{}, src={}", 
                             i, instrument_type, voice.pitch, adjusted_pitch, voice.left_vol, voice.right_vol, source);
                }
            }
            println!("🎵 Total: {} voces activas", active_voices);
        }
        
        // Debug simple
        if SAMPLE_COUNT == 5000 {
            println!("📊 Audio stream funcionando - 5000 samples procesados");
        }
    }
    
    // Generar audio para cada sample en el buffer
    for sample in buffer.iter_mut() {
        // Update KON delay for all voices EVERY SAMPLE (like ZXTune DSP::run)
        emulator.dsp.update_kon_delay();
        
        // Ejecutar CPU según timing correcto de ZXTune (1-2 cycles por sample)
        for _ in 0..2 {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                emulator.execute_cycle();
            }));
            if result.is_err() {
                println!("❌ Error/Loop detectado en CPU");
                break;
            }
        }
        
        // Cada 32000 samples (1 segundo aprox), imprimir debug info
        static mut DEBUG_COUNTER: usize = 0;
        static mut AUDIO_DEBUG_COUNTER: usize = 0;
        unsafe {
            DEBUG_COUNTER += 1;
            AUDIO_DEBUG_COUNTER += 1;
            
            if DEBUG_COUNTER % 32000 == 0 {
                let counter_val = DEBUG_COUNTER;
                println!("🔍 Debug info after {} samples:", counter_val);
                emulator.print_debug_info();
                emulator.clear_debug();
            }
            
            // Debug específico de audio cada 1000 samples (más frecuente para debug)
            if AUDIO_DEBUG_COUNTER % 1000 == 0 {
                let mut total_voices = 0;
                let mut brr_working = 0;
                println!("🎵 AUDIO DEBUG ({}k samples):", AUDIO_DEBUG_COUNTER / 1000);
                for i in 0..8 {
                    if emulator.dsp.voices[i].key_on {
                        total_voices += 1;
                        let voice = &emulator.dsp.voices[i];
                        let sample_addr = voice.sample_addr + voice.sample_pos as u16;
                        let brr_test = if sample_addr as usize + 8 < emulator.ram.len() {
                            brr_working += 1;
                            "✅"
                        } else {
                            "❌"
                        };
                        // Verificar contenido de la dirección BRR
                        let brr_data = if sample_addr as usize + 8 < emulator.ram.len() {
                            format!("BRR: {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X}", 
                                   emulator.ram[sample_addr as usize], emulator.ram[sample_addr as usize + 1],
                                   emulator.ram[sample_addr as usize + 2], emulator.ram[sample_addr as usize + 3],
                                   emulator.ram[sample_addr as usize + 4], emulator.ram[sample_addr as usize + 5],
                                   emulator.ram[sample_addr as usize + 6], emulator.ram[sample_addr as usize + 7],
                                   emulator.ram[sample_addr as usize + 8])
                        } else {
                            "BRR: DIRECCIÓN INVÁLIDA".to_string()
                        };
                        println!("   V{}: {} pitch={}, vol={}|{}, src={}, addr=0x{:04X}, pos={}", 
                                i, brr_test, voice.pitch, voice.left_vol, voice.right_vol, 
                                voice.source, sample_addr, voice.sample_pos);
                        
                        // DEBUG CRÍTICO: Mostrar estado ADSR
                        println!("        ADSR: state={:?}, level={}, adsr1=0x{:02X}, adsr2=0x{:02X}", 
                                voice.adsr_state, voice.adsr_level, voice.adsr1, voice.adsr2);
                        
                        println!("        {}", brr_data);
                    }
                }
                println!("   Total: {} voces activas, {} con BRR válido", total_voices, brr_working);
            }
        }
        
        let mut mixed_sample = 0.0f32;
        
        // Debug de valores de sample cada 16000 samples
        static mut SAMPLE_DEBUG_COUNTER: usize = 0;
        static mut LAST_MIXED_SAMPLES: [f32; 10] = [0.0; 10];
        static mut SAMPLE_IDX: usize = 0;
        
        // Debug output equivalente a ZXTune - solo primeras 4 voces y primeros 100 ciclos
        static mut DEBUG_CYCLE_COUNT: usize = 0;
        unsafe {
            if DEBUG_CYCLE_COUNT < 100 {
                for voice_idx in 0..4 {
                    let voice = &emulator.dsp.voices[voice_idx];
                    println!("🎵 NUESTRO VOICE V{}: pitch=0x{:04X} vol={}|{} src={} env={} brr=0x{:04X}",
                            voice_idx, voice.pitch, voice.left_vol, voice.right_vol, voice.source, voice.env, voice.sample_addr);
                }
                DEBUG_CYCLE_COUNT += 1;
            }
        }
        
        // Actualizar DSP una vez por frame (como ZXTune)
        emulator.dsp.update_dsp_voices(&emulator.dsp_registers, &emulator.ram);
        
        // Mezclar todas las voces
        for voice_idx in 0..8 {
            // Actualizar ADSR
            emulator.dsp.update_adsr(voice_idx);
            
            // DEBUG: Verificar si alguna voz está activa
            static mut DEBUG_ONCE: bool = false;
            unsafe {
                if !DEBUG_ONCE && SAMPLE_COUNT > 10000 {
                    eprintln!("VOICE STATUS CHECK:");
                    for i in 0..8 {
                        eprintln!("  V{}: key_on={}, adsr_level={}, kon_delay={}", 
                                i, emulator.dsp.voices[i].key_on, 
                                emulator.dsp.voices[i].adsr_level, 
                                emulator.dsp.voices[i].kon_delay);
                    }
                    DEBUG_ONCE = true;
                }
            }
            
            // DEBUG: Verificar estado de voces
            static mut VOICE_DEBUG: u32 = 0;
            unsafe {
                VOICE_DEBUG += 1;
                if VOICE_DEBUG % 44100 == 0 && voice_idx < 4 {
                    let voice = &emulator.dsp.voices[voice_idx];
                    eprintln!("VOICE STATE V{}: key_on={}, kon_delay={}, env={}, pitch=0x{:04X}", 
                             voice_idx, voice.key_on, voice.kon_delay, voice.adsr_level, voice.pitch);
                }
            }
            
            // Solo procesar voces que están activas (probemos sin restricción de kon_delay)
            if emulator.dsp.voices[voice_idx].key_on {
                // FORZAR: Llenar buffer de samples siempre (test)
                if true {
                    // Decodificar nuevo bloque BRR al buffer
                    let brr_block = match get_brr_block(&emulator.dsp, voice_idx, &emulator.spc_file_data) {
                        Ok(block) => {
                            if voice_idx < 4 {
                                eprintln!("BUFFER FILL V{}: addr=0x{:04X}, block=[{:02X} {:02X} {:02X} {:02X} ...]", 
                                        voice_idx, emulator.dsp.voices[voice_idx].sample_addr, 
                                        block[0], block[1], block[2], block[3]);
                            }
                            block
                        },
                        Err(e) => {
                            if voice_idx < 4 {
                                println!("❌ BRR ERROR V{}: {}", voice_idx, e);
                            }
                            [0u8; 9] // Block vacío si hay error
                        }
                    };
                    
                    // Old BRR decoder - now using ZXTune implementation in DSP
                    // let decoded_samples = emulator.dsp.decode_brr_block(voice_idx, &brr_block);
                    // TODO: Remove old BRR decoding code
                    
                    // Debug output removed - using ZXTune BRR decoder now
                    // if voice_idx < 4 {
                    //     eprintln!("DECODED V{}: [{} {} {} {} ...]", voice_idx,
                    //             decoded_samples[0], decoded_samples[1], decoded_samples[2], decoded_samples[3]);
                    // }
                }
                
                // Usar sistema de interpolación Gaussian como ZXTune
                let (env, pitch, left_vol, right_vol) = {
                    let voice = &emulator.dsp.voices[voice_idx];
                    (voice.adsr_level, voice.pitch, voice.left_vol, voice.right_vol)
                };
                
                // Generar sample usando interpolación Gaussian
                let gaussian_output = emulator.dsp.render_voice(voice_idx, &emulator.ram, &emulator.dsp_registers);
                
                // Aplicar volúmenes L/R como ZXTune
                let left_vol = left_vol as i8 as f32 / 127.0;
                let right_vol = right_vol as i8 as f32 / 127.0;
                
                // Convertir sample a float y aplicar volumen (promedio L/R para mono)
                let sample_value = (gaussian_output as f32 / 32768.0) * ((left_vol + right_vol) / 2.0) * 0.5;
                
                // DEBUG: Verificar samples finales
                static mut FINAL_DEBUG: u32 = 0;
                unsafe {
                    FINAL_DEBUG += 1;
                    if FINAL_DEBUG % 44100 == 0 && voice_idx < 4 && sample_value.abs() > 0.001 {
                        eprintln!("FINAL V{}: gaussian={}, sample_value={:.6}, vol={}|{}", 
                                 voice_idx, gaussian_output, sample_value, left_vol, right_vol);
                    }
                }
                
                mixed_sample += sample_value;
                
                // FALLBACK: Si no hay sample_value, generar ruido de test
                if sample_value.abs() < 0.001 && voice_idx == 0 {
                    unsafe {
                        static mut TEST_COUNTER: u32 = 0;
                        TEST_COUNTER += 1;
                        if TEST_COUNTER % 1000 == 0 {
                            mixed_sample += 0.01; // Ruido de test muy bajo
                        }
                    }
                }
                
                // Debug del nuevo sistema Gaussian
                unsafe {
                    let count = SAMPLE_COUNT;
                    if count % 22050 == 0 && voice_idx < 4 {
                        println!("🎵 V{}: gaussian_out={}, env={}, pitch=0x{:04X}, vol={}|{}", 
                                voice_idx, gaussian_output, env, pitch, left_vol, right_vol);
                    }
                }
            }
        }
        
        // Debug de valores finales
        unsafe {
            SAMPLE_DEBUG_COUNTER += 1;
            LAST_MIXED_SAMPLES[SAMPLE_IDX] = mixed_sample;
            SAMPLE_IDX = (SAMPLE_IDX + 1) % 10;
            
            if SAMPLE_DEBUG_COUNTER % 16000 == 0 {
                println!("🔊 SAMPLE VALUES ({}k samples):", SAMPLE_DEBUG_COUNTER / 1000);
                println!("   mixed_sample = {:.6}", mixed_sample);
                print!("   últimos 10 samples: ");
                for i in 0..10 {
                    print!("{:.3} ", LAST_MIXED_SAMPLES[i]);
                }
                println!();
                
                let mut non_zero_count = 0;
                for i in 0..10 {
                    if LAST_MIXED_SAMPLES[i].abs() > 0.001 {
                        non_zero_count += 1;
                    }
                }
                println!("   {} de 10 samples son no-cero", non_zero_count);
            }
        }
        
        // Aplicar efectos DSP (echo/reverb) según ZXTune
        let left_sample = (mixed_sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
        let right_sample = left_sample; // Por ahora mono -> stereo
        
        let (processed_left, processed_right) = emulator.dsp.process_echo(left_sample, right_sample);
        
        // Convertir de vuelta a float y mezclar L/R
        let processed_sample = ((processed_left as f32 + processed_right as f32) / 2.0) / 32767.0;
        
        // Aplicar limitación y conversión
        *sample = processed_sample.clamp(-1.0, 1.0);
        
        // (Análisis de frecuencia removido para evitar problemas de static mut)
    }
    
    // Análisis muy básico de la señal cada segundo
    unsafe {
        if SAMPLE_COUNT % 22050 == 0 && SAMPLE_COUNT > 22050 { // Cada medio segundo
            println!("🔊 ANÁLISIS: El pitido que escuchas viene de...");
            
            for i in 0..8 {
                if emulator.dsp.voices[i].key_on {
                    let voice = &emulator.dsp.voices[i];
                    
                    // Probar diferentes fórmulas de conversión de pitch
                    let freq1 = (voice.pitch as f32 / 8192.0) * 32000.0; // Fórmula actual
                    let freq2 = voice.pitch as f32 * 7.8125; // Fórmula alternativa común
                    let freq3 = voice.pitch as f32 / 4.0; // Otra fórmula
                    
                    println!("🎼 Voz {}: pitch={}, vol={}|{}", i, voice.pitch, voice.left_vol, voice.right_vol);
                    println!("   Frecuencias posibles: {:.0}Hz | {:.0}Hz | {:.0}Hz", freq1, freq2, freq3);
                    println!("   Notas posibles: {} | {} | {}", 
                             frequency_to_note(freq1), frequency_to_note(freq2), frequency_to_note(freq3));
                    
                    // Info de BRR
                    println!("   BRR: source={}, sample_addr=0x{:04X}, sample_pos={}", 
                             voice.source, voice.sample_addr, voice.sample_pos);
                }
            }
        }
    }
    
    // ✨ Synchronize timers at end of audio buffer (like ZXTune)
    emulator.end_frame(buffer.len());
}

use std::sync::{Arc, Mutex, mpsc};
use std::panic;

// Función de análisis de frecuencias simplificada

fn frequency_to_note(freq: f32) -> String {
    if freq < 50.0 { return "Muy grave".to_string(); }
    if freq > 4000.0 { return "Muy agudo".to_string(); }
    
    // Calcular nota musical basada en A4 = 440Hz
    let a4 = 440.0;
    let semitones_from_a4 = 12.0 * (freq / a4).log2();
    let semitone = (semitones_from_a4.round() as i32) % 12;
    let octave = 4 + (semitones_from_a4 / 12.0).floor() as i32;
    
    let note_names = ["A", "A#", "B", "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#"];
    let note_index = ((semitone + 12) % 12) as usize;
    
    format!("{}{} ({:.1}Hz)", note_names[note_index], octave, freq)
}

// Variables para análisis simplificado

pub fn setup_audio_stream(emulator: Arc<Mutex<Spc700Emulator>>) -> anyhow::Result<()> {
    let (tx, rx) = mpsc::channel();

    let host = cpal::default_host();
    let device = host.default_output_device().context("No se encontró dispositivo de salida de audio")?;
    let config = device.default_output_config()?.into();
    
    let err_tx = tx.clone();

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut emulator_guard = emulator.lock().unwrap();
            let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
                render_audio(&mut emulator_guard, data);
            }));

            if result.is_err() {
                let _ = tx.send(());
            }
        },
        move |err| {
            eprintln!("Error en el stream de audio: {}", err);
            let _ = err_tx.send(());
        },
        None
    )?;
    
    stream.play()?;
    
    println!("Emulando... el programa terminará cuando encuentre un opcode no implementado o haya un error.");
    
    // Esperar a que el hilo de audio envíe una señal de pánico o error
    rx.recv().context("El hilo de audio se cerró inesperadamente")?;

    Ok(())
}
