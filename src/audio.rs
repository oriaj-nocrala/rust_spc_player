use crate::spc700::Spc700Emulator;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use anyhow::Context;

pub fn render_audio(emulator: &mut Spc700Emulator, buffer: &mut [f32]) {
    emulator.dsp.update_dsp_voices(&emulator.dsp_registers);

    let cycles_to_run = buffer.len() * 1024; // Estimación simple
    
    for _ in 0..cycles_to_run {
        emulator.execute_cycle();
    }
    
    for sample in buffer.iter_mut() {
        let mut mixed_sample = 0i16;
        for i in 0..8 {
            let brr_block_address = emulator.dsp.voices[i].source as usize * 9;
            if brr_block_address + 9 > emulator.ram.len() { continue; }
            let brr_block = emulator.ram[brr_block_address..brr_block_address + 9].to_vec();
            let decoded_samples = emulator.dsp.decode_brr_block(i, &brr_block);

            emulator.dsp.update_adsr(i);
            let gain = emulator.dsp.apply_gain(i);
            let amplitude = gain as f32 / 2047.0;
            mixed_sample = mixed_sample.saturating_add((decoded_samples[0] as f32 * amplitude) as i16);
        }

        *sample = emulator.dsp.apply_echo(mixed_sample) as f32 / 32768.0;
    }
}

pub fn setup_audio_stream(mut emulator: Spc700Emulator) -> anyhow::Result<()> {
    let host = cpal::default_host();
    let device = host.default_output_device().context("No se encontró dispositivo de salida de audio")?;
    let config = device.default_output_config()?.into();
    
    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            render_audio(&mut emulator, data);
        },
        |err| eprintln!("Error en el stream de audio: {}", err),
        None
    )?;
    
    stream.play()?;
    
    println!("Reproduciendo... Presiona Ctrl+C para salir.");
    std::thread::sleep(std::time::Duration::from_secs(60));

    Ok(())
}
