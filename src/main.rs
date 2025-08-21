mod spc;
mod dsp;
mod spc700;
mod audio;
mod audio_simple;
mod audio_parallel;
mod test_spc700;
mod debug_opcodes;
mod debug_spc_load;
mod debug_audio_comparison;

use anyhow::Result;
use clap::Parser;
use crate::spc::SpcFile;
use crate::spc700::Spc700Emulator;
use crate::audio::setup_audio_stream;
use crate::audio_simple::setup_audio_stream_simple;
use crate::audio_parallel::setup_audio_stream_parallel;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// The SPC file to play
    path: String,
    /// Skip audio output (debug mode)
    #[arg(long)]
    no_audio: bool,
    /// Use simplified audio processing
    #[arg(long)]
    simple: bool,
    /// Use parallel CPU/audio threads
    #[arg(long)]
    parallel: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match SpcFile::from_file(&cli.path) {
        Ok(spc) => {
            spc.print_info();
            
            use std::sync::{Arc, Mutex};

            let emulator = Arc::new(Mutex::new(Spc700Emulator::new()));
            emulator.lock().unwrap().load_spc(&spc);
            
            // Ejecutar test de debug específico
            crate::debug_spc_load::debug_spc_load_test();
            
            // Ejecutar comparación de audio
            crate::debug_audio_comparison::debug_audio_comparison();
            
            println!("Archivo SPC cargado correctamente");

            if !cli.no_audio {
                if cli.parallel {
                    let emulator = emulator.lock().unwrap().clone();
                    setup_audio_stream_parallel(emulator)?;
                } else if cli.simple {
                    setup_audio_stream_simple(emulator.clone())?;
                } else {
                    setup_audio_stream(emulator.clone())?;
                }
            } else {
                println!("Emulando... (modo debug sin audio)");
                // Ejecutar algunas instrucciones para debug y DSP
                let mut emulator = emulator.lock().unwrap();
                
                // Simulate audio frames (like real playback)
                println!("🚀 Starting frame simulation...");
                for frame in 0..100 {
                    println!("🎬 Starting frame {}", frame);
                    // Execute cycles for one audio frame (512 samples at 32 cycles/sample = 16384 cycles)
                    let cycles_per_frame = 16384;
                    for cycle in 0..cycles_per_frame {
                        emulator.execute_cycle();
                        
                        if cycle % 5000 == 0 {
                            println!("Frame {}, Cycle {}: PC=0x{:04X}, A=0x{:02X}, X=0x{:02X}, Y=0x{:02X}", 
                                    frame, cycle, emulator.pc, emulator.a, emulator.x, emulator.y);
                        }
                    }
                    
                    // Synchronize timers at end of frame (like ZXTune)
                    emulator.end_frame(512); // 512 samples per frame
                    
                    // Ejecutar DSP también para debug comparativo
                    crate::audio::render_dsp_debug(&mut emulator);
                    
                    if frame % 10 == 0 {
                        println!("=== Frame {} completed ===", frame);
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("Error al cargar archivo SPC: {}", e);
        }
    }
    
    Ok(())
}