use crate::dsp::Dsp;
use crate::spc::SpcFile;
use crate::debug_opcodes::OpcodeDebugger;

#[derive(Debug, Clone)]
pub struct Timer {
    pub next_time: i32,        // time of next event (rel_time_t in ZXTune)
    pub prescaler: i32,        // prescaler value (128, 128, 16 for timer 0,1,2)
    pub period: i32,           // target value from register
    pub divider: i32,          // current divider count
    pub enabled: bool,         // timer enabled flag
    pub counter: u8,           // 4-bit counter output
}

impl Timer {
    pub fn new(prescaler: i32) -> Self {
        Self {
            next_time: 0,
            prescaler,
            period: 0,
            divider: 0,
            enabled: false,
            counter: 0,
        }
    }
}

#[allow(dead_code)]
pub enum AddressingMode {
    Immediate,
    Direct,
    Absolute,
    Indirect,
    IndexedX,
    IndexedY,
    DirectIndexedX,
    DirectIndexedY,
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct Spc700Emulator {
    pub ram: [u8; 0x10000],
    pub dsp_registers: [u8; 128],
    pub dsp: Dsp,
    pub spc_file_data: Vec<u8>,  // Datos completos del archivo SPC para acceso a BRR
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub psw: u8,
    pub sp: u8,
    pub carry: bool,
    pub zero: bool,
    pub negative: bool,
    pub overflow: bool,
    pub interrupt_enable: bool,
    pub direct_page: bool,
    pub pending_interrupt: bool,  // Flag for pending timer interrupt
    pub debugger: OpcodeDebugger,
    // Timer system
    pub timer0: Timer,
    pub timer1: Timer,
    pub timer2: Timer,
    pub timer_step: u8,
    pub cycle_counter: u64,
    pub control_register: u8,
    pub test_register: u8,
    pub current_time: i32,     // Current time for timer calculations
}

// SMP register addresses (like ZXTune)
const R_TEST: u8 = 0x0;
const R_CONTROL: u8 = 0x1;
const R_DSPADDR: u8 = 0x2;
const R_DSPDATA: u8 = 0x3;
const R_CPUIO0: u8 = 0x4;
const R_CPUIO1: u8 = 0x5;
const R_CPUIO2: u8 = 0x6;
const R_CPUIO3: u8 = 0x7;
const R_F8: u8 = 0x8;
const R_F9: u8 = 0x9;
const R_T0TARGET: u8 = 0xA;
const R_T1TARGET: u8 = 0xB;
const R_T2TARGET: u8 = 0xC;
const R_T0OUT: u8 = 0xD;
const R_T1OUT: u8 = 0xE;
const R_T2OUT: u8 = 0xF;

#[allow(dead_code)]
impl Spc700Emulator {
    pub fn new() -> Self {
        Self {
            ram: [0; 0x10000],
            dsp_registers: [0; 128],
            dsp: Dsp::new(),
            spc_file_data: Vec::new(),
            pc: 0,
            a: 0,
            x: 0,
            y: 0,
            psw: 0,
            sp: 0,
            carry: false,
            zero: false,
            negative: false,
            overflow: false,
            interrupt_enable: false,
            direct_page: false,
            pending_interrupt: false,
            debugger: OpcodeDebugger::new(),
            timer0: Timer::new(128),  // Timer 0: prescaler 128
            timer1: Timer::new(128),  // Timer 1: prescaler 128
            timer2: Timer::new(16),   // Timer 2: prescaler 16
            timer_step: 3, // Default value
            cycle_counter: 0,
            control_register: 0,
            test_register: 0,
            current_time: 0,
        }
    }
    
    pub fn load_spc(&mut self, spc: &SpcFile) {
        self.ram = spc.ram;
        self.dsp_registers = spc.dsp_registers;
        self.spc_file_data = spc.raw_data.clone();  // Guardar datos completos del archivo
        
        // Debug: Verificar qué valores DSP se cargan del archivo SPC
        println!("🔍 LOADED DSP REGISTERS:");
        println!("  V0: vol=0x{:02X}|0x{:02X} pitch=0x{:02X}{:02X} src=0x{:02X}", 
                 self.dsp_registers[0x00], self.dsp_registers[0x01], 
                 self.dsp_registers[0x03], self.dsp_registers[0x02], self.dsp_registers[0x04]);
        println!("  V1: vol=0x{:02X}|0x{:02X} pitch=0x{:02X}{:02X} src=0x{:02X}", 
                 self.dsp_registers[0x10], self.dsp_registers[0x11], 
                 self.dsp_registers[0x13], self.dsp_registers[0x12], self.dsp_registers[0x14]);
        
        // Debug sample directory para las primeras 4 voces
        // CORRECCIÓN CRÍTICA: Sample directory = DSP[0x5D] * 0x100 (como ZXTune)
        let sample_dir = (self.dsp_registers[0x5D] as u16) * 0x100;
        println!("🔍 SAMPLE DIRECTORY at 0x{:04X}:", sample_dir);
        for i in 0..4 {
            let src = self.dsp_registers[0x04 + i*0x10];
            let table_addr = sample_dir + (src as u16) * 4;
            if ((table_addr + 3) as usize) < self.ram.len() {
                let start_addr = ((self.ram[table_addr as usize + 1] as u16) << 8) | (self.ram[table_addr as usize] as u16);
                let loop_addr = ((self.ram[table_addr as usize + 3] as u16) << 8) | (self.ram[table_addr as usize + 2] as u16);
                println!("  V{}: src={}, table_addr=0x{:04X}, start=0x{:04X}, loop=0x{:04X}", 
                         i, src, table_addr, start_addr, loop_addr);
                
                // Verificar BRR data en start_addr (usando dirección directa como ZXTune)
                if ((start_addr + 8) as usize) < self.ram.len() {
                    print!("    BRR at 0x{:04X}: ", start_addr);
                    for j in 0..9 {
                        print!("{:02X} ", self.ram[start_addr as usize + j]);
                    }
                    println!();
                }
            }
        }
        
        self.pc = spc.header.pc_register;
        self.a = spc.header.a_register;
        self.x = spc.header.x_register;
        self.y = spc.header.y_register;
        self.psw = spc.header.psw_register;
        self.sp = spc.header.sp_register;
        
        // Sincronizar flags individuales con PSW
        self.carry = (self.psw & 0x01) != 0;
        self.zero = (self.psw & 0x02) != 0;
        self.interrupt_enable = (self.psw & 0x04) != 0;
        self.direct_page = (self.psw & 0x20) != 0;  // Bit 5: Direct Page
        
        // ✨ TIMER INITIALIZATION based on ZXTune's timers_loaded()
        self.timers_loaded_from_ram();
        
        // Check for timer initialization in RAM/registers
        println!("🔍 TIMER INIT STATE:");
        println!("  Timer Control (0xF1): 0x{:02X}", self.ram[0xF1]);
        println!("  Timer 0 Target (0xFA): 0x{:02X}", self.ram[0xFA]);
        println!("  Timer 1 Target (0xFB): 0x{:02X}", self.ram[0xFB]);
        println!("  Timer 2 Target (0xFC): 0x{:02X}", self.ram[0xFC]);
        println!("  Interrupt Enable (PSW): {}", self.interrupt_enable);
        self.overflow = (self.psw & 0x40) != 0;
        self.negative = (self.psw & 0x80) != 0;
        
        // ✨ DEJAR QUE EL CPU ACTIVE LAS VOCES NATURALMENTE como ZXTune
        println!("🔍 DSP KEY_ON=0x{:02X} KEY_OFF=0x{:02X} (natural desde SPC)", self.dsp_registers[0x4C], self.dsp_registers[0x5C]);
        
        // Actualizar DSP voices inmediatamente después de cargar
        self.dsp.update_dsp_voices(&self.dsp_registers, &self.ram);
        println!("🔍 DSP voices updated after SPC load");
    }
    

    fn get_psw(&self) -> u8 {
        let mut psw = 0u8;
        if self.carry { psw |= 0x01; }
        if self.zero { psw |= 0x02; }
        if self.interrupt_enable { psw |= 0x04; }
        if self.direct_page { psw |= 0x20; }
        if self.overflow { psw |= 0x40; }
        if self.negative { psw |= 0x80; }
        psw
    }

    fn set_flags(&mut self, value: u8) {
        self.zero = value == 0;
        self.negative = (value & 0x80) != 0;
        
        // Actualizar PSW register para mantener sincronización
        self.psw = (if self.carry { 0x01 } else { 0x00 }) |         // Bit 0: Carry
                   (if self.zero { 0x02 } else { 0x00 }) |          // Bit 1: Zero
                   (if self.interrupt_enable { 0x04 } else { 0x00 }) | // Bit 2: Interrupt Enable
                   (if self.direct_page { 0x20 } else { 0x00 }) |    // Bit 5: Direct Page
                   (if self.overflow { 0x40 } else { 0x00 }) |       // Bit 6: Overflow
                   (if self.negative { 0x80 } else { 0x00 });        // Bit 7: Negative
    }
    
    fn set_carry(&mut self, carry: bool) {
        self.carry = carry;
        // Update complete PSW register to maintain synchronization
        self.psw = (if self.carry { 0x01 } else { 0x00 }) |         // Bit 0: Carry
                   (if self.zero { 0x02 } else { 0x00 }) |          // Bit 1: Zero
                   (if self.interrupt_enable { 0x04 } else { 0x00 }) | // Bit 2: Interrupt Enable
                   (if self.direct_page { 0x20 } else { 0x00 }) |    // Bit 5: Direct Page
                   (if self.overflow { 0x40 } else { 0x00 }) |       // Bit 6: Overflow
                   (if self.negative { 0x80 } else { 0x00 });        // Bit 7: Negative
    }
    
    fn get_address(&mut self, addressing_mode: &AddressingMode) -> u16 {
        match addressing_mode {
            AddressingMode::Immediate => {
                let addr = self.pc;
                self.pc = self.pc.wrapping_add(1);
                addr
            }
            AddressingMode::Direct => {
                let offset = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                // SPC700 direct page addressing: if Direct Page flag is set, use page 0x01XX, otherwise 0x00XX
                if self.direct_page {
                    0x0100 | offset
                } else {
                    offset
                }
            }
            AddressingMode::Absolute => {
                let low_byte = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                let high_byte = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                (high_byte << 8) | low_byte
            }
            AddressingMode::Indirect => {
                let address_ptr = self.get_address(&AddressingMode::Absolute);
                let low_byte = self.ram[address_ptr as usize] as u16;
                let high_byte = self.ram[(address_ptr + 1) as usize] as u16;
                (high_byte << 8) | low_byte
            }
            AddressingMode::IndexedX => {
                let address = self.get_address(&AddressingMode::Absolute);
                address.wrapping_add(self.x as u16)
            }
            AddressingMode::IndexedY => {
                let address = self.get_address(&AddressingMode::Absolute);
                address.wrapping_add(self.y as u16)
            }
            AddressingMode::DirectIndexedX => {
                let offset = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                let base_addr = if self.direct_page {
                    0x0100 | offset
                } else {
                    offset
                };
                base_addr.wrapping_add(self.x as u16)
            }
            AddressingMode::DirectIndexedY => {
                let offset = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                let base_addr = if self.direct_page {
                    0x0100 | offset
                } else {
                    offset
                };
                base_addr.wrapping_add(self.y as u16)
            }
        }
    }

    fn read_u8(&mut self, addr: u16) -> u8 {
        match addr {
            // Timer output registers - return counter and reset to 0 (like ZXTune)
            0x00FD => self.read_timer_output(0),
            0x00FE => self.read_timer_output(1), 
            0x00FF => self.read_timer_output(2),
            // Communication ports and other I/O
            0x00F4..=0x00F9 => self.ram[addr as usize],
            // Regular RAM
            _ => self.ram[addr as usize]
        }
    }

    fn write_u8(&mut self, addr: u16, value: u8) {
        match addr {
            // Timer target registers (like ZXTune)
            0x00FA => {
                self.write_timer_target(0, value);
                self.ram[addr as usize] = value;
            }
            0x00FB => {
                self.write_timer_target(1, value);
                self.ram[addr as usize] = value;
            }
            0x00FC => {
                self.write_timer_target(2, value);
                self.ram[addr as usize] = value;
            }
            // Control register - enables/disables timers (like ZXTune)
            0x00F1 => {
                println!("🎯 WRITE TIMER CONTROL 0xF1: 0x{:02X} at PC=0x{:04X}", value, self.pc);
                self.write_control_register(value);
                self.ram[addr as usize] = value;
            }
            // Test register - controls timer step
            0x00F0 => {
                self.test_register = value;
                let clock_speed = value & 0x0F;
                let timer_speed = (value >> 4) & 0x0F;
                self.timer_step = (1 << clock_speed) + (2 << timer_speed);
                self.ram[addr as usize] = value;
            }
            // DSP register selector
            0x00F2 => {
                self.ram[addr as usize] = value;
                // Store DSP register address to write to (no action until 0xF3 write)
            }
            // DSP register write
            0x00F3 => {
                let dsp_reg = self.ram[0xF2] as usize;
                if dsp_reg < 128 {
                    self.dsp_registers[dsp_reg] = value;
                    
                    // Debug output para registros SRCN como ZXTune
                    if dsp_reg == 0x04 {
                        println!("🎵 NUESTRO DSP WRITE: V0 reg=0x{:02X} val=0x{:02X} ({}) (SRCN)", dsp_reg, value, value);
                    } else if dsp_reg == 0x14 {
                        println!("🎵 NUESTRO DSP WRITE: V1 reg=0x{:02X} val=0x{:02X} ({}) (SRCN)", dsp_reg, value, value);
                    } else if dsp_reg == 0x24 {
                        println!("🎵 NUESTRO DSP WRITE: V2 reg=0x{:02X} val=0x{:02X} ({}) (SRCN)", dsp_reg, value, value);
                    } else if dsp_reg == 0x34 {
                        println!("🎵 NUESTRO DSP WRITE: V3 reg=0x{:02X} val=0x{:02X} ({}) (SRCN)", dsp_reg, value, value);
                    } else if dsp_reg == 0x4C {
                        eprintln!("KON REGISTER WRITE = 0x{:02X}", value);
                    } else if dsp_reg == 0x5C {
                        eprintln!("KOFF REGISTER WRITE = 0x{:02X}", value);
                    } else if dsp_reg == 0x5D {
                        eprintln!("DIR REGISTER WRITE = 0x{:02X}", value);
                    }
                    
                    // Debug output for DSP writes
                    static mut DEBUG_DSP_WRITES: usize = 0;
                    unsafe {
                        DEBUG_DSP_WRITES += 1;
                        if DEBUG_DSP_WRITES <= 50 {
                            println!("🔥 DSP WRITE: reg[0x{:02X}] = 0x{:02X} (PC=0x{:04X})", dsp_reg, value, self.pc);
                        }
                    }
                }
                self.ram[addr as usize] = value;
            }
            // Regular RAM and other I/O
            _ => {
                let old_value = self.ram[addr as usize];
                self.ram[addr as usize] = value;
                
                // Debug para monitorear escrituras a direcciones BRR
                static mut DEBUG_BRR_WRITES: usize = 0;
                unsafe {
                    if DEBUG_BRR_WRITES < 100 {
                        // Monitorear escrituras a las direcciones BRR conocidas
                        if addr == 0x5F41 || addr == 0x46D2 || addr == 0x770E || 
                           (addr >= 0x5F40 && addr <= 0x5F50) || 
                           (addr >= 0x46D0 && addr <= 0x46E0) || 
                           (addr >= 0x7700 && addr <= 0x7710) {
                            println!("🎵 BRR WRITE: addr=0x{:04X} val=0x{:02X} (PC=0x{:04X})", addr, value, self.pc);
                            DEBUG_BRR_WRITES += 1;
                        }
                    }
                }
                
                // Solo registrar cambios significativos
                if old_value != value {
                    self.debugger.record_memory_change(addr, old_value, value, 0, self.pc);
                }
            }
        }
    }

    fn push_u8(&mut self, value: u8) {
        self.ram[0x100 + self.sp as usize] = value;
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pop_u8(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.ram[0x100 + self.sp as usize]
    }

    fn push_u16(&mut self, value: u16) {
        self.push_u8((value >> 8) as u8);
        self.push_u8(value as u8);
    }

    fn read_u16(&mut self, addr: u16) -> u16 {
        let low = self.read_u8(addr);
        let high = self.read_u8(addr + 1);
        (high as u16) << 8 | low as u16
    }

    pub fn execute_cycle(&mut self) {
        // Advance time (like ZXTune's time-based execution)
        self.current_time += 1;
        
        // Handle pending interrupts (like ZXTune)
        if self.pending_interrupt && self.interrupt_enable {
            self.handle_timer_interrupt();
            self.pending_interrupt = false;
            return; // Don't execute regular instruction this cycle
        }
        
        let opcode = self.read_u8(self.pc);
        let old_pc = self.pc;
        self.pc = self.pc.wrapping_add(1);

        // Debug output for opcode execution (first 100 opcodes para comparación paso a paso)
        static mut DEBUG_OPCODE_COUNT: usize = 0;
        unsafe {
            if DEBUG_OPCODE_COUNT < 500 {
                let count = DEBUG_OPCODE_COUNT;
                println!("🔍 STEP {}: PC=0x{:04X} op=0x{:02X} A=0x{:02X} X=0x{:02X} Y=0x{:02X} PSW=0x{:02X} SP=0x{:02X}",
                         count, old_pc, opcode, self.a, self.x, self.y, self.psw, self.sp);
                DEBUG_OPCODE_COUNT += 1;
            }
        }

        // Registrar estadísticas del opcode
        self.debugger.record_opcode(opcode);
        
        // Crear una copia temporal para evitar problemas de borrowing
        let register_state = crate::debug_opcodes::RegisterState {
            pc: self.pc,
            opcode,
            a: self.a,
            x: self.x,
            y: self.y,
            psw: self.psw,
            sp: self.sp,
            carry: self.carry,
            zero: self.zero,
            negative: self.negative,
        };
        
        if self.debugger.trace_enabled {
            self.debugger.register_traces.push(register_state);
            if self.debugger.register_traces.len() > 100 {
                self.debugger.register_traces.remove(0);
            }
        }

        // Debug para detectar loops infinitos específicos
        static mut PC_HISTORY: [u16; 10] = [0; 10];
        static mut PC_INDEX: usize = 0;
        static mut OPCODE_COUNT: u32 = 0;
        
        unsafe {
            OPCODE_COUNT += 1;
            
            // Detectar si estamos en un loop muy corto
            let mut loop_detected = false;
            for i in 0..10 {
                if PC_HISTORY[i] == old_pc {
                    loop_detected = true;
                    break;
                }
            }
            
            if loop_detected && OPCODE_COUNT > 10000 {
                println!("🔄 LOOP INFINITO DETECTADO!");
                println!("   PC=0x{:04X}, opcode=0x{:02X}", old_pc, opcode);
                println!("   A=0x{:02X}, X=0x{:02X}, Y=0x{:02X}", self.a, self.x, self.y);
                println!("   Flags: C={}, Z={}, N={}", self.carry, self.zero, self.negative);
                
                // Mostrar historial de PC
                print!("   PC History: ");
                for i in 0..10 {
                    print!("0x{:04X} ", PC_HISTORY[i]);
                }
                println!();
                
                // En lugar de panic, simplemente continuamos
                // Los loops de audio son normales
                OPCODE_COUNT = 0; // Reset counter
            }
            
            // Actualizar historial
            PC_HISTORY[PC_INDEX] = old_pc;
            PC_INDEX = (PC_INDEX + 1) % 10;
        }

        match opcode {
            // NOP
            0x00 => { /* NOP */ }

            // SHIFT operations
            0x4B => { // LSR d
                let addr = self.get_address(&AddressingMode::Direct);
                let mut value = self.read_u8(addr);
                self.set_carry((value & 0x01) != 0);
                value >>= 1;
                self.write_u8(addr, value);
                self.set_flags(value);
            }
            0x0B => { // ASL d
                let addr = self.get_address(&AddressingMode::Direct);
                let mut value = self.read_u8(addr);
                self.set_carry((value & 0x80) != 0);
                value <<= 1;
                self.write_u8(addr, value);
                self.set_flags(value);
            }
            0x2C => { // ROL !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let mut value = self.read_u8(addr);
                let new_carry = (value & 0x80) != 0;
                value <<= 1;
                if self.carry {
                    value |= 1;
                }
                self.write_u8(addr, value);
                self.set_carry(new_carry);
                self.set_flags(value);
            }
            0x0C => { // ASL !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let mut value = self.read_u8(addr);
                self.set_carry((value & 0x80) != 0);
                value <<= 1;
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            // MOV A, ...
            0xE8 => { // MOV A, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }
            0xE4 => { // MOV A, addr
                let addr = self.get_address(&AddressingMode::Direct);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }
            0xE5 => { // MOV A, !a
                let addr = self.get_address(&AddressingMode::Absolute);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }
            0xF4 => { // MOV A, addr+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }
            0xF5 => { // MOV A, !a+X
                let addr = self.get_address(&AddressingMode::IndexedX);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }
            0xE6 => { // MOV A, (X)
                self.a = self.read_u8(self.x as u16);
                self.set_flags(self.a);
            }
            0x7D => { // MOV A, X
                self.a = self.x;
                self.set_flags(self.a);
            }

            0xAF => { // MOV (X)+, A
                self.write_u8(self.x as u16, self.a);
                self.x = self.x.wrapping_add(1);
            }

            0xBF => { // MOV A, (X)+
                self.a = self.read_u8(self.x as u16);
                self.x = self.x.wrapping_add(1);
                self.set_flags(self.a);
            }

            // MOV SP, ...
            0xBD => { // MOV SP, X
                self.sp = self.x;
            }

            // AND operations
            0x04 => { // OR A, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                self.a |= value;
                self.set_flags(self.a);
            }
            0x18 => { // OR d, #i
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let mut value = self.read_u8(addr);
                value |= immediate;
                self.write_u8(addr, value);
                self.set_flags(value);
            }
            0x2A => { // OR1 C, /m.b
                let m_low = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m_high = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m = (m_high << 8) | m_low;
                let addr = m & 0x1FFF;
                let bit = (m >> 13) as u8;
                let value = self.read_u8(addr);
                let bit_value = (value >> bit) & 1;
                self.set_carry(self.carry | (bit_value == 0));
            }
            0x28 => { // AND A, #i
                let value = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.a &= value;
                self.set_flags(self.a);
            }
            0x27 => { // AND A, [d+X]
                let d = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let ptr_addr = d.wrapping_add(self.x) as u16;
                let low_byte = self.read_u8(ptr_addr) as u16;
                let high_byte = self.read_u8(ptr_addr.wrapping_add(1)) as u16;
                let addr = (high_byte << 8) | low_byte;
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }
            0x34 => { // AND A, d+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            0x35 => { // AND A, !a+X
                let addr = self.get_address(&AddressingMode::IndexedX);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            // CMP operations
            0x77 => { // CMP A, [d]+Y
                let d = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let low_byte = self.read_u8(d as u16) as u16;
                let high_byte = self.read_u8(d.wrapping_add(1) as u16) as u16;
                let ptr = (high_byte << 8) | low_byte;
                let addr = ptr.wrapping_add(self.y as u16);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x68 => { // CMP A, #i
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let result = self.a.wrapping_sub(immediate);
                self.set_carry(self.a >= immediate);
                self.set_flags(result);
            }

            0x64 => { // CMP A, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x74 => { // CMP A, d+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x65 => { // CMP A, !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x75 => { // CMP A, !a+X
                let addr = self.get_address(&AddressingMode::IndexedX);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x76 => { // CMP A, !a+Y
                let addr = self.get_address(&AddressingMode::IndexedY);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x66 => { // CMP A, (X)
                let value = self.read_u8(self.x as u16);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0x67 => { // CMP A, [d+X]
                let d = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let ptr_addr = d.wrapping_add(self.x) as u16;
                let low_byte = self.read_u8(ptr_addr) as u16;
                let high_byte = self.read_u8(ptr_addr.wrapping_add(1)) as u16;
                let addr = (high_byte << 8) | low_byte;
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value);
                self.set_carry(self.a >= value);
                self.set_flags(result);
            }

            0xC8 => { // CMP X, #i
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let result = self.x.wrapping_sub(immediate);
                self.set_carry(self.x >= immediate);
                self.set_flags(result);
            }

            0x3E => { // CMP X, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                let result = self.x.wrapping_sub(value);
                self.set_carry(self.x >= value);
                self.set_flags(result);
            }

            0x1E => { // CMP X, !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let value = self.read_u8(addr);
                let result = self.x.wrapping_sub(value);
                self.set_carry(self.x >= value);
                self.set_flags(result);
            }

            0xAD => { // CMP Y, #i
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let result = self.y.wrapping_sub(immediate);
                self.set_carry(self.y >= immediate);
                self.set_flags(result);
            }

            0x7E => { // CMP Y, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                let result = self.y.wrapping_sub(value);
                self.set_carry(self.y >= value);
                self.set_flags(result);
            }

            0x5E => { // CMP Y, !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let value = self.read_u8(addr);
                let result = self.y.wrapping_sub(value);
                self.set_carry(self.y >= value);
                self.set_flags(result);
            }

            // MOV X, ...
            0xCD => { // MOV X, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.x = self.read_u8(addr);
                self.set_flags(self.x);
            }
            0xF8 => { // MOV X, d
                let operand = self.ram[self.pc as usize];
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                
                // Debug output for LDX instruction (disabled for performance)
                // if self.debugger.trace_enabled || value == 0 {
                //     println!("LDX: PC=0x{:04X}, operand=0x{:02X}, direct_page={}, addr=0x{:04X}, value=0x{:02X}", 
                //              old_pc, operand, self.direct_page, addr, value);
                // }
                
                self.x = value;
                self.set_flags(self.x);
            }

            // MOV Y, ...
            0x8D => { // MOV Y, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.y = self.read_u8(addr);
                self.set_flags(self.y);
            }

            // 16-bit operations
            0xBA => { // MOVW YA, d
                let addr = self.get_address(&AddressingMode::Direct);
                self.a = self.read_u8(addr);
                self.y = self.read_u8(addr.wrapping_add(1));
                self.set_flags(self.a);
            }
            0xEB => { // MOV Y, d
                let operand = self.ram[self.pc as usize];
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                
                // Debug output for LDY instruction (disabled for performance)
                // if self.debugger.trace_enabled || value == 0 {
                //     println!("LDY: PC=0x{:04X}, operand=0x{:02X}, direct_page={}, addr=0x{:04X}, value=0x{:02X}", 
                //              old_pc, operand, self.direct_page, addr, value);
                // }
                
                self.y = value;
                self.set_flags(self.y);
            }
            0xFB => { // MOV Y, d+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                self.y = self.read_u8(addr);
                self.set_flags(self.y);
            }

            // MOV addr, ...
            0xC4 => { // MOV addr, A
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.a);
            }
            0xD8 => { // MOV d, X
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.x);
            }
            0xD4 => { // MOV addr, X
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.x);
            }
            0xCB => { // MOV d, Y
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.y);
            }
            0xC7 => { // MOV [d+X], A
                let d = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let ptr_addr = d.wrapping_add(self.x) as u16;
                let low_byte = self.read_u8(ptr_addr) as u16;
                let high_byte = self.read_u8(ptr_addr.wrapping_add(1)) as u16;
                let addr = (high_byte << 8) | low_byte;
                self.write_u8(addr, self.a);
            }
            0x8F => { // MOV d, #i
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.write_u8(addr, immediate);
            }

            0x8A => { // EOR1 C, m.b
                let m_low = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m_high = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m = (m_high << 8) | m_low;
                let addr = m & 0x1FFF;
                let bit = (m >> 13) as u8;
                let value = self.read_u8(addr);
                let bit_value = (value >> bit) & 1 != 0;
                self.set_carry(self.carry ^ bit_value);
            }

                                                // ADC operations
            0x84 => { // ADC A, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                let (result, carry1) = self.a.overflowing_add(value);
                let (result, carry2) = result.overflowing_add(self.carry as u8);
                self.a = result;
                self.set_carry(carry1 || carry2);
                self.set_flags(self.a);
            }
            0x99 => { // ADC (X), (Y)
                let val1 = self.read_u8(self.x as u16);
                let val2 = self.read_u8(self.y as u16);
                let (result, carry1) = val1.overflowing_add(val2);
                let (result, carry2) = result.overflowing_add(self.carry as u8);
                self.write_u8(self.x as u16, result);
                self.set_carry(carry1 || carry2);
                self.set_flags(result);
            }

            0xA8 => { // SBC A, #i
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let temp = self.a as i16 - immediate as i16 - (!self.carry as i16);
                self.a = temp as u8;
                self.set_carry(temp >= 0);
                self.set_flags(self.a);
            }

            0xA4 => { // SBC A, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                let temp = self.a as i16 - value as i16 - (!self.carry as i16);
                self.a = temp as u8;
                self.set_carry(temp >= 0);
                self.set_flags(self.a);
            }

            0xA5 => { // SBC A, !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let value = self.read_u8(addr);
                let temp = self.a as i16 - value as i16 - (!self.carry as i16);
                self.a = temp as u8;
                self.set_carry(temp >= 0);
                self.set_flags(self.a);
            }

            0xB5 => { // SBC A, !a+X
                let addr = self.get_address(&AddressingMode::IndexedX);
                let value = self.read_u8(addr);
                let temp = self.a as i16 - value as i16 - (!self.carry as i16);
                self.a = temp as u8;
                self.set_carry(temp >= 0);
                self.set_flags(self.a);
            }

            0xBC => { // INC A
                self.a = self.a.wrapping_add(1);
                self.set_flags(self.a);
            }

            0x3D => { // INC X
                self.x = self.x.wrapping_add(1);
                self.set_flags(self.x);
            }

            0xFC => { // INC Y
                self.y = self.y.wrapping_add(1);
                self.set_flags(self.y);
            }

            0xAB => { // INC d
                let addr = self.get_address(&AddressingMode::Direct);
                let mut value = self.read_u8(addr);
                value = value.wrapping_add(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0xBB => { // INC d+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                let mut value = self.read_u8(addr);
                value = value.wrapping_add(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0xAC => { // INC !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let mut value = self.read_u8(addr);
                value = value.wrapping_add(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0x9C => { // DEC A
                self.a = self.a.wrapping_sub(1);
                self.set_flags(self.a);
            }

            0x1D => { // DEC X
                self.x = self.x.wrapping_sub(1);
                self.set_flags(self.x);
            }

            0xDC => { // DEC Y
                self.y = self.y.wrapping_sub(1);
                self.set_flags(self.y);
            }

            0x8B => { // DEC d
                let addr = self.get_address(&AddressingMode::Direct);
                let mut value = self.read_u8(addr);
                value = value.wrapping_sub(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0x9B => { // DEC d+X
                let addr = self.get_address(&AddressingMode::DirectIndexedX);
                let mut value = self.read_u8(addr);
                value = value.wrapping_sub(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0x8C => { // DEC !a
                let addr = self.get_address(&AddressingMode::Absolute);
                let mut value = self.read_u8(addr);
                value = value.wrapping_sub(1);
                self.write_u8(addr, value);
                self.set_flags(value);
            }

            0xAA => { // MOV1 C, m.b
                let m_low = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m_high = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m = (m_high << 8) | m_low;
                let addr = m & 0x1FFF;
                let bit = (m >> 13) as u8;
                let value = self.read_u8(addr);
                self.set_carry((value >> bit) & 1 != 0);
            }

            0xEA => { // NOT1 m.b
                let m_low = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m_high = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let m = (m_high << 8) | m_low;
                let addr = m & 0x1FFF;
                let bit = (m >> 13) as u8;
                let mut value = self.read_u8(addr);
                value ^= 1 << bit;
                self.write_u8(addr, value);
            }

                        // BRANCH operations
            0x2F => { // BRA (Branch Always)
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                self.pc = self.pc.wrapping_add(offset as u16);
            }
            0x90 => { // BCC
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if !self.carry {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xB0 => { // BCS
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if self.carry {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0x10 => { // BPL
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if !self.negative {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0x30 => { // BMI
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if self.negative {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xF0 => { // BEQ
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if self.zero {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xD0 => { // BNE
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if !self.zero {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0x83 => { // BBS d.4, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & 0x10) != 0 { // Test bit 4
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0xA3 => { // BBC d.5, r (Branch if Bit Clear)
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & 0x20) == 0 { // Test bit 5 - branch if CLEAR
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            0x23 => { // BBS d.1, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & 0x02) != 0 { // Test bit 1
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            // FLAG operations
            0x60 => { // CLRC
                self.set_carry(false);
            }

                        // JUMP operations
            0x5F => { // JMP !a
                let addr = self.get_address(&AddressingMode::Absolute);
                self.pc = addr;
            }

            // SUBROUTINE operations
            0x3F => { // CALL !a
                let addr = self.get_address(&AddressingMode::Absolute);
                self.push_u8((self.pc >> 8) as u8);
                self.push_u8(self.pc as u8);
                self.pc = addr;
            }
            0x6F => { // RET
                let low_byte = self.pop_u8() as u16;
                let high_byte = self.pop_u8() as u16;
                self.pc = (high_byte << 8) | low_byte;
            }
            0x01 => { // TCALL 0
                // Push return address
                self.push_u8((self.pc >> 8) as u8);
                self.push_u8(self.pc as u8);
                // Get address from table at $FFDE
                let addr_low = self.read_u8(0xFFDE) as u16;
                let addr_high = self.read_u8(0xFFDF) as u16;
                self.pc = (addr_high << 8) | addr_low;
            }
            0x91 => { // TCALL 9
                // Push return address
                self.push_u8((self.pc >> 8) as u8);
                self.push_u8(self.pc as u8);
                // Get address from table at $FFCC
                let addr_low = self.read_u8(0xFFCC) as u16;
                let addr_high = self.read_u8(0xFFCD) as u16;
                self.pc = (addr_high << 8) | addr_low;
            }

            // EOR operations
            0x48 => { // EOR A, #i
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.a ^= immediate;
                self.set_flags(self.a);
            }

            // AND operations
            0x24 => { // AND A, d
                let addr = self.get_address(&AddressingMode::Direct);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            // Implementaciones basadas en ZXTune
            0xED => { // NOTC (Complement Carry)
                self.set_carry(!self.carry);
            }
            
            0xF3 => { // BBC/BBS d.b, r (Branch on bit)
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                
                // Extraer bit number del opcode: bits 5-7 = bit number, bit 4 = test condition
                let bit_num = (opcode >> 5) & 0x07;
                let test_set = (opcode & 0x10) != 0;
                let bit_value = (value >> bit_num) & 1 != 0;
                
                if bit_value == test_set {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }
            
            0xFD => { // MOV Y, A
                self.y = self.a;
                self.set_flags(self.y);
            }

            // OTHER COMMANDS
            0xFF => { // STP (Stop/Wait)
                // Perform 2 I/O cycles (timing simulation)
                // Decrement PC to repeat this instruction indefinitely
                self.pc = self.pc.wrapping_sub(1);
                // This creates an intentional infinite loop until interrupted
                // The DSP continues to operate independently, so audio continues
            }

            0xF1 => { // TCALL 15
                self.push_u16(self.pc);
                let addr = 0xFFC0 + (15 * 2); // TCALL 15
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0xF2 => { // SET1 d.7
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x80); // Set bit 7
            }


            0xF6 => { // MOV A, !a+Y
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr.wrapping_add(self.y as u16));
                self.a = value;
                self.set_flags(self.a);
            }


            0xDA => { // MOVW d, YA
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                self.write_u8(addr, self.a);
                self.write_u8(addr + 1, self.y);
            }

            0xDD => { // MOV A, Y
                self.a = self.y;
                self.set_flags(self.a);
            }

            0xAE => { // POP A
                self.a = self.pop_u8();
            }

            0xCE => { // POP X
                self.x = self.pop_u8();
            }

            0xEE => { // POP Y
                self.y = self.pop_u8();
            }

            0x2D => { // PUSH A
                self.push_u8(self.a);
            }

            0x4D => { // PUSH X
                self.push_u8(self.x);
            }

            0x6D => { // PUSH Y
                self.push_u8(self.y);
            }


            0x9E => { // DIV YA, X
                if self.x == 0 {
                    self.overflow = true;
                    self.a = 0xFF;
                    self.y = 0xFF;
                } else {
                    let dividend = (self.y as u16) << 8 | self.a as u16;
                    self.a = (dividend / self.x as u16) as u8;
                    self.y = (dividend % self.x as u16) as u8;
                    self.overflow = false;
                }
                self.set_flags(self.a);
            }

            0x96 => { // ADC A, d+X
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr.wrapping_add(self.x as u16));
                let carry = if self.carry { 1 } else { 0 };
                let result = self.a as u16 + value as u16 + carry;
                self.a = result as u8;
                self.set_carry(result > 0xFF);
                self.set_flags(self.a);
            }

            0x5C => { // LSR A
                let old_carry = self.a & 1;
                self.a >>= 1;
                self.set_carry(old_carry != 0);
                self.set_flags(self.a);
            }

            0x56 => { // SBC A, d+X
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr.wrapping_add(self.x as u16));
                let carry = if self.carry { 0 } else { 1 };
                let result = self.a as i16 - value as i16 - carry;
                self.a = result as u8;
                self.set_carry(result >= 0);
                self.set_flags(self.a);
            }

            0xD6 => { // MOV !a+Y, A
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                self.write_u8(addr.wrapping_add(self.y as u16), self.a);
            }

            0x73 => { // BBS d.7, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x80) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x87 => { // ADC A, [d+X]
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let indirect_addr = addr.wrapping_add(self.x as u16);
                let low = self.read_u8(indirect_addr);
                let high = self.read_u8(indirect_addr + 1);
                let final_addr = (high as u16) << 8 | low as u16;
                let value = self.read_u8(final_addr);
                let carry = if self.carry { 1 } else { 0 };
                let result = self.a as u16 + value as u16 + carry;
                self.a = result as u8;
                self.set_carry(result > 0xFF);
                self.set_flags(self.a);
            }

            0x07 => { // ORA A, [d+X]
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let indirect_addr = addr.wrapping_add(self.x as u16);
                let low = self.read_u8(indirect_addr);
                let high = self.read_u8(indirect_addr + 1);
                let final_addr = (high as u16) << 8 | low as u16;
                let value = self.read_u8(final_addr);
                self.a |= value;
                self.set_flags(self.a);
            }

            0x1C => { // ASL A
                let old_carry = (self.a & 0x80) != 0;
                self.a <<= 1;
                self.set_carry(old_carry);
                self.set_flags(self.a);
            }

            0xC5 => { // MOV !a, A
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                self.write_u8(addr, self.a);
            }

            0xA0 => { // EI (Enable Interrupts)
                self.interrupt_enable = true;
            }

            0x1F => { // JMP [!a+X]
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let final_addr = addr.wrapping_add(self.x as u16);
                let low = self.read_u8(final_addr);
                let high = self.read_u8(final_addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0x20 => { // CLRP (Clear Direct Page)
                self.direct_page = false;
            }

            0x21 => { // TCALL 2
                self.push_u16(self.pc);
                let addr = 0xFFC0 + (2 * 2); // TCALL 2
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0x13 => { // BBC d.0, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x01) == 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x02 => { // SET1 d.0
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x01); // Set bit 0
            }

            0x38 => { // AND A, d
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            0x3C => { // ROL A
                let old_carry = if self.carry { 1 } else { 0 };
                let new_carry = (self.a & 0x80) != 0;
                self.a = (self.a << 1) | old_carry;
                self.set_carry(new_carry);
                self.set_flags(self.a);
            }

            0x14 => { // OR A, d+X
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr.wrapping_add(self.x as u16));
                self.a |= value;
                self.set_flags(self.a);
            }

            0x1A => { // DECW d
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                let value = ((high as u16) << 8) | (low as u16);
                let result = value.wrapping_sub(1);
                self.write_u8(addr, result as u8);
                self.write_u8(addr + 1, (result >> 8) as u8);
                self.zero = result == 0;
                self.negative = (result & 0x8000) != 0;
            }

            0x15 => { // OR A, !a+X
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr.wrapping_add(self.x as u16));
                self.a |= value;
                self.set_flags(self.a);
            }

            0x7F => { // RET1 (Return from interrupt)
                self.psw = self.pop_u8();
                self.pc = self.pop_u8() as u16;
                self.pc |= (self.pop_u8() as u16) << 8;
                // Restore flags from PSW
                self.carry = (self.psw & 0x01) != 0;
                self.zero = (self.psw & 0x02) != 0;
                self.negative = (self.psw & 0x80) != 0;
            }

            0x5A => { // CMPW YA, d
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                let value = ((high as u16) << 8) | (low as u16);
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let result = ya.wrapping_sub(value);
                self.zero = result == 0;
                self.negative = (result & 0x8000) != 0;
                self.set_carry(ya >= value);
            }

            0xFE => { // DBNZ Y, r
                self.y = self.y.wrapping_sub(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if self.y != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0xFA => { // MOV d, d (already implemented but different location)
                let src = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let dst = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(src);
                self.write_u8(dst, value);
            }

            0x22 => { // SET1 d.1
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x02); // Set bit 1
            }

            0x88 => { // ADC A, #i
                let value = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let carry = if self.carry { 1 } else { 0 };
                let result = self.a as u16 + value as u16 + carry;
                self.a = result as u8;
                self.set_carry(result > 0xFF);
                self.set_flags(self.a);
            }

            0x08 => { // OR A, #i
                let value = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.a |= value;
                self.set_flags(self.a);
            }

            0x03 => { // BBS d.0, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x01) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x78 => { // CMP d, #i
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let imm = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let result = value.wrapping_sub(imm);
                self.zero = result == 0;
                self.negative = (result & 0x80) != 0;
                self.set_carry(value >= imm);
            }

            0x80 => { // SETC (Set Carry)
                self.set_carry(true);
            }

            0xC0 => { // DI (Disable Interrupts)
                self.interrupt_enable = false;
            }

            0x58 => { // EOR A, #i
                let value = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.a ^= value;
                self.set_flags(self.a);
            }

            0xD5 => { // MOV !a+X, A
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                self.write_u8(addr.wrapping_add(self.x as u16), self.a);
            }

            0x31 => { // TCALL 3
                self.push_u16(self.pc);
                let addr = 0xFFC0 + (3 * 2); // TCALL 3
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0x26 => { // AND A, d
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            0x0D => { // PUSH PSW
                self.push_u8(self.psw);
            }

            0x25 => { // AND A, !a
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                self.a &= value;
                self.set_flags(self.a);
            }

            0x9F => { // XCN A (Exchange nibbles)
                self.a = (self.a << 4) | (self.a >> 4);
                self.set_flags(self.a);
            }

            0x61 => { // TCALL 6
                self.push_u16(self.pc);
                let addr = 0xFFC0 + (6 * 2); // TCALL 6
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0x70 => { // BVS (Branch if overflow set)
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if self.overflow {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0xEC => { // MOV Y, !a
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                self.y = value;
                self.set_flags(self.y);
            }

            0x5D => { // MOV X, A
                self.x = self.a;
                self.set_flags(self.x);
            }

            0xA2 => { // SET1 d.5
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x20); // Set bit 5
            }

            0xB9 => { // SBC (X), (Y)
                let addr_x = self.x as u16;
                let addr_y = self.y as u16;
                let value_x = self.read_u8(addr_x);
                let value_y = self.read_u8(addr_y);
                let carry = if self.carry { 0 } else { 1 };
                let result = value_x as i16 - value_y as i16 - carry;
                self.write_u8(addr_x, result as u8);
                self.set_carry(result >= 0);
                self.zero = (result as u8) == 0;
                self.negative = (result & 0x80) != 0;
            }


            0x09 => { // OR dp, dp
                let src = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let dst = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value_src = self.read_u8(src);
                let value_dst = self.read_u8(dst);
                let result = value_dst | value_src;
                self.write_u8(dst, result);
                self.zero = result == 0;
                self.negative = (result & 0x80) != 0;
            }

            0x7A => { // ADDW YA, d
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                let value = ((high as u16) << 8) | (low as u16);
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let result = ya.wrapping_add(value);
                self.a = result as u8;
                self.y = (result >> 8) as u8;
                self.zero = result == 0;
                self.negative = (result & 0x8000) != 0;
                self.set_carry(result > 0xFFFF);
            }

            0xE1 => { // TCALL 14
                self.push_u16(self.pc);
                let addr = 0xFFC0 + (14 * 2); // TCALL 14
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                self.pc = (high as u16) << 8 | low as u16;
            }

            0x95 => { // ADC A, !a+Y
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr.wrapping_add(self.y as u16));
                let carry = if self.carry { 1 } else { 0 };
                let result = self.a as u16 + value as u16 + carry;
                self.a = result as u8;
                self.set_carry(result > 0xFF);
                self.set_flags(self.a);
            }

            0xDE => { // DBNZ d+X, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr.wrapping_add(self.x as u16));
                let result = value.wrapping_sub(1);
                self.write_u8(addr.wrapping_add(self.x as u16), result);
                if result != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x53 => { // BBS d.2, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x04) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x43 => { // BBS d.2, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x04) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x32 => { // SET1 d.1
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x02); // Set bit 1
            }

            0x97 => { // ADC A, [d]+Y
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let low = self.read_u8(addr);
                let high = self.read_u8(addr + 1);
                let final_addr = ((high as u16) << 8 | low as u16).wrapping_add(self.y as u16);
                let value = self.read_u8(final_addr);
                let carry = if self.carry { 1 } else { 0 };
                let result = self.a as u16 + value as u16 + carry;
                self.a = result as u8;
                self.set_carry(result > 0xFF);
                self.set_flags(self.a);
            }

            0x8E => { // POP PSW
                self.psw = self.pop_u8();
                // Restore flags from PSW
                self.carry = (self.psw & 0x01) != 0;
                self.zero = (self.psw & 0x02) != 0;
                self.negative = (self.psw & 0x80) != 0;
                self.overflow = (self.psw & 0x40) != 0;
            }

            0xD2 => { // SET1 d.6
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | 0x40); // Set bit 6
            }

            0xF9 => { // MOV X, d+Y
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr.wrapping_add(self.y as u16));
                self.x = value;
                self.set_flags(self.x);
            }

            0x33 => { // BBS d.1, r
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x02) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0xE3 => { // BBC d.7, r (Branch if Bit Clear)
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                if (value & 0x80) == 0 { // Test bit 7, branch if clear
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x40 => { // SETP (Set Direct Page Flag)
                self.direct_page = true;
                self.psw |= 0x20; // Set bit 5 in PSW
            }

            0x4E => { // TCLR1 !a (Test and Clear bits with Accumulator)
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                
                // Test: set flags based on (A - value)
                let result = self.a.wrapping_sub(value);
                self.negative = (result & 0x80) != 0;
                self.zero = result == 0;
                
                // Clear: write (value & ~A) back to memory
                let new_value = value & !self.a;
                self.write_u8(addr, new_value);
            }

            0xD1 => { // TCALL 13 (Table Call)
                // Calculate table address: 0xFFDE - (13 << 1) = 0xFFB4
                let table_addr = 0xFFB4;
                let low = self.read_u8(table_addr);
                let high = self.read_u8(table_addr + 1);
                let target_addr = (high as u16) << 8 | low as u16;
                
                // Push current PC onto stack
                self.push_u16(self.pc);
                
                // Jump to target address
                self.pc = target_addr;
            }

            0x36 => { // AND A, !a+Y (AND accumulator with absolute address indexed by Y)
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let indexed_addr = addr.wrapping_add(self.y as u16);
                let value = self.read_u8(indexed_addr);
                
                self.a &= value;
                self.set_flags(self.a);
            }

            0xF7 => { // LDA ($dp),Y (Load A from indirect address with Y index)
                let dp_addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                
                // Read the 16-bit pointer from direct page
                let pointer_low = self.read_u8(dp_addr);
                let pointer_high = self.read_u8(dp_addr.wrapping_add(1));
                let pointer = (pointer_high as u16) << 8 | pointer_low as u16;
                
                // Add Y index to pointer to get final address
                let final_addr = pointer.wrapping_add(self.y as u16);
                
                // Load value from final address
                let value = self.read_u8(final_addr);
                self.a = value;
                self.set_flags(self.a);
            }

            0xCF => { // MUL YA (Multiply Y and A)
                let result = (self.y as u16) * (self.a as u16);
                self.a = result as u8;          // Low byte
                self.y = (result >> 8) as u8;   // High byte
                
                // Flags affected (based on high byte Y only):
                self.negative = (self.y & 0x80) != 0;
                self.zero = self.y == 0;
                // Carry and Overflow flags NOT affected
            }

            0x98 => { // ADC dp,#imm (Add with Carry - Direct Page, Immediate)
                let immediate = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let dp_addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                
                let memory_value = self.read_u8(dp_addr);
                let carry_in = if self.carry { 1 } else { 0 };
                let result16 = memory_value as u16 + immediate as u16 + carry_in;
                let result = result16 as u8;
                
                // Set flags
                let overflow = !((memory_value ^ immediate) & 0x80) != 0 && ((memory_value ^ result) & 0x80) != 0;
                self.negative = (result & 0x80) != 0;
                self.overflow = overflow;
                self.zero = result == 0;
                self.carry = result16 > 0xFF;
                
                self.write_u8(dp_addr, result);
            }

            0xCC => { // MOV abs,Y (Move Y to Absolute Address)
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                
                self.write_u8(addr, self.y);
                // No flags affected
            }

            0xC2 => { // SET1 $dp:6 - Set bit 6 of direct page memory location
                let dp_addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                
                let value = self.read_u8(dp_addr);
                let new_value = value | (1 << 6);  // Set bit 6 to 1
                self.write_u8(dp_addr, new_value);
                // No flags affected
            }

            0xE2 => { // SET1 $dp:7 - Set bit 7 of direct page memory location
                let dp_addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                
                let value = self.read_u8(dp_addr);
                let new_value = value | (1 << 7);  // Set bit 7 to 1
                self.write_u8(dp_addr, new_value);
                // No flags affected
            }

            0xA1 => { // JST $FFCA - Jump to subroutine at fixed address
                self.push_u8((self.pc >> 8) as u8);
                self.push_u8(self.pc as u8);
                self.pc = 0xFFCA;
                // No flags affected
            }

            0x45 => { // EOR A, $abs - XOR A with absolute address
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                self.a ^= value;
                self.set_flags(self.a);
            }

            0x4C => { // LSR $abs - Logical shift right absolute address
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                self.carry = (value & 0x01) != 0;
                let result = value >> 1;
                self.write_u8(addr, result);
                self.set_flags(result);
            }

            0x5B => { // LSR $dp+X - Logical shift right direct page + X
                let dp = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let addr = (dp.wrapping_add(self.x)) as u16;
                let value = self.read_u8(addr);
                self.carry = (value & 0x01) != 0;
                let result = value >> 1;
                self.write_u8(addr, result);
                self.set_flags(result);
            }

            0x69 => { // CMP ($dp),($dp) - Compare direct page to direct page
                let src_dp = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let dst_dp = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let src_value = self.read_u8(src_dp as u16);
                let dst_value = self.read_u8(dst_dp as u16);
                let result = dst_value.wrapping_sub(src_value);
                self.carry = dst_value >= src_value;
                self.set_flags(result);
            }

            0x6C => { // ROR $abs - Rotate right absolute address
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                let old_carry = if self.carry { 0x80 } else { 0x00 };
                self.carry = (value & 0x01) != 0;
                let result = old_carry | (value >> 1);
                self.write_u8(addr, result);
                self.set_flags(result);
            }

            0x06 => { // OR A, (X) - OR A with value at address X
                let addr = self.x as u16;
                let value = self.read_u8(addr);
                self.a |= value;
                self.set_flags(self.a);
            }

            0x11 => { // TCALL 1 - Table call 1
                let addr = 0xFFCA - (1 * 2); // TCALL vector table
                self.push_u16(self.pc);
                self.pc = self.read_u16(addr);
            }

            0x12 => { // SET1 $dp.1 - Set bit 1 of direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | (1 << 1));
            }

            0x3A => { // INCW $dp - Increment word at direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u16(addr);
                let result = value.wrapping_add(1);
                self.write_u8(addr, result as u8);
                self.write_u8(addr + 1, (result >> 8) as u8);
                self.negative = (result & 0x8000) != 0;
                self.zero = result == 0;
            }

            0x42 => { // SET1 $dp.2 - Set bit 2 of direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | (1 << 2));
            }

            0x44 => { // EOR A, $dp - XOR A with direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.a ^= value;
                self.set_flags(self.a);
            }

            0x54 => { // EOR A, $dp+X - XOR A with direct page + X
                let addr = (self.read_u8(self.pc).wrapping_add(self.x)) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.a ^= value;
                self.set_flags(self.a);
            }

            0x55 => { // EOR A, $abs+X - XOR A with absolute + X
                let addr = self.read_u16(self.pc).wrapping_add(self.x as u16);
                self.pc = self.pc.wrapping_add(2);
                let value = self.read_u8(addr);
                self.a ^= value;
                self.set_flags(self.a);
            }

            0x63 => { // BBS $dp.3, $rel - Branch if bit 3 set
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & (1 << 3)) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0x9A => { // SUBW YA, $dp - Subtract word from YA
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u16(addr);
                let ya = ((self.y as u16) << 8) | (self.a as u16);
                let result = ya.wrapping_sub(value);
                self.a = result as u8;
                self.y = (result >> 8) as u8;
                self.carry = ya >= value;
                self.negative = (result & 0x8000) != 0;
                self.zero = result == 0;
            }

            0x9D => { // MOV X, SP - Move stack pointer to X
                self.x = self.sp;
                self.set_flags(self.x);
            }

            0xB2 => { // SET1 $dp.5 - Set bit 5 of direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                self.write_u8(addr, value | (1 << 5));
            }

            0xB3 => { // BBS $dp.5, $rel - Branch if bit 5 set
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & (1 << 5)) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0xB7 => { // SBC A, [$dp]+Y - Subtract with carry indirect indexed
                let dp = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let indirect_addr = self.read_u16(dp as u16);
                let addr = indirect_addr.wrapping_add(self.y as u16);
                let value = self.read_u8(addr);
                let result = self.a.wrapping_sub(value).wrapping_sub(if self.carry { 0 } else { 1 });
                self.carry = (self.a as u16) >= (value as u16 + if self.carry { 0 } else { 1 });
                self.a = result;
                self.set_flags(self.a);
            }

            0xC3 => { // BBS $dp.6, $rel - Branch if bit 6 set
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let offset = self.read_u8(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                if (value & (1 << 6)) != 0 {
                    self.pc = self.pc.wrapping_add(offset as u16);
                }
            }

            0xC9 => { // MOV $abs, X - Move X to absolute address
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                self.write_u8(addr, self.x);
            }

            0xCA => { // MOV1 $abs.bit, C - Move carry to absolute bit
                let addr = self.read_u16(self.pc);
                self.pc = self.pc.wrapping_add(2);
                let bit = (addr >> 13) as u8;
                let mem_addr = addr & 0x1FFF;
                let value = self.read_u8(mem_addr);
                if self.carry {
                    self.write_u8(mem_addr, value | (1 << bit));
                } else {
                    self.write_u8(mem_addr, value & !(1 << bit));
                }
            }

            0xD7 => { // MOV [$dp]+Y, A - Move A to indirect indexed
                let dp = self.read_u8(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let indirect_addr = self.read_u16(dp as u16);
                let addr = indirect_addr.wrapping_add(self.y as u16);
                self.write_u8(addr, self.a);
            }

            0xD9 => { // MOV $dp+Y, X - Move X to direct page + Y
                let addr = (self.read_u8(self.pc).wrapping_add(self.y)) as u16;
                self.pc = self.pc.wrapping_add(1);
                self.write_u8(addr, self.x);
            }

            0xDB => { // MOV $dp+X, Y - Move Y to direct page + X
                let addr = (self.read_u8(self.pc).wrapping_add(self.x)) as u16;
                self.pc = self.pc.wrapping_add(1);
                self.write_u8(addr, self.y);
            }

            0xDF => { // DAA - Decimal adjust accumulator
                let mut result = self.a;
                if !self.carry && (result > 0x99) {
                    result = result.wrapping_add(0x60);
                    self.carry = true;
                }
                if ((result & 0x0F) > 0x09) {
                    result = result.wrapping_add(0x06);
                }
                self.a = result;
                self.set_flags(self.a);
            }

            0xE7 => { // MOV A, [$dp+X] - Load A from indirect indexed
                let dp = self.read_u8(self.pc).wrapping_add(self.x);
                self.pc = self.pc.wrapping_add(1);
                let addr = self.read_u16(dp as u16);
                self.a = self.read_u8(addr);
                self.set_flags(self.a);
            }

            0x2B => { // ROL $dp - Rotate left direct page
                let addr = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let value = self.read_u8(addr);
                let old_carry = if self.carry { 1 } else { 0 };
                self.carry = (value & 0x80) != 0;
                let result = (value << 1) | old_carry;
                self.write_u8(addr, result);
                self.set_flags(result);
            }

            0x0E => { // TSB $addr - Test and Set Bits (absolute)
                let addr_low = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let addr_high = self.read_u8(self.pc) as u16;
                self.pc = self.pc.wrapping_add(1);
                let addr = addr_low | (addr_high << 8);
                
                let memory_value = self.read_u8(addr);
                
                // Test: Compare A with memory value (affects N and Z flags)
                let test_result = self.a.wrapping_sub(memory_value);
                self.negative = (test_result & 0x80) != 0;
                self.zero = test_result == 0;
                
                // Set: Write (A OR memory_value) back to memory
                let new_value = self.a | memory_value;
                self.write_u8(addr, new_value);
            }

            _ => panic!("Opcode no implementado: 0x{:02X}", opcode),
        }
    }

    pub fn enable_debug(&mut self) {
        self.debugger.enable_trace();
    }

    pub fn disable_debug(&mut self) {
        self.debugger.disable_trace();
    }

    pub fn print_debug_info(&self) {
        self.debugger.print_opcode_stats();
        self.debugger.print_register_trace();
        self.debugger.print_memory_changes();
        self.debugger.analyze_suspicious_patterns();
    }

    pub fn clear_debug(&mut self) {
        self.debugger.clear_stats();
    }

    // Timer system implementation based on ZXTune
    fn timer_div(prescaler: i32, n: i32) -> i32 {
        n / prescaler
    }
    
    fn timer_mul(prescaler: i32, n: i32) -> i32 {
        n * prescaler
    }
    
    fn if_0_then_256(n: i32) -> i32 {
        if n == 0 { 256 } else { n }
    }
    
    fn run_timer(&mut self, timer_idx: usize, time: i32) {
        let timer = match timer_idx {
            0 => &mut self.timer0,
            1 => &mut self.timer1,
            2 => &mut self.timer2,
            _ => return,
        };
        
        if time < timer.next_time {
            return;
        }
        
        // Debug timer execution
        if timer_idx == 0 {
            static mut TIMER_RUN_COUNT: u32 = 0;
            unsafe {
                TIMER_RUN_COUNT += 1;
                let count = TIMER_RUN_COUNT;
                if count % 10 == 0 {
                    println!("⏰ TIMER 0 RUN #{}: time={}, next_time={}, enabled={}", 
                            count, time, timer.next_time, timer.enabled);
                }
            }
        }
        
        let old_counter = timer.counter;
        let elapsed = Self::timer_div(timer.prescaler, time - timer.next_time) + 1;
        timer.next_time += Self::timer_mul(timer.prescaler, elapsed);
        
        if timer.enabled {
            let remain = Self::if_0_then_256(timer.period - timer.divider);
            let mut divider = timer.divider + elapsed;
            let over = elapsed - remain;
            
            // Debug timer calculation
            if timer_idx == 0 && over >= 0 {
                static mut TIMER_CALC_COUNT: u32 = 0;
                unsafe {
                    TIMER_CALC_COUNT += 1;
                    let count = TIMER_CALC_COUNT;
                    if count <= 5 {
                        println!("🔢 T0 CALC #{}: elapsed={}, remain={}, over={}, divider={}, period={}", 
                                count, elapsed, remain, over, timer.divider, timer.period);
                    }
                }
            }
            
            if over >= 0 {
                let n = over / timer.period.max(1);
                timer.counter = (timer.counter.wrapping_add(1 + n as u8)) & 0x0F;
                divider = over - n * timer.period;
                
                // Generate interrupt when timer overflows (like ZXTune)
                if n > 0 {
                    self.pending_interrupt = true;
                    println!("🚨 TIMER{} INTERRUPT: counter 0x{:X} -> 0x{:X}, period={}, elapsed={}, over={}, n={}", 
                            timer_idx, old_counter, timer.counter, timer.period, elapsed, over, n);
                }
            }
            timer.divider = divider;
            
            // Debug timer activity every 1000 cycles
            if timer_idx == 0 && time % 1000 == 0 && elapsed > 0 {
                println!("🔧 TIMER{} @ {}: elapsed={}, divider={}, counter=0x{:X}, enabled={}",
                        timer_idx, time, elapsed, timer.divider, timer.counter, timer.enabled);
            }
        }
    }
    
    // ✨ ZXTune-style end_frame to synchronize timers (called at end of audio buffer)
    pub fn end_frame(&mut self, buffer_size: usize) {
        // Estimate clock cycles for this buffer (32 kHz sample rate, 1024 kHz SPC clock)
        let cycles_per_sample = 32; // 1024000 / 32000 = 32 cycles per sample
        let total_cycles = buffer_size * cycles_per_sample;
        
        let old_time = self.current_time;
        // Advance time to end of frame
        self.current_time += total_cycles as i32;
        
        // Debug every frame for now
        if self.current_time % 1024 == 0 {
            println!("⏱️ END_FRAME: buffer_size={}, cycles_added={}, time: {} -> {}",
                     buffer_size, total_cycles, old_time, self.current_time);
            println!("   T0: enabled={}, period={}, divider={}, counter={}, next_time={}",
                     self.timer0.enabled, self.timer0.period, self.timer0.divider, 
                     self.timer0.counter, self.timer0.next_time);
        }
        
        // Catch all timers up to current time (like ZXTune's end_frame)
        static mut DEBUG_END_FRAME_COUNT: u32 = 0;
        unsafe {
            DEBUG_END_FRAME_COUNT += 1;
            let count = DEBUG_END_FRAME_COUNT;
            if count % 100 == 0 {
                println!("🕐 END_FRAME #{}: current_time={}, T0.next_time={}, T0.enabled={}", 
                        count, self.current_time, self.timer0.next_time, self.timer0.enabled);
            }
        }
        
        self.run_timer(0, self.current_time);
        self.run_timer(1, self.current_time);
        self.run_timer(2, self.current_time);
    }
    
    // ✨ Initialize timers from SPC RAM like ZXTune's timers_loaded()
    fn timers_loaded_from_ram(&mut self) {
        // Extract timer control register from RAM[0xF1]
        let control = self.ram[0xF1];
        
        // Configure Timer 0 (8 kHz prescaler like ZXTune)
        let period0 = if self.ram[0xFA] == 0 { 256 } else { self.ram[0xFA] as i32 };
        self.timer0.period = period0;
        self.timer0.enabled = (control & 0x01) != 0;
        self.timer0.prescaler = 128; // 8 kHz like ZXTune
        self.timer0.counter = self.ram[0xFD] & 0x0F; // 4-bit counter
        self.timer0.next_time = 1;
        self.timer0.divider = 0;
        
        // Configure Timer 1 (8 kHz prescaler like ZXTune)  
        let period1 = if self.ram[0xFB] == 0 { 256 } else { self.ram[0xFB] as i32 };
        self.timer1.period = period1;
        self.timer1.enabled = (control & 0x02) != 0;
        self.timer1.prescaler = 128; // 8 kHz like ZXTune
        self.timer1.counter = self.ram[0xFE] & 0x0F; // 4-bit counter
        self.timer1.next_time = 1;
        self.timer1.divider = 0;
        
        // Configure Timer 2 (64 kHz prescaler like ZXTune)
        let period2 = if self.ram[0xFC] == 0 { 256 } else { self.ram[0xFC] as i32 };
        self.timer2.period = period2;
        self.timer2.enabled = (control & 0x04) != 0;
        self.timer2.prescaler = 16; // 64 kHz like ZXTune
        self.timer2.counter = self.ram[0xFF] & 0x0F; // 4-bit counter
        self.timer2.next_time = 1;
        self.timer2.divider = 0;
        
        println!("✨ TIMERS INITIALIZED FROM SPC:");
        println!("  Timer 0: enabled={}, period={}, counter={}", self.timer0.enabled, self.timer0.period, self.timer0.counter);
        println!("  Timer 1: enabled={}, period={}, counter={}", self.timer1.enabled, self.timer1.period, self.timer1.counter);
        println!("  Timer 2: enabled={}, period={}, counter={}", self.timer2.enabled, self.timer2.period, self.timer2.counter);
    }
    
    // Handle timer register reads (0xFD, 0xFE, 0xFF)
    pub fn read_timer_output(&mut self, timer_idx: usize) -> u8 {
        self.run_timer(timer_idx, self.current_time);
        let counter = match timer_idx {
            0 => self.timer0.counter,
            1 => self.timer1.counter,
            2 => self.timer2.counter,
            _ => 0,
        };
        
        // Debug: Track timer polling by music driver (reduced logging)
        if counter > 0 {
            println!("📈 TIMER{} READ: PC=0x{:04X}, counter={}", 
                    timer_idx, self.pc, counter);
        }
        
        // Reset counter after read like ZXTune
        match timer_idx {
            0 => self.timer0.counter = 0,
            1 => self.timer1.counter = 0,
            2 => self.timer2.counter = 0,
            _ => {}
        }
        
        counter
    }
    
    // Handle timer target register writes (0xFA, 0xFB, 0xFC)
    pub fn write_timer_target(&mut self, timer_idx: usize, value: u8) {
        let period = Self::if_0_then_256(value as i32);
        
        // Check if period changed before running timer
        let current_period = match timer_idx {
            0 => self.timer0.period,
            1 => self.timer1.period,
            2 => self.timer2.period,
            _ => return,
        };
        
        if current_period != period {
            self.run_timer(timer_idx, self.current_time);
            
            // Update period after running timer
            match timer_idx {
                0 => self.timer0.period = period,
                1 => self.timer1.period = period,
                2 => self.timer2.period = period,
                _ => {}
            }
            
            println!("⏰ TIMER{} TARGET SET: value=0x{:02X}, period={}", 
                    timer_idx, value, period);
        }
    }
    
    // Handle control register (0xF1) to enable/disable timers
    pub fn write_control_register(&mut self, value: u8) {
        // ZXTune: Run timers before changing their state
        for i in 0..3 {
            self.run_timer(i, self.current_time);
        }
        
        self.control_register = value;
        
        // Timer enable bits: bit 0=timer0, bit 1=timer1, bit 2=timer2
        // ZXTune: Reset divider and counter when enabling a timer
        let new_timer0_enabled = (value & 0x01) != 0;
        if self.timer0.enabled != new_timer0_enabled {
            self.timer0.enabled = new_timer0_enabled;
            if new_timer0_enabled {
                self.timer0.divider = 0;
                self.timer0.counter = 0;
                println!("🔄 TIMER0 ENABLED: reset divider and counter");
            }
        }
        
        let new_timer1_enabled = (value & 0x02) != 0;
        if self.timer1.enabled != new_timer1_enabled {
            self.timer1.enabled = new_timer1_enabled;
            if new_timer1_enabled {
                self.timer1.divider = 0;
                self.timer1.counter = 0;
                println!("🔄 TIMER1 ENABLED: reset divider and counter");
            }
        }
        
        let new_timer2_enabled = (value & 0x04) != 0;
        if self.timer2.enabled != new_timer2_enabled {
            self.timer2.enabled = new_timer2_enabled;
            if new_timer2_enabled {
                self.timer2.divider = 0;
                self.timer2.counter = 0;
                println!("🔄 TIMER2 ENABLED: reset divider and counter");
            }
        }
        
        println!("⏰ TIMER CONTROL: 0x{:02X}, enabled=[{},{},{}]", 
                value, self.timer0.enabled, self.timer1.enabled, self.timer2.enabled);
        
        // Soft reset on bit 4-5
        if (value & 0x10) != 0 {
            println!("🔄 SOFT RESET bit set");
        }
        if (value & 0x20) != 0 {
            println!("🔄 HARD RESET bit set");
        }
    }
    
    // Handle timer interrupt (similar to BRK but for timer events)
    fn handle_timer_interrupt(&mut self) {
        println!("🚨 HANDLING TIMER INTERRUPT at PC=0x{:04X}", self.pc);
        
        // Push current PC and PSW to stack (like BRK instruction)
        let return_addr = self.pc;
        self.write_u8(0x0100 + self.sp as u16, (return_addr >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        self.write_u8(0x0100 + self.sp as u16, (return_addr & 0xFF) as u8);
        self.sp = self.sp.wrapping_sub(1);
        
        // Push PSW
        let psw = self.get_psw();
        self.write_u8(0x0100 + self.sp as u16, psw);
        self.sp = self.sp.wrapping_sub(1);
        
        // Set interrupt disable flag
        self.interrupt_enable = false;
        
        // Jump to timer interrupt vector (often around 0xFFFC or custom)
        // For SPC files, often the timer routine is part of the driver
        // We'll let the program handle this through normal execution
        // This essentially acts like a software interrupt
        
        println!("💥 TIMER IRQ: Pushed PC=0x{:04X}, PSW=0x{:02X}, SP=0x{:02X}", 
                return_addr, psw, self.sp);
    }
}