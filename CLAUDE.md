# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a Rust-based SPC (Super Nintendo sound file) player and emulator. The project implements a SPC700 processor emulator with DSP (Digital Signal Processor) for playing Super Nintendo music files.

## Common Commands

### Building and Running
```bash
# Build the project
cargo build

# Build optimized release version
cargo build --release

# Run with an SPC file
cargo run -- /path/to/file.spc
# or with release binary
./target/release/spc /path/to/file.spc
```

### Development Tools
```bash
# Run code analysis tool
cd tools
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
python analisis.py

# Analyze specific files
python analisis.py --file src/spc700.rs src/dsp.rs
```

## Architecture Overview

### Core Components

- **`main.rs`**: Entry point using clap for CLI parsing, loads SPC files and sets up audio streaming
- **`spc.rs`**: SPC file format parser handling SPC headers, ID666 tags, and extended metadata
- **`spc700.rs`**: SPC700 processor emulator with instruction execution and addressing modes
- **`dsp.rs`**: Digital Signal Processor implementing voice synthesis, ADSR envelopes, and BRR sample decoding
- **`audio.rs`**: Audio output using cpal, manages real-time audio streaming and sample mixing

### Key Data Flow

1. SPC file loaded and parsed (`spc.rs:SpcFile::from_file`)
2. Emulator initialized with SPC data (`spc700.rs:Spc700Emulator::load_spc`)
3. Audio stream setup with emulator reference (`audio.rs:setup_audio_stream`)
4. Real-time audio rendering cycles through:
   - CPU instruction execution (`spc700.rs:execute_cycle`)
   - DSP voice updates (`dsp.rs:update_dsp_voices`)
   - Sample decoding and mixing (`audio.rs:render_audio`)

### Memory Layout

- **RAM**: 64KB main memory space (`[u8; 0x10000]`)
- **DSP Registers**: 128 bytes for voice and effect control (`[u8; 128]`)
- **Voices**: 8 independent sound channels with ADSR envelopes
- **Echo Buffer**: 8192 samples for reverb effects

### SPC700 Processor

The emulator implements a subset of SPC700 opcodes including:
- MOV operations (immediate, direct, absolute, indexed)
- ADC arithmetic operations
- Branch instructions (BCC)
- Subroutine calls (CALL/RET)
- Flag operations (CLRC)

### DSP Features

- **Voice Processing**: 8 voices with individual volume, pitch, and envelope controls
- **ADSR Envelopes**: Attack, Decay, Sustain, Release phases
- **BRR Decoding**: Nintendo's Bit Rate Reduction sample compression
- **Echo Effects**: Configurable delay and feedback

## Development Notes

### Code Analysis Tool

The `tools/analisis.py` script provides code structure analysis and is useful for understanding the codebase without consuming excessive tokens. It extracts:
- Function signatures and call patterns
- Struct definitions and implementations
- Module dependencies
- Line number references for navigation

### Audio Implementation

Audio rendering runs in a separate thread using cpal's callback system. The render function:
1. Updates DSP voice states from registers
2. Executes CPU cycles (estimated based on buffer size)
3. Decodes BRR samples for each active voice
4. Applies ADSR envelopes and gain
5. Mixes voices and applies echo effects

### Error Handling

The emulator uses panic-based error handling for unimplemented opcodes, which terminates audio playback. This is intentional for development to identify missing instruction implementations.