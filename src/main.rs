mod spc;
mod dsp;
mod spc700;
mod audio;

use anyhow::Result;
use clap::Parser;
use crate::spc::SpcFile;
use crate::spc700::Spc700Emulator;
use crate::audio::setup_audio_stream;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// The SPC file to play
    path: String,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match SpcFile::from_file(&cli.path) {
        Ok(spc) => {
            spc.print_info();
            
            let mut emulator = Spc700Emulator::new();
            emulator.load_spc(&spc);
            
            println!("Archivo SPC cargado correctamente");

            setup_audio_stream(emulator)?;
        }
        Err(e) => {
            eprintln!("Error al cargar archivo SPC: {}", e);
        }
    }
    
    Ok(())
}