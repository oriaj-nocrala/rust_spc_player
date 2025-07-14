use crate::dsp::Dsp;
use crate::spc::SpcFile;

#[allow(dead_code)]
pub enum AddressingMode {
    Immediate,
    Direct,
    Absolute,
    Indirect,
    IndexedX,
    IndexedY,
}

#[allow(dead_code)]
pub struct Spc700Emulator {
    pub ram: [u8; 0x10000],
    pub dsp_registers: [u8; 128],
    pub dsp: Dsp,
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub psw: u8,
    pub sp: u8,
    pub carry: bool,
    pub zero: bool,
    pub negative: bool,
}

#[allow(dead_code)]
impl Spc700Emulator {
    pub fn new() -> Self {
        Self {
            ram: [0; 0x10000],
            dsp_registers: [0; 128],
            dsp: Dsp::new(),
            pc: 0,
            a: 0,
            x: 0,
            y: 0,
            psw: 0,
            sp: 0,
            carry: false,
            zero: false,
            negative: false,
        }
    }
    
    pub fn load_spc(&mut self, spc: &SpcFile) {
        self.ram = spc.ram;
        self.dsp_registers = spc.dsp_registers;
        self.pc = spc.header.pc_register;
        self.a = spc.header.a_register;
        self.x = spc.header.x_register;
        self.y = spc.header.y_register;
        self.psw = spc.header.psw_register;
        self.sp = spc.header.sp_register;
    }

    fn set_flags(&mut self, value: u8) {
        self.zero = value == 0;
        self.negative = (value & 0x80) != 0;
    }
    
    fn get_address(&mut self, addressing_mode: &AddressingMode) -> u16 {
        match addressing_mode {
            AddressingMode::Immediate => {
                let addr = self.pc;
                self.pc = self.pc.wrapping_add(1);
                addr
            }
            AddressingMode::Direct => {
                let addr = self.ram[self.pc as usize] as u16;
                self.pc = self.pc.wrapping_add(1);
                addr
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
        }
    }

    fn read_u8(&self, addr: u16) -> u8 {
        self.ram[addr as usize]
    }

    fn write_u8(&mut self, addr: u16, value: u8) {
        self.ram[addr as usize] = value;
    }

    pub fn execute_cycle(&mut self) {
        let opcode = self.read_u8(self.pc);
        self.pc = self.pc.wrapping_add(1);

        match opcode {
            // NOP
            0x00 => { /* NOP */ }

            // MOV A, ...
            0xE8 => { // MOV A, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.a = self.read_u8(addr);
            }
            0xE4 => { // MOV A, addr
                let addr = self.get_address(&AddressingMode::Direct);
                self.a = self.read_u8(addr);
            }
            0xF4 => { // MOV A, addr+X
                let addr = self.get_address(&AddressingMode::IndexedX);
                self.a = self.read_u8(addr);
            }
            0xE6 => { // MOV A, (X)
                let addr = self.get_address(&AddressingMode::Indirect);
                self.a = self.read_u8(addr);
            }

            // MOV X, ...
            0xCD => { // MOV X, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.x = self.read_u8(addr);
            }

            // MOV Y, ...
            0x8D => { // MOV Y, #imm
                let addr = self.get_address(&AddressingMode::Immediate);
                self.y = self.read_u8(addr);
            }

            // MOV addr, ...
            0xC4 => { // MOV addr, A
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.a);
            }
            0xD4 => { // MOV addr, X
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.x);
            }
            0x8F => { // MOV addr, Y
                let addr = self.get_address(&AddressingMode::Direct);
                self.write_u8(addr, self.y);
            }

            _ => { /* Instrucción no implementada */ }
        }
    }
}