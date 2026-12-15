use std::process::{self, Command};
use std::time::{Duration, Instant};

use super::{Dram, DRAM_SIZE, PAGE_SIZE};
use crate::{bus::DRAM_BASE, cpu::Cpu, cpu::BYTE, cpu::DOUBLEWORD, emulator::Emulator};

#[test]
fn sparse_reads_and_rejections_leave_backing_empty() {
    let mut dram = Dram::new_sparse();
    let edge = DRAM_BASE + PAGE_SIZE as u64;
    assert_eq!(dram.read(edge - 3, DOUBLEWORD).unwrap(), 0);
    assert!(dram
        .write(DRAM_BASE + DRAM_SIZE - 1, 1, DOUBLEWORD)
        .is_err());
    dram.initialize(Vec::new());
    assert_eq!(dram.sparse.unwrap().pages.len(), 0);
}

#[test]
fn second_missing_page_failure_leaves_first_write_unpublished() {
    let mut dram = Dram::new_sparse();
    dram.write(DRAM_BASE + PAGE_SIZE as u64 - 1, 0x5a, BYTE)
        .unwrap();
    let sparse = dram.sparse.as_mut().unwrap();
    sparse.fail_page = Some(2);
    let pattern = vec![0xa5; PAGE_SIZE + 2];

    assert_eq!(
        sparse.write(PAGE_SIZE - 1, &pattern),
        Err("injected page allocation failure")
    );
    assert_eq!(sparse.pages.len(), 1);
    assert_eq!(
        dram.read(DRAM_BASE + PAGE_SIZE as u64 - 1, DOUBLEWORD)
            .unwrap(),
        0x5a
    );
}

#[test]
fn sparse_resource_failure_aborts_the_host_operation() {
    const CHILD_MODE: &str = "FERRUM_HOLLOW_FAILURE_WITNESS";
    if let Ok(mode) = std::env::var(CHILD_MODE) {
        let mut dram = Dram::new_sparse();
        dram.sparse.as_mut().unwrap().fail_page = Some(2);
        match mode.as_str() {
            "image" => dram.initialize(vec![0x5a; 2 * PAGE_SIZE + 1]),
            "store" => {
                let mut cpu = Cpu::with_dram(false, dram);
                cpu.bus
                    .initialize_dram(0x0062_b023u32.to_le_bytes().to_vec()); // sd x6, 0(x5)
                cpu.pc = DRAM_BASE;
                cpu.xregs.write(5, DRAM_BASE + 2 * PAGE_SIZE as u64 - 3);
                cpu.xregs.write(6, 0x0102_0304_0506_0708);
                let _ = cpu.execute();
            }
            _ => panic!("unknown failure witness"),
        }
        panic!("resource failure returned to the execution loop");
    }

    for mode in ["image", "store"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "dram::tests::sparse_resource_failure_aborts_the_host_operation",
            ])
            .env(CHILD_MODE, mode)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{} returned success", mode);
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert!(
                output.status.signal().is_some(),
                "{} did not terminate by signal",
                mode
            );
            assert!(output.status.code().is_none());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(
                "ferrum-rv: sparse DRAM resource failure: injected page allocation failure"
            ),
            "{}: {}",
            mode,
            stderr,
        );
    }
}

#[test]
#[ignore = "run as a separate release process per backing"]
fn sparse_dram_resource_probe() {
    let backing = std::env::var("FERRUM_HOLLOW_BACKING").unwrap();
    let sparse = match backing.as_str() {
        "vec" => false,
        "sparse" => true,
        _ => panic!("FERRUM_HOLLOW_BACKING must be vec or sparse"),
    };
    report_resources("baseline", Duration::ZERO, None);

    let start = Instant::now();
    let mut emulator = if sparse {
        Emulator::new_sparse()
    } else {
        Emulator::new_headless()
    };
    report_resources("construct", start.elapsed(), Some(emulator.cpu.bus.dram()));

    let operations = [0x0062_b023u32, 0x0002_b383u32]; // sd x6, 0(x5); ld x7, 0(x5)
    let image: Vec<_> = operations
        .iter()
        .cycle()
        .take(2048)
        .flat_map(|instruction| instruction.to_le_bytes())
        .collect();
    let data = DRAM_BASE + 12 * PAGE_SIZE as u64 - 3;
    let start = Instant::now();
    emulator.initialize_dram(image);
    report_resources("load", start.elapsed(), Some(emulator.cpu.bus.dram()));

    let start = Instant::now();
    emulator.cpu.xregs.write(5, data);
    for value in 1..=128 {
        emulator.cpu.xregs.write(6, value);
        emulator.initialize_pc(DRAM_BASE);
        for _ in 0..2048 {
            emulator.cpu.execute().unwrap();
        }
        assert_eq!(emulator.cpu.xregs.read(7), value);
    }
    let elapsed = start.elapsed();
    assert_eq!(emulator.cpu.bus.read(data, DOUBLEWORD).unwrap(), 128);
    if let Some(dram) = &emulator.cpu.bus.dram().sparse {
        assert_eq!(dram.pages.len(), 4);
    }
    report_resources(
        "execute_262144_steps",
        elapsed,
        Some(emulator.cpu.bus.dram()),
    );

    let start = Instant::now();
    for index in 0..256 {
        let address = DRAM_BASE + (16 + index) * 2 * 1024 * 1024;
        emulator.cpu.bus.write(address, 0xa5, BYTE).unwrap();
        assert_eq!(emulator.cpu.bus.read(address, BYTE).unwrap(), 0xa5);
    }
    let elapsed = start.elapsed();
    if let Some(dram) = &emulator.cpu.bus.dram().sparse {
        assert_eq!(dram.pages.len(), 260);
    }
    report_resources("scatter_256_bytes", elapsed, Some(emulator.cpu.bus.dram()));

    let start = Instant::now();
    drop(emulator);
    report_resources("drop", start.elapsed(), None);
}

fn report_resources(phase: &str, elapsed: Duration, dram: Option<&Dram>) {
    let (payload, capacity, pages, index_slots) = match dram {
        Some(Dram {
            sparse: Some(sparse),
            ..
        }) => (
            sparse.pages.len() * PAGE_SIZE,
            sparse.pages.values().map(Vec::capacity).sum(),
            sparse.pages.len(),
            sparse.pages.capacity(),
        ),
        Some(dram) => (dram.dram.len(), dram.dram.capacity(), 0, 0),
        None => (0, 0, 0, 0),
    };
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &process::id().to_string()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rss_kib: usize = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    println!(
        "HOLLOW {phase} {} {payload} {capacity} {pages} {index_slots} {rss_kib}",
        elapsed.as_nanos()
    );
}
