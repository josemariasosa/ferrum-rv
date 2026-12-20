use std::sync::{Mutex, MutexGuard, OnceLock};

use ferrum_rv::{
    bus::DRAM_BASE,
    cpu::{BYTE, DOUBLEWORD, HALFWORD, WORD},
    csr::MCAUSE,
    dram::DRAM_SIZE,
    emulator::Emulator,
    exception::{Exception, Trap},
};

fn emulator_with_instruction(instruction: u32) -> MutexGuard<'static, Emulator> {
    static EMULATOR: OnceLock<Mutex<Emulator>> = OnceLock::new();
    let mut emu = EMULATOR
        .get_or_init(|| Mutex::new(Emulator::new_headless()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    emu.cpu.reset();
    emu.initialize_dram(instruction.to_le_bytes().to_vec());
    emu.cpu.pc = DRAM_BASE;
    emu
}

fn assert_load_fault(emu: &mut Emulator) {
    let exception = match emu.cpu.execute() {
        Err(exception) => exception,
        Ok(instruction) => panic!("unexpected instruction result {:#x}", instruction),
    };
    assert!(matches!(exception, Exception::LoadAccessFault));
    assert!(matches!(exception.take_trap(&mut emu.cpu), Trap::Fatal));
    assert_eq!(emu.cpu.state.read(MCAUSE), 5);
}

fn assert_store_fault(emu: &mut Emulator) {
    let exception = match emu.cpu.execute() {
        Err(exception) => exception,
        Ok(instruction) => panic!("unexpected instruction result {:#x}", instruction),
    };
    assert!(matches!(exception, Exception::StoreAMOAccessFault));
    assert!(matches!(exception.take_trap(&mut emu.cpu), Trap::Fatal));
    assert_eq!(emu.cpu.state.read(MCAUSE), 7);
}

#[test]
fn load_at_exclusive_end_traps_with_load_access_fault() {
    let mut emu = emulator_with_instruction(0x0002_c303);
    emu.cpu.xregs.write(5, DRAM_BASE + DRAM_SIZE);

    assert_load_fault(&mut emu);
}

#[test]
fn load_crossing_exclusive_end_traps_with_load_access_fault() {
    let mut emu = emulator_with_instruction(0x0002_b303);
    emu.cpu.xregs.write(5, DRAM_BASE + DRAM_SIZE - 4);

    assert_load_fault(&mut emu);
}

#[test]
fn store_at_exclusive_end_traps_with_store_access_fault() {
    let mut emu = emulator_with_instruction(0x0062_8023);
    emu.cpu.xregs.write(5, DRAM_BASE + DRAM_SIZE);
    emu.cpu.xregs.write(6, 0xa5);

    assert_store_fault(&mut emu);
}

#[test]
fn store_crossing_exclusive_end_traps_without_partial_write() {
    let mut emu = emulator_with_instruction(0x0062_b023);
    let end = DRAM_BASE + DRAM_SIZE;
    let store_addr = end - 4;
    let original = 0x0102_0304;
    emu.cpu
        .bus
        .write(store_addr, original, WORD)
        .expect("last in-range word should be writable");
    emu.cpu.xregs.write(5, store_addr);
    emu.cpu.xregs.write(6, 0x8877_6655_4433_2211);

    assert_store_fault(&mut emu);
    assert_eq!(
        emu.cpu
            .bus
            .read(store_addr, WORD)
            .expect("last in-range word should remain readable"),
        original
    );
}

#[test]
fn fetch_at_exclusive_end_traps_with_instruction_access_fault() {
    let mut emu = emulator_with_instruction(0x0000_0013);
    emu.cpu.pc = DRAM_BASE + DRAM_SIZE;

    let exception = match emu.cpu.execute() {
        Err(exception) => exception,
        Ok(instruction) => panic!("unexpected instruction result {:#x}", instruction),
    };
    assert!(matches!(exception, Exception::InstructionAccessFault));
    assert!(matches!(exception.take_trap(&mut emu.cpu), Trap::Fatal));
    assert_eq!(emu.cpu.state.read(MCAUSE), 1);
}

#[test]
fn supported_widths_and_misaligned_accesses_remain_valid() {
    let mut emu = emulator_with_instruction(0x0002_b303);
    let end = DRAM_BASE + DRAM_SIZE;
    let cases = [
        (BYTE, 0x5a),
        (HALFWORD, 0xa55a),
        (WORD, 0xaabb_ccdd),
        (DOUBLEWORD, 0x1122_3344_aabb_ccdd),
    ];

    for (size, value) in cases {
        let address = end - u64::from(size / 8);
        emu.cpu
            .bus
            .write(address, value, size)
            .expect("supported in-range store should succeed");
        assert_eq!(
            emu.cpu
                .bus
                .read(address, size)
                .expect("supported in-range load should succeed"),
            value
        );
    }

    let misaligned_addr = DRAM_BASE + 0x101;
    let misaligned_value = 0x8877_6655_4433_2211;
    emu.cpu
        .bus
        .write(misaligned_addr, misaligned_value, DOUBLEWORD)
        .expect("valid misaligned store should retain existing behavior");
    emu.cpu.xregs.write(5, misaligned_addr);
    emu.cpu.pc = DRAM_BASE;
    assert!(emu.cpu.execute().is_ok());
    assert_eq!(emu.cpu.xregs.read(6), misaligned_value);

    let misaligned_store_addr = misaligned_addr + 8;
    let stored_value = 0x7766_5544_3322_1100;
    emu.initialize_dram(0x0062_b023u32.to_le_bytes().to_vec());
    emu.cpu.xregs.write(5, misaligned_store_addr);
    emu.cpu.xregs.write(6, stored_value);
    emu.cpu.pc = DRAM_BASE;
    assert!(emu.cpu.execute().is_ok());
    assert_eq!(
        emu.cpu.bus.read(misaligned_store_addr, DOUBLEWORD).unwrap(),
        stored_value
    );

    emu.cpu.pc = end - 4;
    assert_eq!(emu.cpu.fetch(WORD).unwrap(), 0x1122_3344);
}

#[test]
fn bus_rejects_incomplete_out_of_range_and_unsupported_accesses() {
    let mut emu = emulator_with_instruction(0x0000_0013);
    let end = DRAM_BASE + DRAM_SIZE;
    let last_word = end - 4;
    emu.cpu
        .bus
        .write(last_word, 0x4433_2211, WORD)
        .expect("last in-range word should be writable");

    for size in [BYTE, HALFWORD, WORD, DOUBLEWORD] {
        let byte_count = u64::from(size / 8);
        for address in [end, end + 1] {
            assert!(matches!(
                emu.cpu.bus.read(address, size),
                Err(Exception::LoadAccessFault)
            ));
            assert!(matches!(
                emu.cpu.bus.write(address, 0xdead_beef, size),
                Err(Exception::StoreAMOAccessFault)
            ));
        }

        if byte_count > 1 {
            let crossing_addr = end - byte_count + 1;
            assert!(matches!(
                emu.cpu.bus.read(crossing_addr, size),
                Err(Exception::LoadAccessFault)
            ));
            assert!(matches!(
                emu.cpu.bus.write(crossing_addr, 0xdead_beef, size),
                Err(Exception::StoreAMOAccessFault)
            ));
        }

        assert_eq!(
            emu.cpu
                .bus
                .read(last_word, WORD)
                .expect("rejected stores must preserve in-range memory"),
            0x4433_2211
        );
    }

    assert!(matches!(
        emu.cpu.bus.read(DRAM_BASE, 24),
        Err(Exception::LoadAccessFault)
    ));
    assert!(matches!(
        emu.cpu.bus.write(DRAM_BASE, 0xdead_beef, 24),
        Err(Exception::StoreAMOAccessFault)
    ));
}
