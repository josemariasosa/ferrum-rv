//! The memory module contains the memory structure and implementation to read/write the memory.

use std::convert::TryFrom;

use crate::bus::DRAM_BASE;
use crate::cpu::{BYTE, DOUBLEWORD, HALFWORD, WORD};
use crate::exception::Exception;

/// Default memory size (1GiB).
pub const DRAM_SIZE: u64 = 1024 * 1024 * 1024;

/// The memory used by the emulator.
#[derive(Debug)]
pub struct Dram {
    pub dram: Vec<u8>,
    code_size: u64,
}

impl Dram {
    /// Create a new memory object with default memory size.
    pub fn new() -> Self {
        Self {
            dram: vec![0; DRAM_SIZE as usize],
            code_size: 0,
        }
    }

    /// Set the binary in the memory.
    pub fn initialize(&mut self, binary: Vec<u8>) {
        self.code_size = binary.len() as u64;
        self.dram.splice(..binary.len(), binary.iter().cloned());
    }

    /// Load `size`-bit data from the memory.
    pub fn read(&self, addr: u64, size: u8) -> Result<u64, Exception> {
        let range = self
            .access_range(addr, size)
            .ok_or(Exception::LoadAccessFault)?;
        let mut value = 0;
        for (index, byte) in self.dram[range].iter().enumerate() {
            value |= (*byte as u64) << (index * 8);
        }
        Ok(value)
    }

    /// Store `size`-bit data to the memory.
    pub fn write(&mut self, addr: u64, value: u64, size: u8) -> Result<(), Exception> {
        let range = self
            .access_range(addr, size)
            .ok_or(Exception::StoreAMOAccessFault)?;
        for (index, byte) in self.dram[range].iter_mut().enumerate() {
            *byte = (value >> (index * 8)) as u8;
        }
        Ok(())
    }

    fn access_range(&self, addr: u64, size: u8) -> Option<std::ops::Range<usize>> {
        let byte_count = match size {
            BYTE => 1,
            HALFWORD => 2,
            WORD => 4,
            DOUBLEWORD => 8,
            _ => return None,
        };
        let start = usize::try_from(addr.checked_sub(DRAM_BASE)?).ok()?;
        let end = start.checked_add(byte_count)?;
        if end > usize::try_from(DRAM_SIZE).ok()? || end > self.dram.len() {
            return None;
        }
        Some(start..end)
    }
}
