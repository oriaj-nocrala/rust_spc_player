use crate::spc700::Spc700Emulator;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use anyhow::Context;
use std::sync::{Arc, Mutex, mpsc};
use std::panic;

pub fn render_audio_simple(emulator: &mut Spc700Emulator, buffer: &mut [f32]) {
    // Update DSP voices from registers  
    emulator.dsp.update_dsp_voices(&emulator.dsp_registers, &emulator.ram);
    
    // Execute CPU cycles for entire buffer (ZXTune style)
    let buffer_len = buffer.len();
    let cycles_per_sample = 32; // 1024000 SPC clock / 32000 sample rate = 32
    for _ in 0..(buffer_len * cycles_per_sample) {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            emulator.execute_cycle();
        }));
        if result.is_err() {
            break;
        }
    }
    
    // Synchronize timers at end of frame (like ZXTune)
    emulator.end_frame(buffer_len);
    
    // Generate audio for each stereo frame in buffer (2 samples per frame)
    for frame in buffer.chunks_exact_mut(2) {
        
        let mut mixed_sample = 0.0f32;
        
        // Mix all voices using proper DSP rendering
        for voice_idx in 0..8 {
            // Render voice using proper Gaussian interpolation and BRR decoding
            let voice_output = emulator.dsp.render_voice(voice_idx, &emulator.ram, &emulator.dsp_registers);
            
            if voice_output != 0 {
                let voice = &emulator.dsp.voices[voice_idx];
                
                // Apply volumes exactly like ZXTune: int l = output * v->volume [0];
                let left_output = (voice_output as i32) * (voice.left_vol as i8 as i32);
                let right_output = (voice_output as i32) * (voice.right_vol as i8 as i32);
                
                // Mix L+R channels for mono output (like ZXTune main_out_l + main_out_r)
                let mixed_output = left_output + right_output;
                
                // Convert to float like ZXTune final output processing
                // Boost volume for testing - should be audible now
                let sample_value = (mixed_output as f32) / (32768.0 * 127.0 * 2.0) * 10.0;
                mixed_sample += sample_value;
            }
        }
        
        // Write stereo samples (L, R) - ZXTune generates actual stereo output
        let clamped_sample = mixed_sample.clamp(-1.0, 1.0);
        frame[0] = clamped_sample; // Left channel
        frame[1] = clamped_sample; // Right channel (for now, same as left)
    }
}


pub fn setup_audio_stream_simple(emulator: Arc<Mutex<Spc700Emulator>>) -> anyhow::Result<()> {
    let (tx, rx) = mpsc::channel();

    let host = cpal::default_host();
    let device = host.default_output_device().context("No se encontró dispositivo de salida de audio")?;
    let default_config = device.default_output_config()?;
    
    println!("🔊 CPAL AUDIO CONFIG:");
    println!("   Device: {:?}", device.name().unwrap_or("Unknown".to_string()));
    println!("   Sample rate: {:?}", default_config.sample_rate());
    println!("   Channels: {:?}", default_config.channels());
    println!("   Sample format: {:?}", default_config.sample_format());
    println!("   Buffer size: {:?}", default_config.buffer_size());
    
    let config = default_config.into();
    
    let err_tx = tx.clone();

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
            // No debug in audio callback to prevent dropouts
            
            // Try non-blocking lock to prevent audio dropouts
            if let Ok(mut emulator_guard) = emulator.try_lock() {
                let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
                    render_audio_simple(&mut emulator_guard, data);
                }));

                if result.is_err() {
                    let _ = tx.send(());
                }
            } else {
                // If we can't lock, fill with silence to prevent dropouts
                data.fill(0.0);
            }
        },
        move |err| {
            eprintln!("Error en el stream de audio: {}", err);
            let _ = err_tx.send(());
        },
        None
    )?;
    
    stream.play()?;
    
    println!("Audio simple iniciado - presiona Ctrl+C para salir");
    
    // Wait for panic or error
    rx.recv().context("El hilo de audio se cerró inesperadamente")?;

    Ok(())
}