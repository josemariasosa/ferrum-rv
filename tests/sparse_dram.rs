#![cfg(not(target_arch = "wasm32"))]

use ferrum_rv::{
    bus::{DRAM_BASE, VIRTIO_BASE},
    cpu::{BYTE, DOUBLEWORD, HALFWORD, WORD},
    devices::virtio_blk::Virtio,
    dram::DRAM_SIZE,
    emulator::Emulator,
    exception::Exception,
};

const PAGE_SIZE: u64 = 4096;
const END: u64 = DRAM_BASE + DRAM_SIZE;

fn for_each_backing(mut check: impl FnMut(&mut Emulator)) {
    check(&mut Emulator::new_headless());
    check(&mut Emulator::new_sparse());
}

#[test]
fn byte_widths_and_page_crossings_match_contiguous_dram() {
    let pattern = 0x0102_0304_0506_0708u64;
    for_each_backing(|emu| {
        let bus = &mut emu.cpu.bus;
        for (case, size) in [BYTE, HALFWORD, WORD, DOUBLEWORD]
            .iter()
            .copied()
            .enumerate()
        {
            let width = u64::from(size / 8);
            for before_edge in 0..=width {
                let edge = DRAM_BASE + (2 + 20 * case as u64 + 2 * before_edge) * PAGE_SIZE;
                let address = edge - before_edge;
                assert_eq!(bus.read(address, size).unwrap(), 0);
                bus.write(address, pattern, size).unwrap();
                let mask = u64::MAX >> (64 - size);
                assert_eq!(bus.read(address, size).unwrap(), pattern & mask);
                assert_eq!(bus.read(address - 1, BYTE).unwrap(), 0);
                assert_eq!(bus.read(address + width, BYTE).unwrap(), 0);
                for (offset, expected) in pattern.to_le_bytes()[..width as usize].iter().enumerate()
                {
                    assert_eq!(
                        bus.read(address + offset as u64, BYTE).unwrap(),
                        u64::from(*expected)
                    );
                }
            }
        }

        let edge = DRAM_BASE + 95 * PAGE_SIZE;
        bus.write(edge - 1, 0xa1, BYTE).unwrap();
        assert_eq!(bus.read(edge - 1, HALFWORD).unwrap(), 0x00a1);
        bus.write(edge + PAGE_SIZE, 0xb2, BYTE).unwrap();
        assert_eq!(bus.read(edge + PAGE_SIZE - 1, HALFWORD).unwrap(), 0xb200);
    });
}

#[test]
fn boundary_rejection_preserves_bytes_and_fault_classes() {
    for_each_backing(|emu| {
        assert_eq!(emu.cpu.xregs.read(2), END);
        let bus = &mut emu.cpu.bus;
        assert_eq!(bus.read(END - 1, BYTE).unwrap(), 0);
        bus.write(END - 8, 0x0102_0304_0506_0708, DOUBLEWORD)
            .unwrap();
        for size in [BYTE, HALFWORD, WORD, DOUBLEWORD] {
            let width = u64::from(size / 8);
            assert!(bus.read(END - width, size).is_ok());
            for address in [DRAM_BASE - 1, END - width + 1, END, u64::MAX] {
                assert!(matches!(
                    bus.read(address, size),
                    Err(Exception::LoadAccessFault)
                ));
                assert!(matches!(
                    bus.write(address, u64::MAX, size),
                    Err(Exception::StoreAMOAccessFault)
                ));
            }
        }
        assert!(matches!(
            bus.read(END - 8, 24),
            Err(Exception::LoadAccessFault)
        ));
        assert!(matches!(
            bus.write(END - 8, u64::MAX, 24),
            Err(Exception::StoreAMOAccessFault)
        ));
        assert_eq!(
            bus.read(END - 8, DOUBLEWORD).unwrap(),
            0x0102_0304_0506_0708
        );
        emu.cpu.pc = END - 2;
        assert!(matches!(
            emu.cpu.fetch(WORD),
            Err(Exception::InstructionAccessFault)
        ));

        let sd_x6_x5 = 0x0062_b023_u32;
        emu.initialize_dram(sd_x6_x5.to_le_bytes().to_vec());
        emu.initialize_pc(DRAM_BASE);
        emu.cpu.xregs.write(5, END - 4);
        emu.cpu.xregs.write(6, u64::MAX);
        assert!(matches!(
            emu.cpu.execute(),
            Err(Exception::StoreAMOAccessFault)
        ));
        assert_eq!(
            emu.cpu.bus.read(END - 8, DOUBLEWORD).unwrap(),
            0x0102_0304_0506_0708
        );
    });
}

#[test]
fn binary_reload_reset_and_fresh_emulators_have_expected_lifetimes() {
    for_each_backing(|emu| {
        let image: Vec<u8> = (0..2 * PAGE_SIZE + 3).map(|i| (i % 251) as u8).collect();
        emu.initialize_dram(image.clone());
        for (offset, expected) in image.iter().copied().enumerate() {
            assert_eq!(
                emu.cpu.bus.read(DRAM_BASE + offset as u64, BYTE).unwrap(),
                u64::from(expected),
            );
        }
        let shorter_length = PAGE_SIZE as usize + 1;
        emu.initialize_dram(vec![0xa5; shorter_length]);
        emu.initialize_dram(Vec::new());
        emu.reset();
        assert_eq!(
            emu.cpu
                .bus
                .read(DRAM_BASE + PAGE_SIZE - 1, HALFWORD)
                .unwrap(),
            0xa5a5
        );
        assert_eq!(
            emu.cpu
                .bus
                .read(DRAM_BASE + shorter_length as u64, BYTE)
                .unwrap(),
            u64::from(image[shorter_length]),
        );
        assert_eq!(
            emu.cpu
                .bus
                .read(DRAM_BASE + image.len() as u64, BYTE)
                .unwrap(),
            0
        );
    });

    let mut left = Emulator::new_sparse();
    let address = DRAM_BASE + 10 * PAGE_SIZE;
    left.cpu.bus.write(address, 0x5a, BYTE).unwrap();
    let mut right = Emulator::new_sparse();
    assert_eq!(right.cpu.bus.read(address, BYTE).unwrap(), 0);
    right.cpu.bus.write(address, 0xa5, BYTE).unwrap();
    assert_eq!(left.cpu.bus.read(address, BYTE).unwrap(), 0x5a);
    assert_eq!(right.cpu.bus.read(address, BYTE).unwrap(), 0xa5);
}

#[test]
fn fetch_and_atomic_operations_match_contiguous_dram() {
    for_each_backing(|emu| {
        let pc = DRAM_BASE + PAGE_SIZE - 2;
        let target = DRAM_BASE + 4 * PAGE_SIZE - 8;
        let program = [
            0x1002_b32f, // lr.d x6, (x5)
            0x1872_b42f, // sc.d x8, x7, (x5)
            0x1872_b4af, // sc.d x9, x7, (x5), without a reservation
            0x0072_b52f, // amoadd.d x10, x7, (x5)
        ];
        emu.cpu.bus.write(pc - 2, 1, HALFWORD).unwrap(); // c.nop
        for (index, instruction) in program.iter().copied().enumerate() {
            emu.cpu
                .bus
                .write(pc + index as u64 * 4, instruction, WORD)
                .unwrap();
        }
        emu.initialize_pc(pc - 2);
        emu.cpu.xregs.write(5, target);
        emu.cpu.xregs.write(7, 7);
        assert_eq!(emu.cpu.execute().unwrap(), 1);
        for instruction in program {
            assert_eq!(emu.cpu.execute().unwrap(), instruction);
        }
        assert_eq!(emu.cpu.pc, pc + 16);
        assert_eq!(emu.cpu.xregs.read(6), 0);
        assert_eq!(emu.cpu.xregs.read(8), 0);
        assert_eq!(emu.cpu.xregs.read(9), 1);
        assert_eq!(emu.cpu.xregs.read(10), 7);
        assert_eq!(emu.cpu.bus.read(target, DOUBLEWORD).unwrap(), 14);
        emu.initialize_pc(DRAM_BASE + 5 * PAGE_SIZE);
        assert!(matches!(
            emu.cpu.execute(),
            Err(Exception::IllegalInstruction)
        ));
    });
}

#[test]
fn virtio_dma_round_trip_crosses_sparse_pages() {
    for_each_backing(|emu| {
        let queue = DRAM_BASE + 6 * PAGE_SIZE;
        let payload = DRAM_BASE + 11 * PAGE_SIZE - 2;
        let received = DRAM_BASE + 14 * PAGE_SIZE - 2;
        let header = DRAM_BASE + 16 * PAGE_SIZE - 4;
        let status = DRAM_BASE + 18 * PAGE_SIZE;
        let data = 0x0102_0304_0506_0708;
        emu.initialize_disk(vec![0; 512]);
        let bus = &mut emu.cpu.bus;

        bus.write(VIRTIO_BASE + 0x28, PAGE_SIZE, WORD).unwrap(); // guest page size
        bus.write(VIRTIO_BASE + 0x38, 8, WORD).unwrap(); // queue size
        bus.write(VIRTIO_BASE + 0x40, queue / PAGE_SIZE, WORD)
            .unwrap(); // queue PFN
        let mut descriptor = |index: u64, address, length, flags, next| {
            let base = queue + index * 16;
            bus.write(base, address, DOUBLEWORD).unwrap();
            bus.write(base + 8, length, WORD).unwrap();
            bus.write(base + 12, flags, HALFWORD).unwrap();
            bus.write(base + 14, next, HALFWORD).unwrap();
        };
        descriptor(0, header, 16, 1, 1);
        descriptor(1, payload, 8, 1, 2);
        descriptor(2, status, 1, 2, 0);
        bus.write(payload, data, DOUBLEWORD).unwrap();
        bus.write(status, 0xff, BYTE).unwrap();
        Virtio::disk_access(&mut emu.cpu).unwrap();
        let bus = &mut emu.cpu.bus;
        assert_eq!(bus.read(status, BYTE).unwrap(), 0);
        assert_eq!(bus.read(queue + PAGE_SIZE + 2, HALFWORD).unwrap(), 1);
        assert_eq!(bus.read(received, DOUBLEWORD).unwrap(), 0);

        bus.write(queue + 16, received, DOUBLEWORD).unwrap();
        bus.write(queue + 28, 3, HALFWORD).unwrap(); // device writes, with successor
        bus.write(status, 0xff, BYTE).unwrap();
        Virtio::disk_access(&mut emu.cpu).unwrap();
        let bus = &mut emu.cpu.bus;
        assert_eq!(bus.read(status, BYTE).unwrap(), 0);
        assert_eq!(bus.read(received, DOUBLEWORD).unwrap(), data);
        assert_eq!(bus.read(queue + PAGE_SIZE + 2, HALFWORD).unwrap(), 2);
    });
}
