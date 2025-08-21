#[cfg(test)]
mod tests {
    use crate::spc700::Spc700Emulator;

    fn create_test_emulator() -> Spc700Emulator {
        let mut emulator = Spc700Emulator::new();
        // Initialize with some test data
        emulator.a = 0x00;
        emulator.x = 0x10;
        emulator.y = 0x20;
        emulator.pc = 0x0200;
        emulator.sp = 0xFD;
        emulator.carry = false;
        emulator.zero = false;
        emulator.negative = false;
        emulator
    }

    #[test]
    fn test_mov_a_immediate() {
        let mut emulator = create_test_emulator();
        // Set up memory: MOV A, #$42
        emulator.ram[0x0200] = 0xE8; // MOV A, #imm opcode
        emulator.ram[0x0201] = 0x42; // immediate value
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x42);
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_a_direct() {
        let mut emulator = create_test_emulator();
        // Set up memory: MOV A, $50
        emulator.ram[0x0200] = 0xE4; // MOV A, addr opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x33; // value at address $50
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x33);
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_a_absolute_plus_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x05;
        // Set up memory: MOV A, !$1000+X
        emulator.ram[0x0200] = 0xF5; // MOV A, !a+X opcode
        emulator.ram[0x0201] = 0x00; // low byte of address
        emulator.ram[0x0202] = 0x10; // high byte of address ($1000)
        emulator.ram[0x1005] = 0x77; // value at address $1000+$05 = $1005
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x77);
        assert_eq!(emulator.pc, 0x0203);
        // Check flags are set correctly
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_mov_a_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x88;
        emulator.ram[0x0200] = 0x7D; // MOV A, X opcode
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x88);
        assert_eq!(emulator.pc, 0x0201);
        // Check flags - 0x88 has bit 7 set (negative)
        assert!(!emulator.zero);
        assert!(emulator.negative);
    }

    #[test]
    fn test_mov_a_x_zero_flag() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x00;
        emulator.ram[0x0200] = 0x7D; // MOV A, X opcode
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x00);
        assert!(emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_beq_taken() {
        let mut emulator = create_test_emulator();
        emulator.zero = true; // Set zero flag
        emulator.ram[0x0200] = 0xF0; // BEQ opcode
        emulator.ram[0x0201] = 0x10; // positive offset +16
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0212); // 0x0202 + 0x10
    }

    #[test]
    fn test_beq_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.zero = false; // Clear zero flag
        emulator.ram[0x0200] = 0xF0; // BEQ opcode
        emulator.ram[0x0201] = 0x10; // positive offset +16
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202); // No branch taken
    }

    #[test]
    fn test_beq_negative_offset() {
        let mut emulator = create_test_emulator();
        emulator.zero = true;
        emulator.ram[0x0200] = 0xF0; // BEQ opcode
        emulator.ram[0x0201] = 0xF0; // negative offset -16
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x01F2); // 0x0202 + (-16)
    }

    #[test]
    fn test_bbs_bit_set() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0x83; // BBS d.4, r opcode
        emulator.ram[0x0201] = 0x50; // direct page address
        emulator.ram[0x0202] = 0x08; // relative offset +8
        emulator.ram[0x0050] = 0x10; // value with bit 4 set
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x020B); // 0x0203 + 8 (branch taken)
    }

    #[test]
    fn test_bbs_bit_clear() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0x83; // BBS d.4, r opcode
        emulator.ram[0x0201] = 0x50; // direct page address
        emulator.ram[0x0202] = 0x08; // relative offset +8
        emulator.ram[0x0050] = 0x0F; // value with bit 4 clear
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0203); // No branch taken
    }

    #[test]
    fn test_tcall_0() {
        let mut emulator = create_test_emulator();
        emulator.sp = 0xFD;
        emulator.pc = 0x0200;
        
        // Set up TCALL 0 vector at $FFDE
        emulator.ram[0xFFDE] = 0x00; // Low byte
        emulator.ram[0xFFDF] = 0x30; // High byte -> address $3000
        
        emulator.ram[0x0200] = 0x01; // TCALL 0 opcode

        emulator.execute_cycle();

        // Check PC jumped to vector address
        assert_eq!(emulator.pc, 0x3000);
        
        // Check return address was pushed to stack
        assert_eq!(emulator.sp, 0xFB); // SP decremented by 2
        assert_eq!(emulator.ram[0x01FD], 0x02); // High byte of return address
        assert_eq!(emulator.ram[0x01FC], 0x01); // Low byte of return address (PC was incremented to 0x0201)
    }

    #[test]
    fn test_tcall_9() {
        let mut emulator = create_test_emulator();
        emulator.sp = 0xFD;
        emulator.pc = 0x0200;
        
        // Set up TCALL 9 vector at $FFCC
        emulator.ram[0xFFCC] = 0x00; // Low byte
        emulator.ram[0xFFCD] = 0x40; // High byte -> address $4000
        
        emulator.ram[0x0200] = 0x91; // TCALL 9 opcode

        emulator.execute_cycle();

        // Check PC jumped to vector address
        assert_eq!(emulator.pc, 0x4000);
        
        // Check return address was pushed to stack
        assert_eq!(emulator.sp, 0xFB);
        assert_eq!(emulator.ram[0x01FD], 0x02); // High byte
        assert_eq!(emulator.ram[0x01FC], 0x01); // Low byte
    }

    #[test]
    fn test_adc_direct() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.carry = false;
        
        emulator.ram[0x0200] = 0x84; // ADC A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x20; // value to add
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x30); // 0x10 + 0x20
        assert!(!emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_adc_with_carry() {
        let mut emulator = create_test_emulator();
        emulator.a = 0xFF;
        emulator.carry = true;
        
        emulator.ram[0x0200] = 0x84; // ADC A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x01; // value to add
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x01); // 0xFF + 0x01 + 1 = 0x101 -> 0x01
        assert!(emulator.carry); // Overflow occurred
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_call_and_ret() {
        let mut emulator = create_test_emulator();
        emulator.sp = 0xFD;
        emulator.pc = 0x0200;
        
        // Test CALL
        emulator.ram[0x0200] = 0x3F; // CALL !a opcode
        emulator.ram[0x0201] = 0x00; // Low byte of address
        emulator.ram[0x0202] = 0x30; // High byte of address -> $3000

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x3000);
        assert_eq!(emulator.sp, 0xFB);
        
        // Test RET
        emulator.ram[0x3000] = 0x6F; // RET opcode
        emulator.pc = 0x3000;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0203); // Return to after CALL instruction
        assert_eq!(emulator.sp, 0xFD); // Stack pointer restored
    }

    #[test]
    fn test_clrc() {
        let mut emulator = create_test_emulator();
        emulator.carry = true;
        emulator.ram[0x0200] = 0x60; // CLRC opcode
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert!(!emulator.carry);
        assert_eq!(emulator.pc, 0x0201);
    }

    #[test]
    fn test_mov_x_immediate() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0xCD; // MOV X, #imm opcode
        emulator.ram[0x0201] = 0x55; // immediate value
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.x, 0x55);
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_y_immediate() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0x8D; // MOV Y, #imm opcode
        emulator.ram[0x0201] = 0x66; // immediate value
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.y, 0x66);
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_addr_a() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x77;
        emulator.ram[0x0200] = 0xC4; // MOV addr, A opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0x77); // Value stored at address
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_addr_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x88;
        emulator.ram[0x0200] = 0xD4; // MOV addr, X opcode
        emulator.ram[0x0201] = 0x60; // direct address
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0060], 0x88); // Value stored at address
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_addr_y() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x99;
        emulator.ram[0x0200] = 0xCB; // MOV d, Y opcode
        emulator.ram[0x0201] = 0x70; // direct address
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0070], 0x99); // Value stored at address
        assert_eq!(emulator.pc, 0x0202);
    }

    #[test]
    fn test_mov_a_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x03;
        emulator.ram[0x0200] = 0xF4; // MOV A, addr+X opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0053] = 0xAA; // value at address $50+$03 = $53
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0xAA);
        assert_eq!(emulator.pc, 0x0202);
        // Check flags - 0xAA has bit 7 set (negative)
        assert!(!emulator.zero);
        assert!(emulator.negative);
    }

    #[test]
    fn test_mov_a_indirect_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x50; // X register contains the address directly
        emulator.ram[0x0200] = 0xE6; // MOV A, (X) opcode
        emulator.ram[0x0050] = 0xBB; // Value at address pointed to by X
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0xBB);
        assert_eq!(emulator.pc, 0x0201);
    }

    #[test]
    fn test_bcc_taken() {
        let mut emulator = create_test_emulator();
        emulator.carry = false; // Clear carry flag
        emulator.ram[0x0200] = 0x90; // BCC opcode
        emulator.ram[0x0201] = 0x10; // positive offset +16
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0212); // 0x0202 + 0x10 (branch taken)
    }

    #[test]
    fn test_bcc_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.carry = true; // Set carry flag
        emulator.ram[0x0200] = 0x90; // BCC opcode
        emulator.ram[0x0201] = 0x10; // positive offset +16
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202); // No branch taken
    }

    // TDD: Test for BPL (Branch if Plus/Positive) - opcode 0x10
    #[test]
    fn test_bpl_taken() {
        let mut emulator = create_test_emulator();
        emulator.negative = false; // Clear negative flag (Plus/Positive)
        emulator.ram[0x0200] = 0x10; // BPL opcode
        emulator.ram[0x0201] = 0x08; // positive offset +8
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x020A); // 0x0202 + 8 (branch taken)
    }

    #[test]
    fn test_bpl_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.negative = true; // Set negative flag (Negative)
        emulator.ram[0x0200] = 0x10; // BPL opcode
        emulator.ram[0x0201] = 0x08; // positive offset +8
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202); // No branch taken (negative flag set)
    }

    #[test]
    fn test_bpl_negative_offset() {
        let mut emulator = create_test_emulator();
        emulator.negative = false; // Clear negative flag
        emulator.ram[0x0200] = 0x10; // BPL opcode
        emulator.ram[0x0201] = 0xFA; // negative offset -6 (0xFA = -6 in i8)
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x01FC); // 0x0202 + (-6) = 0x01FC
    }

    // TDD: Test for BMI (Branch if Minus/Negative) - opcode 0x30
    #[test]
    fn test_bmi_taken() {
        let mut emulator = create_test_emulator();
        emulator.negative = true; // Set negative flag (Minus/Negative)
        emulator.ram[0x0200] = 0x30; // BMI opcode
        emulator.ram[0x0201] = 0x0C; // positive offset +12
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x020E); // 0x0202 + 12 (branch taken)
    }

    #[test]
    fn test_bmi_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.negative = false; // Clear negative flag (Plus/Positive)
        emulator.ram[0x0200] = 0x30; // BMI opcode
        emulator.ram[0x0201] = 0x0C; // positive offset +12
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202); // No branch taken (negative flag clear)
    }

    #[test]
    fn test_bmi_negative_offset() {
        let mut emulator = create_test_emulator();
        emulator.negative = true; // Set negative flag
        emulator.ram[0x0200] = 0x30; // BMI opcode
        emulator.ram[0x0201] = 0xF8; // negative offset -8 (0xF8 = -8 in i8)
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x01FA); // 0x0202 + (-8) = 0x01FA
    }

    // TDD: Test for BBC d.7, r (Branch if Bit 7 Clear) - opcode 0xFF
    #[test]
    fn test_bbc_d7_r_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0xFF; // BBC d.7, r opcode
        emulator.ram[0x0201] = 0x80; // direct page address
        emulator.ram[0x0202] = 0x10; // relative offset +16
        emulator.ram[0x0080] = 0x7F; // value with bit 7 clear (01111111)
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        // PC should be 0x0203 + 16 = 0x0213
        assert_eq!(emulator.pc, 0x0213);
    }

    #[test]
    fn test_bbc_d7_r_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0xFF; // BBC d.7, r opcode
        emulator.ram[0x0201] = 0x80; // direct page address
        emulator.ram[0x0202] = 0x10; // relative offset +16
        emulator.ram[0x0080] = 0xFF; // value with bit 7 set (11111111)
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        // PC should be 0x0203 (no branch)
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for AND A, d+X - opcode 0x34
    #[test]
    fn test_and_a_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100;
        emulator.x = 0x05;
        emulator.ram[0x0200] = 0x34; // AND A, d+X opcode
        emulator.ram[0x0201] = 0x40; // direct page address
        emulator.ram[0x0045] = 0b10101010; // value at address $40+$05 = $45
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10001000); // 0b11001100 & 0b10101010
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for CMP A, [d]+Y - opcode 0x77
    #[test]
    fn test_cmp_a_indirect_indexed_y() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x50;
        emulator.y = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x77; // CMP A, [d]+Y opcode
        emulator.ram[0x0201] = 0x30; // direct page address `d`

        // The address of the pointer is at 0x30.
        // The pointer value is at 0x0030 and 0x0031.
        // Let's say the pointer is to 0x1000.
        emulator.ram[0x0030] = 0x00; // low byte of pointer
        emulator.ram[0x0031] = 0x10; // high byte of pointer

        // The final address is pointer + Y = 0x1000 + 0x05 = 0x1005
        // Case: A > val (0x50 > 0x40) -> C=1, Z=0, N=0
        emulator.ram[0x1005] = 0x40;
        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202);
        assert!(emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for BBS d.5, r - opcode 0xA3
    #[test]
    fn test_bbs_d5_r_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0xA3; // BBS d.5, r opcode
        emulator.ram[0x0201] = 0x60; // direct page address
        emulator.ram[0x0202] = 0x0A; // relative offset +10
        emulator.ram[0x0060] = 0b00100000; // value with bit 5 set
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x020D); // 0x0203 + 10 (branch taken)
    }

    #[test]
    fn test_bbs_d5_r_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0xA3; // BBS d.5, r opcode
        emulator.ram[0x0201] = 0x60; // direct page address
        emulator.ram[0x0202] = 0x0A; // relative offset +10
        emulator.ram[0x0060] = 0b11011111; // value with bit 5 clear
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0203); // No branch taken
    }

    // TDD: Test for BBS d.1, r - opcode 0x23
    #[test]
    fn test_bbs_d1_r_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0x23; // BBS d.1, r opcode
        emulator.ram[0x0201] = 0x70; // direct page address
        emulator.ram[0x0202] = 0x12; // relative offset +18
        emulator.ram[0x0070] = 0b00000010; // value with bit 1 set
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0215); // 0x0203 + 18 (branch taken)
    }

    #[test]
    fn test_bbs_d1_r_not_taken() {
        let mut emulator = create_test_emulator();
        emulator.ram[0x0200] = 0x23; // BBS d.1, r opcode
        emulator.ram[0x0201] = 0x70; // direct page address
        emulator.ram[0x0202] = 0x12; // relative offset +18
        emulator.ram[0x0070] = 0b11111101; // value with bit 1 clear
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0203); // No branch taken
    }

    // TDD: Test for ADC (X), (Y) - opcode 0x99
    #[test]
    fn test_adc_indirect_xy() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x50;
        emulator.y = 0x60;
        emulator.carry = true;
        emulator.ram[0x0050] = 0x10;
        emulator.ram[0x0060] = 0x20;
        emulator.ram[0x0200] = 0x99; // ADC (X), (Y) opcode
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0x31); // 0x10 + 0x20 + 1 (carry)
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for AND A, [d+X] - opcode 0x27
    #[test]
    fn test_and_a_indirect_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x27; // AND A, [d+X] opcode
        emulator.ram[0x0201] = 0x30; // direct page address `d`

        // The address of the pointer is at d+X = 0x30 + 0x05 = 0x35
        // Let's say the pointer is to 0x1500.
        emulator.ram[0x0035] = 0x00; // low byte of pointer
        emulator.ram[0x0036] = 0x15; // high byte of pointer

        // The value to be ANDed is at 0x1500
        emulator.ram[0x1500] = 0b10101010;
        
        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10001000); // 0b11001100 & 0b10101010
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for AND A, #i - opcode 0x28
    #[test]
    fn test_and_a_immediate() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100;
        emulator.ram[0x0200] = 0x28; // AND A, #i opcode
        emulator.ram[0x0201] = 0b10101010; // immediate value
        emulator.pc = 0x0200;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10001000); // 0b11001100 & 0b10101010
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for OR1 C, /m.b - opcode 0x2A
    #[test]
    fn test_or1_c_not_m_b() {
        let mut emulator = create_test_emulator();
        emulator.carry = false;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x2A; // OR1 C, /m.b opcode

        // operand m: address=0x0500, bit=5
        // m = (5 << 13) | 0x0500 = 0xA500
        let m = 0xA500u16;
        emulator.ram[0x0201] = (m & 0xFF) as u8; // low byte of m
        emulator.ram[0x0202] = (m >> 8) as u8; // high byte of m

        // value at address 0x0500, with bit 5 clear
        emulator.ram[0x0500] = 0b11011111;

        emulator.execute_cycle();

        // C = C | ~bit -> C = false | ~0 -> C = false | 1 -> C = true
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for MOV SP, X - opcode 0xBD
    #[test]
    fn test_mov_sp_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0xAB;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xBD; // MOV SP, X opcode

        emulator.execute_cycle();

        assert_eq!(emulator.sp, 0xAB);
        assert_eq!(emulator.pc, 0x0201);
    }

    // TDD: Test for AND A, !a+X - opcode 0x35
    #[test]
    fn test_and_a_absolute_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x35; // AND A, !a+X opcode
        emulator.ram[0x0201] = 0x00; // low byte of address
        emulator.ram[0x0202] = 0x15; // high byte of address -> 0x1500

        // The value to be ANDed is at 0x1500 + 0x05 = 0x1505
        emulator.ram[0x1505] = 0b10101010;
        
        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10001000); // 0b11001100 & 0b10101010
        assert_eq!(emulator.pc, 0x0203);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for ASL !a - opcode 0x0C
    #[test]
    fn test_asl_absolute() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x0C; // ASL !a opcode
        emulator.ram[0x0201] = 0x00; // low byte of address
        emulator.ram[0x0202] = 0x15; // high byte of address -> 0x1500

        // value to be shifted is at 0x1500
        emulator.ram[0x1500] = 0b10101010;
        
        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x1500], 0b01010100); // 0b10101010 << 1
        assert_eq!(emulator.pc, 0x0203);
        assert!(emulator.carry); // Bit 7 was 1
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for ROL !a - opcode 0x2C
    #[test]
    fn test_rol_absolute() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x2C; // ROL !a opcode
        emulator.ram[0x0201] = 0x00; // low byte of address
        emulator.ram[0x0202] = 0x15; // high byte of address -> 0x1500

        // value to be shifted is at 0x1500
        emulator.ram[0x1500] = 0b10101010;
        emulator.carry = true; // set carry to 1
        
        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x1500], 0b01010101); // 0b10101010 rotated left with carry
        assert_eq!(emulator.pc, 0x0203);
        assert!(emulator.carry); // Bit 7 was 1
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for OR A, d - opcode 0x04
    #[test]
    fn test_or_a_direct() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x04; // OR A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address

        // value to be ORed is at 0x0050
        emulator.ram[0x0050] = 0b10101010;
        
        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b11101110);
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for OR d, #i - opcode 0x18
    #[test]
    fn test_or_direct_immediate() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x18; // OR d, #i opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0202] = 0b10101010; // immediate value

        // value to be ORed is at 0x0050
        emulator.ram[0x0050] = 0b11001100;
        
        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0b11101110);
        assert_eq!(emulator.pc, 0x0203);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    // TDD: Test for MOV1 C, m.b - opcode 0xAA
    #[test]
    fn test_mov1_c_m_b() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xAA; // MOV1 C, m.b opcode

        // operand m: address=0x0500, bit=3
        // m = (3 << 13) | 0x0500 = 0x6500
        let m = 0x6500u16;
        emulator.ram[0x0201] = (m & 0xFF) as u8; // low byte of m
        emulator.ram[0x0202] = (m >> 8) as u8; // high byte of m

        // value at address 0x0500, with bit 3 set
        emulator.ram[0x0500] = 0b00001000;

        emulator.execute_cycle();

        // C = bit -> C = 1
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for EOR1 C, m.b - opcode 0x8A
    #[test]
    fn test_eor1_c_m_b() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.carry = true;
        emulator.ram[0x0200] = 0x8A; // EOR1 C, m.b opcode

        // operand m: address=0x0500, bit=3
        // m = (3 << 13) | 0x0500 = 0x6500
        let m = 0x6500u16;
        emulator.ram[0x0201] = (m & 0xFF) as u8; // low byte of m
        emulator.ram[0x0202] = (m >> 8) as u8; // high byte of m

        // value at address 0x0500, with bit 3 set
        emulator.ram[0x0500] = 0b00001000;

        emulator.execute_cycle();

        // C = C EOR bit -> C = 1 EOR 1 -> C = 0
        assert!(!emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for NOT1 m.b - opcode 0xEA
    #[test]
    fn test_not1_m_b() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xEA; // NOT1 m.b opcode

        // operand m: address=0x0500, bit=3
        // m = (3 << 13) | 0x0500 = 0x6500
        let m = 0x6500u16;
        emulator.ram[0x0201] = (m & 0xFF) as u8; // low byte of m
        emulator.ram[0x0202] = (m >> 8) as u8; // high byte of m

        // value at address 0x0500, with bit 3 set
        emulator.ram[0x0500] = 0b00001000;

        emulator.execute_cycle();

        // bit is inverted -> 0b00001000 -> 0b00000000
        assert_eq!(emulator.ram[0x0500], 0b00000000);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for MOV d, #i - opcode 0x8F
    #[test]
    fn test_mov_direct_immediate() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x8F; // MOV d, #i opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0202] = 0xAA; // immediate value

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0xAA);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for MOV d, X - opcode 0xD8
    #[test]
    fn test_mov_direct_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0xBB;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xD8; // MOV d, X opcode
        emulator.ram[0x0201] = 0x50; // direct address

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0xBB);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for MOV X, d - opcode 0xF8
    #[test]
    fn test_mov_x_direct() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xF8; // MOV X, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0xCC; // value at address

        emulator.execute_cycle();

        assert_eq!(emulator.x, 0xCC);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for MOV Y, d - opcode 0xEB
    #[test]
    fn test_mov_y_direct() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xEB; // MOV Y, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0xDD; // value at address

        emulator.execute_cycle();

        assert_eq!(emulator.y, 0xDD);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for MOV Y, d+X - opcode 0xFB
    #[test]
    fn test_mov_y_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xFB; // MOV Y, d+X opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0055] = 0xEE; // value at address

        emulator.execute_cycle();

        assert_eq!(emulator.y, 0xEE);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for MOV [d+X], A - opcode 0xC7
    #[test]
    fn test_mov_indirect_indexed_x_a() {
        let mut emulator = create_test_emulator();
        emulator.a = 0xFF;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xC7; // MOV [d+X], A opcode
        emulator.ram[0x0201] = 0x30; // direct page address `d`

        // The address of the pointer is at d+X = 0x30 + 0x05 = 0x35
        // Let's say the pointer is to 0x1500.
        emulator.ram[0x0035] = 0x00; // low byte of pointer
        emulator.ram[0x0036] = 0x15; // high byte of pointer

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x1500], 0xFF);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for MOV (X)+, A - opcode 0xAF
    #[test]
    fn test_mov_x_plus_a() {
        let mut emulator = create_test_emulator();
        emulator.a = 0xFF;
        emulator.x = 0x50;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xAF; // MOV (X)+, A opcode

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0xFF);
        assert_eq!(emulator.x, 0x51);
        assert_eq!(emulator.pc, 0x0201);
    }

    // TDD: Test for MOV A, (X)+ - opcode 0xBF
    #[test]
    fn test_mov_a_x_plus() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x50;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xBF; // MOV A, (X)+ opcode
        emulator.ram[0x0050] = 0xEE;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0xEE);
        assert_eq!(emulator.x, 0x51);
        assert_eq!(emulator.pc, 0x0201);
    }

    // TDD: Test for DEC A - opcode 0x9C
    #[test]
    fn test_dec_a() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x9C; // DEC A opcode

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x0F);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for DEC X - opcode 0x1D
    #[test]
    fn test_dec_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x1D; // DEC X opcode

        emulator.execute_cycle();

        assert_eq!(emulator.x, 0x0F);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for DEC Y - opcode 0xDC
    #[test]
    fn test_dec_y() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xDC; // DEC Y opcode

        emulator.execute_cycle();

        assert_eq!(emulator.y, 0x0F);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for DEC d - opcode 0x8B
    #[test]
    fn test_dec_direct() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x8B; // DEC d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0x0F);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for DEC d+X - opcode 0x9B
    #[test]
    fn test_dec_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x9B; // DEC d+X opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0055] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0055], 0x0F);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for DEC !a - opcode 0x8C
    #[test]
    fn test_dec_absolute() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x8C; // DEC !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x1500], 0x0F);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for INC A - opcode 0xBC
    #[test]
    fn test_inc_a() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xBC; // INC A opcode

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x11);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for INC X - opcode 0x3D
    #[test]
    fn test_inc_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x3D; // INC X opcode

        emulator.execute_cycle();

        assert_eq!(emulator.x, 0x11);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for INC Y - opcode 0xFC
    #[test]
    fn test_inc_y() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xFC; // INC Y opcode

        emulator.execute_cycle();

        assert_eq!(emulator.y, 0x11);
        assert_eq!(emulator.pc, 0x0201);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for INC d - opcode 0xAB
    #[test]
    fn test_inc_direct() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xAB; // INC d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0x11);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for INC d+X - opcode 0xBB
    #[test]
    fn test_inc_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xBB; // INC d+X opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0055] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0055], 0x11);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for INC !a - opcode 0xAC
    #[test]
    fn test_inc_absolute() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xAC; // INC !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x1500], 0x11);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP X, #i - opcode 0xC8
    #[test]
    fn test_cmp_x_immediate() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xC8; // CMP X, #i opcode
        emulator.ram[0x0201] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP X, d - opcode 0x3E
    #[test]
    fn test_cmp_x_direct() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x3E; // CMP X, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP X, !a - opcode 0x1E
    #[test]
    fn test_cmp_x_absolute() {
        let mut emulator = create_test_emulator();
        emulator.x = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x1E; // CMP X, !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP Y, #i - opcode 0xAD
    #[test]
    fn test_cmp_y_immediate() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xAD; // CMP Y, #i opcode
        emulator.ram[0x0201] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP Y, d - opcode 0x7E
    #[test]
    fn test_cmp_y_direct() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x7E; // CMP Y, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP Y, !a - opcode 0x5E
    #[test]
    fn test_cmp_y_absolute() {
        let mut emulator = create_test_emulator();
        emulator.y = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x5E; // CMP Y, !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP A, #i - opcode 0x68
    #[test]
    fn test_cmp_a_immediate() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x68; // CMP A, #i opcode
        emulator.ram[0x0201] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP A, d - opcode 0x64
    #[test]
    fn test_cmp_a_direct() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x64; // CMP A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP A, d+X - opcode 0x74
    #[test]
    fn test_cmp_a_direct_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x74; // CMP A, d+X opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0055] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for CMP A, !a - opcode 0x65
    #[test]
    fn test_cmp_a_absolute() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x65; // CMP A, !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP A, !a+X - opcode 0x75
    #[test]
    fn test_cmp_a_absolute_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x75; // CMP A, !a+X opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1505] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP A, !a+Y - opcode 0x76
    #[test]
    fn test_cmp_a_absolute_indexed_y() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.y = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x76; // CMP A, !a+Y opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1505] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for CMP A, (X) - opcode 0x66
    #[test]
    fn test_cmp_a_indirect_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.x = 0x50;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x66; // CMP A, (X) opcode
        emulator.ram[0x0050] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0201);
    }

    // TDD: Test for CMP A, [d+X] - opcode 0x67
    #[test]
    fn test_cmp_a_indirect_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.x = 0x05;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x67; // CMP A, [d+X] opcode
        emulator.ram[0x0201] = 0x30; // direct page address `d`

        // The address of the pointer is at d+X = 0x30 + 0x05 = 0x35
        // Let's say the pointer is to 0x1500.
        emulator.ram[0x0035] = 0x00; // low byte of pointer
        emulator.ram[0x0036] = 0x15; // high byte of pointer

        emulator.ram[0x1500] = 0x10;

        emulator.execute_cycle();

        assert!(emulator.zero);
        assert!(!emulator.negative);
        assert!(emulator.carry);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for SBC A, #i - opcode 0xA8
    #[test]
    fn test_sbc_a_immediate() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.carry = true;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xA8; // SBC A, #i opcode
        emulator.ram[0x0201] = 0x05;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x0B);
        assert!(emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for SBC A, d - opcode 0xA4
    #[test]
    fn test_sbc_a_direct() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.carry = true;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xA4; // SBC A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x05;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x0B);
        assert!(emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
        assert_eq!(emulator.pc, 0x0202);
    }

    // TDD: Test for SBC A, !a - opcode 0xA5
    #[test]
    fn test_sbc_a_absolute() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.carry = true;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xA5; // SBC A, !a opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1500] = 0x05;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x0B);
        assert!(emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for SBC A, !a+X - opcode 0xB5
    #[test]
    fn test_sbc_a_absolute_indexed_x() {
        let mut emulator = create_test_emulator();
        emulator.a = 0x10;
        emulator.x = 0x05;
        emulator.carry = true;
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xB5; // SBC A, !a+X opcode
        emulator.ram[0x0201] = 0x00;
        emulator.ram[0x0202] = 0x15;
        emulator.ram[0x1505] = 0x05;

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x0B);
        assert!(emulator.carry);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
        assert_eq!(emulator.pc, 0x0203);
    }

    // TDD: Test for EOR A, #i - opcode 0x48
    #[test]
    fn test_eor_a_immediate() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100; // 0xCC
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x48; // EOR A, #i opcode
        emulator.ram[0x0201] = 0b10101010; // 0xAA immediate value

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b01100110); // 0xCC XOR 0xAA = 0x66
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_eor_a_immediate_zero_result() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100; // 0xCC
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x48; // EOR A, #i opcode
        emulator.ram[0x0201] = 0b11001100; // 0xCC immediate value (same as A)

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x00); // 0xCC XOR 0xCC = 0x00
        assert_eq!(emulator.pc, 0x0202);
        assert!(emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_eor_a_immediate_negative_result() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b01111111; // 0x7F
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x48; // EOR A, #i opcode
        emulator.ram[0x0201] = 0b11111111; // 0xFF immediate value

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10000000); // 0x7F XOR 0xFF = 0x80
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative);
    }

    // TDD: Test for AND A, d - opcode 0x24
    #[test]
    fn test_and_a_direct() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100; // 0xCC
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x24; // AND A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0b10101010; // 0xAA value at address

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0b10001000); // 0xCC & 0xAA = 0x88
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    #[test]
    fn test_and_a_direct_zero_result() {
        let mut emulator = create_test_emulator();
        emulator.a = 0b11001100; // 0xCC
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x24; // AND A, d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0b00110011; // 0x33 value at address

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x00); // 0xCC & 0x33 = 0x00
        assert_eq!(emulator.pc, 0x0202);
        assert!(emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for MOV A, !a - opcode 0xE5
    #[test]
    fn test_mov_a_absolute() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xE5; // MOV A, !a opcode
        emulator.ram[0x0201] = 0x00; // low byte of absolute address
        emulator.ram[0x0202] = 0x15; // high byte of absolute address -> 0x1500
        emulator.ram[0x1500] = 0x88; // value at absolute address

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x88);
        assert_eq!(emulator.pc, 0x0203);
        assert!(!emulator.zero);
        assert!(emulator.negative); // Bit 7 is set
    }

    #[test]
    fn test_mov_a_absolute_zero_value() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0xE5; // MOV A, !a opcode
        emulator.ram[0x0201] = 0x00; // low byte of absolute address
        emulator.ram[0x0202] = 0x15; // high byte of absolute address -> 0x1500
        emulator.ram[0x1500] = 0x00; // zero value at absolute address

        emulator.execute_cycle();

        assert_eq!(emulator.a, 0x00);
        assert_eq!(emulator.pc, 0x0203);
        assert!(emulator.zero);
        assert!(!emulator.negative);
    }

    // TDD: Test for BRA r - opcode 0x2F
    #[test]
    fn test_bra_positive_offset() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x2F; // BRA r opcode
        emulator.ram[0x0201] = 0x10; // positive offset +16

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0212); // 0x0202 + 0x10 = 0x0212
    }

    #[test]
    fn test_bra_negative_offset() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x2F; // BRA r opcode
        emulator.ram[0x0201] = 0xF0; // negative offset -16 (0xF0 = -16 in i8)

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x01F2); // 0x0202 + (-16) = 0x01F2
    }

    #[test]
    fn test_bra_zero_offset() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x2F; // BRA r opcode
        emulator.ram[0x0201] = 0x00; // zero offset

        emulator.execute_cycle();

        assert_eq!(emulator.pc, 0x0202); // 0x0202 + 0 = 0x0202
    }

    // TDD: Test for LSR d - opcode 0x4B
    #[test]
    fn test_lsr_direct() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x4B; // LSR d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0b10101010; // 0xAA value to be shifted

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0b01010101); // 0xAA >> 1 = 0x55
        assert_eq!(emulator.pc, 0x0202);
        assert!(!emulator.carry); // LSB was 0
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_lsr_direct_with_carry() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x4B; // LSR d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0b10101011; // 0xAB value to be shifted (LSB = 1)

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0b01010101); // 0xAB >> 1 = 0x55
        assert_eq!(emulator.pc, 0x0202);
        assert!(emulator.carry); // LSB was 1
        assert!(!emulator.zero);
        assert!(!emulator.negative);
    }

    #[test]
    fn test_lsr_direct_zero_result() {
        let mut emulator = create_test_emulator();
        emulator.pc = 0x0200;
        emulator.ram[0x0200] = 0x4B; // LSR d opcode
        emulator.ram[0x0201] = 0x50; // direct address
        emulator.ram[0x0050] = 0x01; // value to be shifted

        emulator.execute_cycle();

        assert_eq!(emulator.ram[0x0050], 0x00); // 0x01 >> 1 = 0x00
        assert_eq!(emulator.pc, 0x0202);
        assert!(emulator.carry); // LSB was 1
        assert!(emulator.zero);
        assert!(!emulator.negative);
    }
}
