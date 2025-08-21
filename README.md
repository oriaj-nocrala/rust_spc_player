
# 🎵 Rust SPC Player

A Rust-based SPC (Super Nintendo sound file) player and emulator inspired by ZXTUNE. This project implements a SPC700 processor emulator with DSP for playing Super Nintendo music files.

> **⚠️ Status: In Development**  
> This project is actively being developed. Core functionality is implemented but still undergoing improvements and testing.

## ✨ Features

- **SPC700 Processor Emulation**: Implements key SPC700 opcodes for sound processing
- **Digital Signal Processor (DSP)**: Voice synthesis with ADSR envelopes and BRR sample decoding
- **Real-time Audio Playback**: Uses `cpal` for cross-platform audio streaming
- **SPC File Parser**: Complete support for SPC headers, ID666 tags, and metadata
- **Echo Effects**: Configurable delay and feedback for realistic sound reproduction

## 🏗️ Architecture

The emulator consists of four main components:

- **`spc700.rs`**: SPC700 CPU emulator with instruction execution
- **`dsp.rs`**: Digital Signal Processor for voice synthesis and effects  
- **`audio.rs`**: Real-time audio streaming and sample mixing
- **`spc.rs`**: SPC file format parsing and loading

## 🚀 Quick Start

### Prerequisites

- **Rust**: Install from [rustup.rs](https://rustup.rs/)

### Building

```bash
git clone https://github.com/oriaj-nocrala/rust_spc_player.git
cd rust_spc_player
cargo build --release
```

### Usage

```bash
# Play an SPC file
cargo run -- ejemplo.spc

# Or use the release binary
./target/release/spc ejemplo.spc
```

### Sample Files

The repository includes `ejemplo.spc` as a test file to verify functionality.

## 🛠️ Development Tools

### Code Analysis

Use the included Python analysis tool for development:

```bash
cd tools
python3 -m venv venv
source venv/bin/activate  # On Windows: venv\Scripts\activate
pip install -r requirements.txt
python analisis.py
```

This generates a high-level overview of the codebase structure, useful for understanding the project without consuming excessive resources.

## 🎯 Current Implementation Status

### ✅ Implemented
- SPC file loading and parsing
- Basic SPC700 opcode execution (MOV, ADC, BCC, CALL, RET, CLRC)
- DSP voice processing with ADSR envelopes
- BRR sample decompression
- Real-time audio output
- Echo buffer effects

### 🔄 In Progress
- Complete SPC700 instruction set
- Advanced DSP features
- Performance optimizations
- Better error handling

### 📋 Planned
- GUI interface
- Recording/export functionality
- Multiple audio format support
- Plugin system for effects

## 🤝 Contributing

This project is in active development. Feel free to:

- Report bugs and issues
- Suggest new features
- Submit pull requests
- Provide test SPC files

## 📄 License

This project is open source. See LICENSE file for details.

## 🙏 Acknowledgments

- Inspired by the [ZXTUNE](https://zxtune.bitbucket.io/) project
- Based on SPC700 and S-DSP documentation from the Super Nintendo development community
- Special thanks to the Rust audio community for the excellent `cpal` crate

---

**Note**: This is a learning project exploring audio emulation and real-time audio processing in Rust. The implementation prioritizes educational value and code clarity.
