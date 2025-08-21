// Test específico para verificar la carga del archivo SPC
use crate::spc::SpcFile;
use crate::spc700::Spc700Emulator;

pub fn debug_spc_load_test() {
    println!("🔍 DEBUGGING SPC LOAD TEST");
    
    // Cargar el archivo SPC
    let spc = match SpcFile::from_file("ejemplo.spc") {
        Ok(spc) => spc,
        Err(e) => {
            println!("❌ Error loading SPC file: {}", e);
            return;
        }
    };
    
    println!("✅ SPC file loaded successfully");
    
    // Verificar datos BRR específicos en la dirección 0x7A4B
    let test_addr = 0x7A4B;
    let ram_addr = 0x794B;  // Posición real en RAM (0x7A4B - 0x100)
    println!("🔍 CHECKING BRR DATA at file 0x{:04X} -> RAM 0x{:04X}:", test_addr, ram_addr);
    if test_addr + 8 < spc.ram.len() {
        print!("  SPC RAM[0x{:04X}]: ", test_addr);
        for i in 0..9 {
            print!("{:02X} ", spc.ram[test_addr + i]);
        }
        println!();
    }
    
    if ram_addr + 8 < spc.ram.len() {
        print!("  SPC RAM[0x{:04X}]: ", ram_addr);
        for i in 0..9 {
            print!("{:02X} ", spc.ram[ram_addr + i]);
        }
        println!();
    }
    
    // Verificar el offset de carga del archivo SPC
    println!("🔍 CHECKING SPC FILE STRUCTURE:");
    println!("  File offset 0x{:04X} + 0x0100 = 0x{:04X}", test_addr, test_addr + 0x100);
    
    // Leer directamente del archivo en la posición correcta
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    
    if let Ok(mut file) = File::open("ejemplo.spc") {
        let file_offset = test_addr + 0x100;  // RAM starts at offset 0x100 in SPC file
        if file.seek(SeekFrom::Start(file_offset as u64)).is_ok() {
            let mut buffer = [0u8; 9];
            if file.read_exact(&mut buffer).is_ok() {
                print!("  FILE RAW: ");
                for &byte in &buffer {
                    print!("{:02X} ", byte);
                }
                println!();
            }
        }
    }
    
    // Crear emulador y cargar SPC
    let mut emulator = Spc700Emulator::new();
    emulator.load_spc(&spc);
    
    // Verificar que los datos se copiaron correctamente
    println!("🔍 CHECKING EMULATOR RAM:");
    println!("  EMU RAM[0x{:04X}]: {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X}", 
             test_addr, emulator.ram[test_addr], emulator.ram[test_addr+1], emulator.ram[test_addr+2], 
             emulator.ram[test_addr+3], emulator.ram[test_addr+4], emulator.ram[test_addr+5], 
             emulator.ram[test_addr+6], emulator.ram[test_addr+7], emulator.ram[test_addr+8]);
    println!("  EMU RAM[0x{:04X}]: {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X}", 
             ram_addr, emulator.ram[ram_addr], emulator.ram[ram_addr+1], emulator.ram[ram_addr+2], 
             emulator.ram[ram_addr+3], emulator.ram[ram_addr+4], emulator.ram[ram_addr+5], 
             emulator.ram[ram_addr+6], emulator.ram[ram_addr+7], emulator.ram[ram_addr+8]);
    
    // Verificar DSP registers
    println!("🔍 CHECKING DSP REGISTERS:");
    println!("  DSP[0x5D] (sample dir): 0x{:02X}", emulator.dsp_registers[0x5D]);
    println!("  DSP[0x4C] (KON): 0x{:02X}", emulator.dsp_registers[0x4C]);
    println!("  DSP[0x5C] (KOFF): 0x{:02X}", emulator.dsp_registers[0x5C]);
    println!("  DSP[0x0C] (MVOL-L): 0x{:02X}", emulator.dsp_registers[0x0C]);
    println!("  DSP[0x1C] (MVOL-R): 0x{:02X}", emulator.dsp_registers[0x1C]);
    
    // Calcular sample directory
    let sample_dir = (emulator.dsp_registers[0x5D] as u16) * 0x100;
    println!("  Sample directory: 0x{:04X}", sample_dir);
    
    // Verificar primeras 4 voces
    for i in 0..4 {
        let src = emulator.dsp_registers[0x04 + i*0x10];
        let table_addr = sample_dir + (src as u16) * 4;
        
        if ((table_addr + 3) as usize) < emulator.ram.len() {
            let start_addr = ((emulator.ram[table_addr as usize + 1] as u16) << 8) | 
                           (emulator.ram[table_addr as usize] as u16);
            
            println!("  V{}: src={}, table_addr=0x{:04X}, start_addr=0x{:04X}", 
                     i, src, table_addr, start_addr);
            
            // Verificar contenido de la tabla del sample directory
            println!("    Table contents: [{:02X} {:02X}] [{:02X} {:02X}] -> start=0x{:04X}", 
                     emulator.ram[table_addr as usize], emulator.ram[table_addr as usize + 1],
                     emulator.ram[table_addr as usize + 2], emulator.ram[table_addr as usize + 3],
                     start_addr);
            
            // Verificar BRR data en start_addr
            if ((start_addr + 8) as usize) < emulator.ram.len() {
                print!("    BRR data: ");
                for j in 0..9 {
                    print!("{:02X} ", emulator.ram[start_addr as usize + j]);
                }
                println!();
            }
            
            // ¡AHORA PROBAR LA DIRECCIÓN CORRECTA!
            println!("    🔍 TESTING CORRECTED ADDRESS:");
            if start_addr == 0x7A4B {
                let corrected_addr = 0x794B;
                println!("      Corrected 0x{:04X} -> 0x{:04X}", start_addr, corrected_addr);
                print!("      BRR corrected: ");
                for j in 0..9 {
                    print!("{:02X} ", emulator.ram[corrected_addr + j]);
                }
                println!();
            }
        }
    }
    
    // Comparar con el archivo original
    println!("🔍 COMPARING WITH ORIGINAL FILE:");
    println!("  File size: {} bytes", spc.ram.len());
    println!("  RAM copy size: {} bytes", emulator.ram.len());
    
    // Verificar que la copia es exacta
    let mut differences = 0;
    for i in 0..spc.ram.len().min(emulator.ram.len()) {
        if spc.ram[i] != emulator.ram[i] {
            differences += 1;
            if differences <= 10 {
                println!("  DIFF at 0x{:04X}: file=0x{:02X}, ram=0x{:02X}", 
                         i, spc.ram[i], emulator.ram[i]);
            }
        }
    }
    
    if differences == 0 {
        println!("  ✅ RAM copy is IDENTICAL to file");
    } else {
        println!("  ❌ Found {} differences between file and RAM", differences);
    }
}