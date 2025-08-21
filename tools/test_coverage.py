#!/usr/bin/env python3
"""
SPC700 Test Coverage Analysis Tool

This tool analyzes which opcodes are implemented and which have tests,
providing a clear coverage report.
"""

import re
import os
from pathlib import Path

def extract_implemented_opcodes(spc700_file):
    """Extract all implemented opcodes from spc700.rs"""
    implemented = {}
    
    with open(spc700_file, 'r') as f:
        content = f.read()
    
    # Find all opcode matches in the execute_cycle function
    pattern = r'0x([0-9A-Fa-f]{2})\s*=>\s*\{\s*//\s*([^}]+)'
    matches = re.findall(pattern, content)
    
    for opcode_hex, comment in matches:
        opcode = f"0x{opcode_hex.upper()}"
        instruction = comment.strip()
        implemented[opcode] = instruction
    
    return implemented

def extract_tested_opcodes(test_file):
    """Extract opcodes that have tests from test_spc700.rs"""
    tested = {}
    
    with open(test_file, 'r') as f:
        content = f.read()
    
    # Find test functions and their opcodes
    test_functions = re.findall(r'fn\s+(test_[^(]+)', content)
    
    # Map opcode values in test functions
    opcode_pattern = r'0x([0-9A-Fa-f]{2})'
    
    for test_name in test_functions:
        # Find the test function body
        func_start = content.find(f"fn {test_name}")
        if func_start == -1:
            continue
            
        # Find the opening brace and matching closing brace
        brace_start = content.find('{', func_start)
        if brace_start == -1:
            continue
            
        # Simple brace matching (not perfect but works for our case)
        brace_count = 1
        pos = brace_start + 1
        while pos < len(content) and brace_count > 0:
            if content[pos] == '{':
                brace_count += 1
            elif content[pos] == '}':
                brace_count -= 1
            pos += 1
        
        func_body = content[brace_start:pos]
        
        # Find opcodes in this test function
        opcodes_in_test = re.findall(opcode_pattern, func_body)
        for opcode_hex in opcodes_in_test:
            opcode = f"0x{opcode_hex.upper()}"
            if opcode not in tested:
                tested[opcode] = []
            tested[opcode].append(test_name)
    
    return tested

def extract_all_test_opcodes(test_file):
    """Extract ALL opcodes mentioned in tests, including ones not implemented yet"""
    all_test_opcodes = set()
    
    with open(test_file, 'r') as f:
        content = f.read()
    
    # Find all opcode patterns in the entire test file
    opcode_pattern = r'0x([0-9A-Fa-f]{2})'
    matches = re.findall(opcode_pattern, content)
    
    for opcode_hex in matches:
        opcode = f"0x{opcode_hex.upper()}"
        all_test_opcodes.add(opcode)
    
    return all_test_opcodes

def generate_coverage_report(implemented, tested, test_file_path=None):
    """Generate a comprehensive TDD-aware coverage report"""
    
    print("=" * 80)
    print("🔍 SPC700 TDD-AWARE COVERAGE ANALYSIS")
    print("=" * 80)
    
    # Calculate statistics
    total_implemented = len(implemented)
    total_tested = len([op for op in implemented.keys() if op in tested])
    coverage_percentage = (total_tested / total_implemented * 100) if total_implemented > 0 else 0
    
    print(f"\n📊 SUMMARY:")
    print(f"   • Total Implemented Opcodes: {total_implemented}")
    print(f"   • Opcodes with Tests: {total_tested}")
    print(f"   • Coverage: {coverage_percentage:.1f}%")
    
    # Tested opcodes
    print(f"\n✅ TESTED OPCODES ({total_tested}):")
    tested_opcodes = [op for op in implemented.keys() if op in tested]
    tested_opcodes.sort()
    
    for opcode in tested_opcodes:
        instruction = implemented[opcode]
        test_functions = tested[opcode]
        print(f"   {opcode} - {instruction}")
        for test_func in test_functions:
            print(f"      └─ {test_func}")
    
    # Untested opcodes
    untested_opcodes = [op for op in implemented.keys() if op not in tested]
    untested_opcodes.sort()
    
    print(f"\n❌ UNTESTED OPCODES ({len(untested_opcodes)}):")
    for opcode in untested_opcodes:
        instruction = implemented[opcode]
        print(f"   {opcode} - {instruction}")
    
    # TDD Analysis: Find orphaned tests (tests without implementations)
    if test_file_path and Path(test_file_path).exists():
        all_test_opcodes = extract_all_test_opcodes(test_file_path)
        orphaned_tests = all_test_opcodes - set(implemented.keys())
        
        if orphaned_tests:
            orphaned_list = sorted(list(orphaned_tests))
            print(f"\n🧪 ORPHANED TESTS (Tests without implementations) ({len(orphaned_list)}):")
            for opcode in orphaned_list:
                print(f"   {opcode} - Test exists but opcode not implemented")
            print("   💭 TDD Tip: These tests are ready for implementation!")

    # Test suggestions
    if untested_opcodes:
        print(f"\n💡 TDD WORKFLOW - NEXT OPCODES TO TEST-FIRST:")
        for opcode in untested_opcodes:
            instruction = implemented[opcode]
            # Generate test function name suggestion
            test_name = generate_test_name(instruction, opcode)
            print(f"   {opcode} → test_{test_name}")
        print("   🚀 TDD Tip: Write tests first, then implement!")
    elif len(untested_opcodes) == 0:
        print(f"\n🎉 PERFECT TDD STATE: All implemented opcodes have tests!")
    
    # TDD Workflow suggestions
    print(f"\n🔄 TDD WORKFLOW SUGGESTIONS:")
    if untested_opcodes:
        print("   1. Pick an untested opcode above")
        print("   2. Read spc700.html for specification") 
        print("   3. Write test_opcode_name() first")
        print("   4. Run cargo test (should fail)")
        print("   5. Implement opcode minimally")
        print("   6. Run cargo test until it passes")
    else:
        print("   1. Choose next opcode from spc700.html")
        print("   2. Write test first (TDD style)")
        print("   3. Implement opcode")
        print("   4. Refactor and optimize")
    
    print("\n" + "=" * 80)
    
    return {
        'total_implemented': total_implemented,
        'total_tested': total_tested,
        'coverage_percentage': coverage_percentage,
        'untested_opcodes': untested_opcodes,
        'tested_opcodes': tested_opcodes
    }

def generate_test_name(instruction, opcode):
    """Generate a suggested test function name based on the instruction"""
    # Clean up the instruction text
    instruction = instruction.lower()
    instruction = re.sub(r'[^a-z0-9\s]', '', instruction)
    
    # Common mappings
    mappings = {
        'mov a': 'mov_a',
        'mov x': 'mov_x', 
        'mov y': 'mov_y',
        'adc': 'adc',
        'bcc': 'bcc',
        'beq': 'beq',
        'bbs': 'bbs',
        'call': 'call',
        'ret': 'ret',
        'tcall': 'tcall',
        'clrc': 'clrc',
        'stop': 'stop'
    }
    
    for key, value in mappings.items():
        if key in instruction:
            # Add specific details
            if 'imm' in instruction:
                return f"{value}_immediate"
            elif 'addr' in instruction and '+x' in instruction:
                return f"{value}_direct_indexed_x"
            elif '+x' in instruction:
                return f"{value}_absolute_indexed_x"
            elif '(x)' in instruction:
                return f"{value}_indirect_x"
            elif 'addr' in instruction:
                return f"{value}_direct"
            else:
                return value
    
    # Fallback
    return instruction.replace(' ', '_')

def main():
    # Get project root directory
    script_dir = Path(__file__).parent
    project_root = script_dir.parent
    
    spc700_file = project_root / "src" / "spc700.rs"
    test_file = project_root / "src" / "test_spc700.rs"
    
    if not spc700_file.exists():
        print(f"❌ Error: {spc700_file} not found")
        return 1
        
    if not test_file.exists():
        print(f"❌ Error: {test_file} not found")
        return 1
    
    # Extract opcodes
    implemented = extract_implemented_opcodes(spc700_file)
    tested = extract_tested_opcodes(test_file)
    
    # Generate report
    report = generate_coverage_report(implemented, tested, test_file)
    
    return 0 if report['coverage_percentage'] == 100.0 else 1

if __name__ == "__main__":
    exit(main())