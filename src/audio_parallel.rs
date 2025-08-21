use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use anyhow::Context;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
// use cpal::{Sample, SampleFormat};

use crate::spc700::Spc700Emulator;

// Lock-free audio buffer using a ring buffer
const AUDIO_BUFFER_SIZE: usize = 8192; // Power of 2 for efficient wrapping

pub struct AudioBuffer {
    buffer: [f32; AUDIO_BUFFER_SIZE],
    write_pos: std::sync::atomic::AtomicUsize,
    read_pos: std::sync::atomic::AtomicUsize,
}

impl AudioBuffer {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; AUDIO_BUFFER_SIZE],
            write_pos: std::sync::atomic::AtomicUsize::new(0),
            read_pos: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    // Write samples to the buffer (called by CPU thread)
    pub fn write_samples(&self, samples: &[f32]) -> bool {
        let mut write_pos = self.write_pos.load(Ordering::Acquire);
        let read_pos = self.read_pos.load(Ordering::Acquire);
        
        for &sample in samples {
            let next_write = (write_pos + 1) % AUDIO_BUFFER_SIZE;
            
            // Check if buffer is full
            if next_write == read_pos {
                return false; // Buffer full, drop samples
            }
            
            // This is safe because we ensure no concurrent access to the same index
            unsafe {
                let ptr = self.buffer.as_ptr().add(write_pos) as *mut f32;
                std::ptr::write_volatile(ptr, sample);
            }
            
            write_pos = next_write;
        }
        
        self.write_pos.store(write_pos, Ordering::Release);
        true
    }

    // Read samples from the buffer (called by audio thread)
    pub fn read_samples(&self, output: &mut [f32]) -> usize {
        let mut read_pos = self.read_pos.load(Ordering::Acquire);
        let write_pos = self.write_pos.load(Ordering::Acquire);
        let mut samples_read = 0;
        
        for out_sample in output.iter_mut() {
            if read_pos == write_pos {
                // Buffer empty, fill with silence
                *out_sample = 0.0;
            } else {
                unsafe {
                    let ptr = self.buffer.as_ptr().add(read_pos);
                    *out_sample = std::ptr::read_volatile(ptr);
                }
                read_pos = (read_pos + 1) % AUDIO_BUFFER_SIZE;
                samples_read += 1;
            }
        }
        
        self.read_pos.store(read_pos, Ordering::Release);
        samples_read
    }

    // Get available space for writing
    pub fn available_write_space(&self) -> usize {
        let write_pos = self.write_pos.load(Ordering::Acquire);
        let read_pos = self.read_pos.load(Ordering::Acquire);
        
        if write_pos >= read_pos {
            AUDIO_BUFFER_SIZE - 1 - (write_pos - read_pos)
        } else {
            read_pos - write_pos - 1
        }
    }
}

// CPU emulation thread
pub fn run_cpu_thread(
    mut emulator: Spc700Emulator,
    audio_buffer: Arc<AudioBuffer>,
    running: Arc<AtomicBool>,
) {
    println!("🖥️  CPU thread started");
    println!("🚀 CRITICAL: run_cpu_thread() function entered successfully");
    
    // ZXTune timing constants - EXACT values from reference implementation
    let spc_cpu_clock = 1024000;       // SPC700 CPU runs at exactly 1.024 MHz
    let spc_dsp_sample_rate = 32000;   // DSP generates samples at exactly 32 kHz  
    let cpu_cycles_per_sample = 32;    // Exactly 32 CPU cycles per stereo sample pair
    let output_sample_rate = 44100.0;  // Target output rate for CPAL
    
    // Calculate frame parameters based on ZXTune timing
    let dsp_samples_per_frame = 128;   // Reduce to fix x2 speed issue  
    let cpu_cycles_per_frame = dsp_samples_per_frame * cpu_cycles_per_sample;
    
    // Calculate frame timing for real-time processing
    let frame_duration = Duration::from_nanos((1_000_000_000.0 / spc_dsp_sample_rate as f64 * dsp_samples_per_frame as f64) as u64);
    
    // Audio buffer for DSP samples (at 32kHz)
    let mut dsp_samples = Vec::with_capacity(dsp_samples_per_frame * 2); // Stereo
    
    // Resampling ratio from 32kHz to 44.1kHz
    let resample_ratio = output_sample_rate / spc_dsp_sample_rate as f32;
    let output_samples_per_frame = (dsp_samples_per_frame as f32 * resample_ratio) as usize;
    let mut output_samples = Vec::with_capacity(output_samples_per_frame * 2);
    
    static mut CPU_FRAME_COUNT: u32 = 0;
    
    while running.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        
        // Debug CPU thread activity
        unsafe {
            CPU_FRAME_COUNT += 1;
            if CPU_FRAME_COUNT % 1000 == 0 {
                let count = CPU_FRAME_COUNT;
                println!("⚡ CPU THREAD: Processing frame #{}", count);
            }
        }
        
        // Generate DSP samples at 32kHz - exactly like ZXTune
        dsp_samples.clear();
        
        // Generate DSP samples: 1 sample per 32 CPU cycles (ZXTune timing)
        for _ in 0..dsp_samples_per_frame {
            // Execute 32 CPU cycles per DSP sample (ZXTune interleaving)
            for _ in 0..cpu_cycles_per_sample {
                if !running.load(Ordering::Relaxed) {
                    break;
                }
                emulator.execute_cycle();
            }
            
            // Update DSP counter for ADSR timing (critical!)
            emulator.dsp.update_counter();
            
            // DSP loop running normally
            
            let mut left_mixed = 0i32;
            let mut right_mixed = 0i32;
            
            // Mix all voices using proper DSP rendering
            static mut VOICE_LOOP_COUNT: u32 = 0;
            unsafe {
                VOICE_LOOP_COUNT += 1;
                if VOICE_LOOP_COUNT % 1000 == 0 {
                    let count = VOICE_LOOP_COUNT;
                    println!("🔥 VOICE LOOP: Starting voice rendering loop #{}", count);
                }
            }
            
            for voice_idx in 0..8 {
                // Voice processing
                
                let voice_output = emulator.dsp.render_voice(voice_idx, &emulator.ram, &emulator.dsp_registers);
                
                if voice_output != 0 {
                    let voice = &emulator.dsp.voices[voice_idx];
                    
                    // Apply volumes exactly like ZXTune: output * v->volume[0/1]
                    let left_output = (voice_output as i32) * (voice.left_vol as i8 as i32);
                    let right_output = (voice_output as i32) * (voice.right_vol as i8 as i32);
                    
                    left_mixed += left_output;
                    right_mixed += right_output;
                }
            }
            
            // Convert to float samples (32kHz DSP output) - aumentar ganancia para test
            let left_sample = (left_mixed as f32) / (32768.0 * 127.0) * 5.0;  // ¡10x más ganancia!
            let right_sample = (right_mixed as f32) / (32768.0 * 127.0) * 5.0;
            
            dsp_samples.push(left_sample.clamp(-1.0, 1.0));
            dsp_samples.push(right_sample.clamp(-1.0, 1.0));
        }
        
        // Simple nearest-neighbor resampling from 32kHz to 44.1kHz
        output_samples.clear();
        for i in 0..output_samples_per_frame {
            let src_index = ((i as f32 / resample_ratio) as usize * 2).min((dsp_samples.len() - 2) & !1);
            output_samples.push(dsp_samples[src_index]);     // Left
            output_samples.push(dsp_samples[src_index + 1]); // Right
        }
        
        // Debug: verificar samples ocasionalmente
        static mut DEBUG_COUNT: u32 = 0;
        unsafe {
            DEBUG_COUNT += 1;
            let count = DEBUG_COUNT;
            if count % 1000 == 0 {
                let non_zero_samples = output_samples.iter().filter(|&&x| x.abs() > 0.001).count();
                if non_zero_samples > 0 {
                    println!("🔊 Frame {}: {} non-zero samples (max: {:.3})", count, non_zero_samples, 
                            output_samples.iter().map(|x| x.abs()).fold(0.0, f32::max));
                }
            }
        }
        
        // Write resampled output to lock-free buffer
        if !audio_buffer.write_samples(&output_samples) {
            // Buffer full - this is normal if audio thread is slower
            static mut BUFFER_FULL_COUNT: u32 = 0;
            unsafe {
                BUFFER_FULL_COUNT += 1;
                if BUFFER_FULL_COUNT % 100 == 0 {
                    let count = BUFFER_FULL_COUNT;
                    eprintln!("⚠️  Audio buffer full {} times", count);
                }
            }
        }
        
        // ✨ Synchronize timers at end of frame (like ZXTune)
        emulator.end_frame(dsp_samples_per_frame);
        
        // Timing control to maintain steady framerate
        let elapsed = frame_start.elapsed();
        if elapsed < frame_duration {
            thread::sleep(frame_duration - elapsed);
        }
    }
    
    println!("🖥️  CPU thread stopped");
}

// Audio callback function
fn audio_callback(
    data: &mut [f32],
    audio_buffer: &AudioBuffer,
) {
    let samples_read = audio_buffer.read_samples(data);
    
    // Debug info (very occasional)
    static mut CALLBACK_COUNT: u32 = 0;
    unsafe {
        CALLBACK_COUNT += 1;
        if CALLBACK_COUNT % 5000 == 0 {
            let count = CALLBACK_COUNT;
            eprintln!("🔊 Audio callback #{}: requested={}, read={}", 
                     count, data.len(), samples_read);
        }
    }
}

pub fn setup_audio_stream_parallel(emulator: Spc700Emulator) -> anyhow::Result<()> {
    let host = cpal::default_host();
    let device = host.default_output_device().context("No audio output device found")?;
    let default_config = device.default_output_config()?;
    
    println!("🔊 PARALLEL AUDIO CONFIG:");
    println!("   Device: {:?}", device.name().unwrap_or("Unknown".to_string()));
    println!("   Sample rate: {:?}", default_config.sample_rate());
    println!("   Channels: {:?}", default_config.channels());
    println!("   Sample format: {:?}", default_config.sample_format());
    
    let config = default_config.into();
    
    // Create shared audio buffer
    let audio_buffer = Arc::new(AudioBuffer::new());
    let audio_buffer_clone = audio_buffer.clone();
    
    // Create running flag
    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();
    
    // Start CPU thread with explicit error handling
    println!("🎯 ABOUT TO SPAWN CPU THREAD");
    let cpu_thread = std::thread::Builder::new()
        .name("spc_cpu_thread".to_string())
        .spawn(move || {
            println!("🎯 INSIDE THREAD CLOSURE - THREAD IS RUNNING!");
            println!("🎯 About to call simple test WITHOUT emulator");
            
            // Simple test WITHOUT emulator move
            for i in 0..5 {
                println!("🎯 Thread loop iteration {}", i);
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            
            println!("🎯 Simple test completed - emulator move issue suspected");
            // Temporarily comment out run_cpu_thread to isolate the move issue
            // run_cpu_thread(emulator, audio_buffer_clone, running_clone);
        })
        .expect("Failed to spawn CPU thread");
    println!("🎯 CPU THREAD SPAWNED SUCCESSFULLY");
    
    // Give thread time to start
    std::thread::sleep(std::time::Duration::from_millis(100));
    println!("🎯 AFTER SLEEP - thread should have started");
    
    // Setup audio stream
    let (tx, rx) = mpsc::channel();
    let err_tx = tx.clone();
    
    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
            audio_callback(data, &audio_buffer);
        },
        move |err| {
            eprintln!("Audio stream error: {}", err);
            let _ = err_tx.send(());
        },
        None
    )?;

    stream.play()?;
    println!("🎵 Parallel audio stream started - press Ctrl+C to stop");
    
    // Wait for user interruption or error
    ctrlc::set_handler({
        let running = running.clone();
        move || {
            println!("\n🛑 Stopping...");
            running.store(false, Ordering::Relaxed);
        }
    }).context("Error setting Ctrl+C handler")?;
    
    // Wait for error or user interruption
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(_) => println!("Audio stream error occurred"),
        Err(_) => {
            running.store(false, Ordering::Relaxed);
            println!("Timeout or user interruption");
        }
    }
    
    // Wait for CPU thread to finish
    cpu_thread.join().expect("CPU thread panicked");
    
    Ok(())
}