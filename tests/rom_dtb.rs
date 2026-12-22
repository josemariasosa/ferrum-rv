#![cfg(not(target_arch = "wasm32"))]

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

use ferrum_rv::{bus::MROM_BASE, cpu::BYTE, emulator::Emulator, rom::Rom};

const EXPECTED_ROM_LEN: usize = 0x1000;
const RESET_VECTOR_SIZE: usize = 0x20;
const EXPECTED_DTB_LEN: usize = 1598;
const EXPECTED_DTB: &[u8] = include_bytes!("../rvemu.dtb");

const CHILD_MODE_ENV: &str = "FERRUM_RV_ROM_DTB_CHILD";

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        for _ in 0..1024 {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("ferrum-rv-{}-{}-{}", label, pid, id));
            match fs::create_dir(&path) {
                Ok(()) => return Self { path },
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("create isolated temp dir {:?}: {}", path, err),
            }
        }
        panic!(
            "failed to allocate unique isolated temp dir for label {:?} after 1024 attempts",
            label
        );
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn read_rom_from_emulator(emu: &mut Emulator) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(EXPECTED_ROM_LEN);
    for offset in 0..EXPECTED_ROM_LEN {
        bytes.push(
            emu.cpu
                .bus
                .read(MROM_BASE + offset as u64, BYTE)
                .expect("read ROM byte") as u8,
        );
    }
    bytes
}

fn read_rom_directly(rom: &Rom) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(EXPECTED_ROM_LEN);
    for offset in 0..EXPECTED_ROM_LEN {
        bytes.push(
            rom.read(MROM_BASE + offset as u64, BYTE)
                .expect("read ROM byte") as u8,
        );
    }
    bytes
}

fn expected_rom_bytes() -> Vec<u8> {
    let mut rom = vec![0u8; RESET_VECTOR_SIZE];
    rom.extend_from_slice(EXPECTED_DTB);
    rom.resize(EXPECTED_ROM_LEN, 0);
    rom
}

fn assert_dir_empty(dir: &Path) {
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read temp dir")
        .map(|entry| entry.expect("dir entry").path())
        .collect();
    assert!(
        entries.is_empty(),
        "expected no filesystem writes in {:?}, found: {:?}",
        dir,
        entries
    );
}

#[test]
fn concurrent_initialization_preserves_rom_and_writes_no_files() {
    if std::env::var_os(CHILD_MODE_ENV).as_deref() == Some(std::ffi::OsStr::new("concurrent")) {
        let expected = Arc::new(expected_rom_bytes());
        let threads = 32;
        let barrier = Arc::new(Barrier::new(threads));
        let mut handles = Vec::with_capacity(threads);

        for idx in 0..threads {
            let barrier = Arc::clone(&barrier);
            let expected = Arc::clone(&expected);
            handles.push(thread::spawn(move || {
                barrier.wait();
                let observed = match idx % 3 {
                    0 => {
                        let mut emu = Emulator::new_headless();
                        assert_eq!(emu.cpu.xregs.read(11), MROM_BASE + RESET_VECTOR_SIZE as u64);
                        read_rom_from_emulator(&mut emu)
                    }
                    1 => {
                        let mut emu = Emulator::new_sparse();
                        assert_eq!(emu.cpu.xregs.read(11), MROM_BASE + RESET_VECTOR_SIZE as u64);
                        read_rom_from_emulator(&mut emu)
                    }
                    _ => {
                        let rom = Rom::new();
                        read_rom_directly(&rom)
                    }
                };
                assert_eq!(observed.as_slice(), expected.as_slice());
            }));
        }

        for handle in handles {
            handle.join().expect("concurrent init thread panicked");
        }
        return;
    }

    let dir = TempDir::new("concurrent-init");
    let exe = std::env::current_exe().expect("current test executable");
    let output = Command::new(exe)
        .args(&[
            "--exact",
            "concurrent_initialization_preserves_rom_and_writes_no_files",
            "--nocapture",
        ])
        .current_dir(dir.path())
        .env(CHILD_MODE_ENV, "concurrent")
        .output()
        .expect("spawn concurrent-init child");

    assert!(
        output.status.success(),
        "child failed: status={:?}\nstdout={}\nstderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("WARNING:"),
        "unexpected warning on stdout: {}",
        stdout
    );
    assert_dir_empty(dir.path());
}

#[test]
fn initialization_succeeds_without_dtc_and_in_readonly_cwd() {
    if std::env::var_os(CHILD_MODE_ENV).as_deref() == Some(std::ffi::OsStr::new("no_dtc")) {
        let expected = expected_rom_bytes();
        assert_eq!(EXPECTED_DTB.len(), EXPECTED_DTB_LEN);

        let rom = Rom::new();
        assert_eq!(read_rom_directly(&rom), expected);

        let mut headless = Emulator::new_headless();
        assert_eq!(
            headless.cpu.xregs.read(11),
            MROM_BASE + RESET_VECTOR_SIZE as u64
        );
        assert_eq!(read_rom_from_emulator(&mut headless), expected);

        let mut sparse = Emulator::new_sparse();
        assert_eq!(
            sparse.cpu.xregs.read(11),
            MROM_BASE + RESET_VECTOR_SIZE as u64
        );
        assert_eq!(read_rom_from_emulator(&mut sparse), expected);
        return;
    }

    let dir = TempDir::new("no-dtc-readonly");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555))
            .expect("mark temp dir read-only");
    }

    let exe = std::env::current_exe().expect("current test executable");
    let output = Command::new(exe)
        .args(&[
            "--exact",
            "initialization_succeeds_without_dtc_and_in_readonly_cwd",
            "--nocapture",
        ])
        .current_dir(dir.path())
        .env("PATH", "")
        .env(CHILD_MODE_ENV, "no_dtc")
        .output()
        .expect("spawn no-dtc child");

    assert!(
        output.status.success(),
        "child failed: status={:?}\nstdout={}\nstderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("WARNING:"),
        "unexpected warning on stdout: {}",
        stdout
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr output: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_dir_empty(dir.path());
}
