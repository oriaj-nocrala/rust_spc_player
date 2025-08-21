use crate::spc700::Spc700Emulator;
use std::collections::HashMap;

#[derive(Clone)]
pub struct OpcodeDebugger {
    pub opcode_stats: HashMap<u8, usize>,
    pub register_traces: Vec<RegisterState>,
    pub memory_changes: Vec<MemoryChange>,
    pub trace_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct RegisterState {
    pub pc: u16,
    pub opcode: u8,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub psw: u8,
    pub sp: u8,
    pub carry: bool,
    pub zero: bool,
    pub negative: bool,
}

#[derive(Debug, Clone)]
pub struct MemoryChange {
    pub address: u16,
    pub old_value: u8,
    pub new_value: u8,
    pub opcode: u8,
    pub pc: u16,
}

impl OpcodeDebugger {
    pub fn new() -> Self {
        Self {
            opcode_stats: HashMap::new(),
            register_traces: Vec::new(),
            memory_changes: Vec::new(),
            trace_enabled: false,
        }
    }

    pub fn enable_trace(&mut self) {
        self.trace_enabled = true;
    }

    pub fn disable_trace(&mut self) {
        self.trace_enabled = false;
    }

    pub fn record_opcode(&mut self, opcode: u8) {
        *self.opcode_stats.entry(opcode).or_insert(0) += 1;
    }


    pub fn record_memory_change(&mut self, address: u16, old_value: u8, new_value: u8, opcode: u8, pc: u16) {
        if !self.trace_enabled {
            return;
        }

        let change = MemoryChange {
            address,
            old_value,
            new_value,
            opcode,
            pc,
        };

        self.memory_changes.push(change);

        // Mantener solo los últimos 50 cambios
        if self.memory_changes.len() > 50 {
            self.memory_changes.remove(0);
        }
    }

    pub fn print_opcode_stats(&self) {
        println!("\n📊 ESTADÍSTICAS DE OPCODES:");
        println!("=========================");

        let mut sorted_opcodes: Vec<_> = self.opcode_stats.iter().collect();
        sorted_opcodes.sort_by(|a, b| b.1.cmp(a.1));

        for (opcode, count) in sorted_opcodes.iter().take(20) {
            println!("0x{:02X}: {} veces", opcode, count);
        }
    }

    pub fn print_register_trace(&self) {
        println!("\n🔍 ÚLTIMOS REGISTROS:");
        println!("====================");

        for (i, state) in self.register_traces.iter().rev().take(10).enumerate() {
            println!("{}. PC=0x{:04X} OP=0x{:02X} A=0x{:02X} X=0x{:02X} Y=0x{:02X} PSW=0x{:02X} C={} Z={} N={}", 
                     i + 1, state.pc, state.opcode, state.a, state.x, state.y, state.psw, 
                     state.carry, state.zero, state.negative);
        }
    }

    pub fn print_memory_changes(&self) {
        println!("\n💾 CAMBIOS DE MEMORIA:");
        println!("=====================");

        for change in self.memory_changes.iter().rev().take(10) {
            println!("PC=0x{:04X} OP=0x{:02X}: [0x{:04X}] 0x{:02X} -> 0x{:02X}", 
                     change.pc, change.opcode, change.address, change.old_value, change.new_value);
        }
    }

    pub fn analyze_suspicious_patterns(&self) {
        println!("\n🕵️ ANÁLISIS DE PATRONES SOSPECHOSOS:");
        println!("===================================");

        // Detectar opcodes que se ejecutan demasiado
        for (opcode, count) in &self.opcode_stats {
            if *count > 10000 {
                println!("⚠️  Opcode 0x{:02X} ejecutado {} veces (posible loop)", opcode, count);
            }
        }

        // Detectar registros que no cambian
        if let Some(last_state) = self.register_traces.last() {
            let mut a_changes = false;
            let mut x_changes = false;
            let mut y_changes = false;

            for state in &self.register_traces {
                if state.a != last_state.a { a_changes = true; }
                if state.x != last_state.x { x_changes = true; }
                if state.y != last_state.y { y_changes = true; }
            }

            if !a_changes { println!("⚠️  Registro A no ha cambiado: 0x{:02X}", last_state.a); }
            if !x_changes { println!("⚠️  Registro X no ha cambiado: 0x{:02X}", last_state.x); }
            if !y_changes { println!("⚠️  Registro Y no ha cambiado: 0x{:02X}", last_state.y); }
        }
    }

    pub fn compare_with_expected(&self, expected_registers: &[(u16, u8, u8, u8, u8)]) {
        println!("\n🔍 COMPARACIÓN CON VALORES ESPERADOS:");
        println!("===================================");

        for (expected_pc, expected_a, expected_x, expected_y, expected_psw) in expected_registers {
            if let Some(actual) = self.register_traces.iter().find(|r| r.pc == *expected_pc) {
                println!("PC=0x{:04X}:", expected_pc);
                if actual.a != *expected_a { println!("  ❌ A: esperado 0x{:02X}, actual 0x{:02X}", expected_a, actual.a); }
                if actual.x != *expected_x { println!("  ❌ X: esperado 0x{:02X}, actual 0x{:02X}", expected_x, actual.x); }
                if actual.y != *expected_y { println!("  ❌ Y: esperado 0x{:02X}, actual 0x{:02X}", expected_y, actual.y); }
                if actual.psw != *expected_psw { println!("  ❌ PSW: esperado 0x{:02X}, actual 0x{:02X}", expected_psw, actual.psw); }
            } else {
                println!("❌ PC=0x{:04X} no encontrado en trace", expected_pc);
            }
        }
    }

    pub fn clear_stats(&mut self) {
        self.opcode_stats.clear();
        self.register_traces.clear();
        self.memory_changes.clear();
    }
}