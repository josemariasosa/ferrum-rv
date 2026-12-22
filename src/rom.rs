//! The rom module contains the read-only memory structure and implementation to read the memory.
//! ROM includes a static device tree blob (DTB) compiled from `rvemu.dts`.

use crate::bus::MROM_BASE;
use crate::cpu::{BYTE, DOUBLEWORD, HALFWORD, WORD};
use crate::exception::Exception;

/// Reset vector placeholder size in bytes before the DTB (`MROM_BASE + 0x20 == 0x1020`).
const RESET_VECTOR_SIZE: usize = 0x20;
/// ROM alignment granularity in bytes (4 KiB).
const ROM_ALIGN: usize = 0x1000;
/// Static device tree blob compiled from `rvemu.dts` via `dtc -I dts -O dtb -o rvemu.dtb rvemu.dts`.
const DTB: &[u8] = include_bytes!("../rvemu.dtb");

/// The read-only memory (ROM).
pub struct Rom {
    data: Vec<u8>,
}

impl Rom {
    /// Create a new `rom` object.
    pub fn new() -> Self {
        // TODO: set a reset vector correctly.
        // 0x20 is the size of a reset vector.
        let mut rom = Vec::with_capacity(ROM_ALIGN);
        rom.resize(RESET_VECTOR_SIZE, 0);
        rom.extend_from_slice(DTB);
        rom.resize((rom.len() + ROM_ALIGN - 1) / ROM_ALIGN * ROM_ALIGN, 0);

        Self { data: rom }
    }

    /// Load `size`-bit data from the memory.
    pub fn read(&self, addr: u64, size: u8) -> Result<u64, Exception> {
        match size {
            BYTE => Ok(self.read8(addr)),
            HALFWORD => Ok(self.read16(addr)),
            WORD => Ok(self.read32(addr)),
            DOUBLEWORD => Ok(self.read64(addr)),
            _ => return Err(Exception::LoadAccessFault),
        }
    }

    /// Store `size`-bit data to the memory. Returns the exception because the ROM is read-only.
    pub fn write(&self, _addr: u64, _value: u64, _size: u8) -> Result<(), Exception> {
        Err(Exception::StoreAMOAccessFault)
    }

    /// Read a byte from the rom.
    fn read8(&self, addr: u64) -> u64 {
        let index = (addr - MROM_BASE) as usize;
        self.data[index] as u64
    }

    /// Read 2 bytes from the rom.
    fn read16(&self, addr: u64) -> u64 {
        let index = (addr - MROM_BASE) as usize;
        return (self.data[index] as u64) | ((self.data[index + 1] as u64) << 8);
    }

    /// Read 4 bytes from the rom.
    fn read32(&self, addr: u64) -> u64 {
        let index = (addr - MROM_BASE) as usize;
        return (self.data[index] as u64)
            | ((self.data[index + 1] as u64) << 8)
            | ((self.data[index + 2] as u64) << 16)
            | ((self.data[index + 3] as u64) << 24);
    }

    /// Read 8 bytes from the rom.
    fn read64(&self, addr: u64) -> u64 {
        let index = (addr - MROM_BASE) as usize;
        return (self.data[index] as u64)
            | ((self.data[index + 1] as u64) << 8)
            | ((self.data[index + 2] as u64) << 16)
            | ((self.data[index + 3] as u64) << 24)
            | ((self.data[index + 4] as u64) << 32)
            | ((self.data[index + 5] as u64) << 40)
            | ((self.data[index + 6] as u64) << 48)
            | ((self.data[index + 7] as u64) << 56);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_DTB_LEN: usize = 1598;
    const EXPECTED_ROM_LEN: usize = 0x1000;
    const EXPECTED_DTB_SHA256: [u8; 32] = [
        0xd2, 0xbc, 0x92, 0x79, 0x5f, 0x9a, 0x2a, 0xeb, 0x44, 0x3f, 0x2c, 0x29, 0xc0, 0xd7, 0xa0,
        0xc3, 0x85, 0xd4, 0xf7, 0xb1, 0xb4, 0x41, 0x4d, 0xe4, 0x66, 0x47, 0xda, 0xd2, 0x11, 0xc4,
        0x43, 0xed,
    ];

    fn sha256(data: &[u8]) -> [u8; 32] {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];

        let mut msg = data.to_vec();
        let bit_len = (data.len() as u64) * 8;
        msg.push(0x80);
        while (msg.len() % 64) != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    chunk[4 * i],
                    chunk[4 * i + 1],
                    chunk[4 * i + 2],
                    chunk[4 * i + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }

            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);

                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }

            let delta = [a, b, c, d, e, f, g, hh];
            for i in 0..8 {
                h[i] = h[i].wrapping_add(delta[i]);
            }
        }

        let mut out = [0u8; 32];
        for (i, word) in h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    #[test]
    fn rom_layout_and_embedded_dtb_are_exact() {
        let rom = Rom::new();
        assert_eq!(rom.data.len(), EXPECTED_ROM_LEN);
        assert_eq!(DTB.len(), EXPECTED_DTB_LEN);
        assert_eq!(sha256(DTB), EXPECTED_DTB_SHA256);

        // Reset vector placeholder at MROM_BASE..MROM_BASE + 0x20 is zeroed.
        for offset in 0..RESET_VECTOR_SIZE {
            assert_eq!(rom.read(MROM_BASE + offset as u64, BYTE).unwrap(), 0);
        }

        // FDT v17 header at 0x1020: magic 0xd00dfeed, totalsize 1598 (big-endian).
        let magic = [
            rom.read(MROM_BASE + 0x20, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x21, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x22, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x23, BYTE).unwrap() as u8,
        ];
        assert_eq!(u32::from_be_bytes(magic), 0xd00d_feed);

        let totalsize = [
            rom.read(MROM_BASE + 0x24, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x25, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x26, BYTE).unwrap() as u8,
            rom.read(MROM_BASE + 0x27, BYTE).unwrap() as u8,
        ];
        assert_eq!(u32::from_be_bytes(totalsize) as usize, EXPECTED_DTB_LEN);

        // Full DTB bytes match embedded blob and trailing padding is zeroed.
        let mut observed_dtb = Vec::with_capacity(EXPECTED_DTB_LEN);
        for offset in 0..EXPECTED_DTB_LEN {
            observed_dtb.push(
                rom.read(MROM_BASE + (RESET_VECTOR_SIZE + offset) as u64, BYTE)
                    .unwrap() as u8,
            );
        }
        assert_eq!(observed_dtb, DTB);
        assert_eq!(sha256(&observed_dtb), EXPECTED_DTB_SHA256);

        for offset in (RESET_VECTOR_SIZE + EXPECTED_DTB_LEN)..EXPECTED_ROM_LEN {
            assert_eq!(rom.read(MROM_BASE + offset as u64, BYTE).unwrap(), 0);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dts_source_matches_embedded_dtb_via_dtc_stdio() {
        use std::io::{ErrorKind, Write};
        use std::process::{Command, Stdio};

        const DTS_SOURCE: &str = include_str!("../rvemu.dts");

        let mut child = match Command::new("dtc")
            .args(&["-I", "dts", "-O", "dtb"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                // Runtime does not require dtc; skip consistency check when dtc is absent.
                return;
            }
            Err(err) => panic!("failed to launch dtc: {}", err),
        };

        child
            .stdin
            .take()
            .expect("dtc stdin piped")
            .write_all(DTS_SOURCE.as_bytes())
            .expect("write rvemu.dts to dtc stdin");

        let output = child.wait_with_output().expect("wait for dtc");
        assert!(
            output.status.success(),
            "dtc failed with status {:?}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.stdout.as_slice(),
            DTB,
            "embedded rvemu.dtb drifted from rvemu.dts compiled by dtc"
        );
    }
}
