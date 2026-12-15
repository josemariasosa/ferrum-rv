//! The memory module contains the memory structure and implementation to read/write the memory.

use std::{collections::HashMap, convert::TryFrom, io::Write, ops::Range};

use crate::bus::DRAM_BASE;
use crate::cpu::{BYTE, DOUBLEWORD, HALFWORD, WORD};
use crate::exception::Exception;

/// Default memory size (1GiB).
pub const DRAM_SIZE: u64 = 1024 * 1024 * 1024;

/// The memory used by the emulator.
#[derive(Debug)]
pub struct Dram {
    pub dram: Vec<u8>,
    sparse: Option<SparseDram>,
    code_size: u64,
}

impl Dram {
    /// Create a new memory object with default memory size.
    pub fn new() -> Self {
        Self {
            dram: vec![0; DRAM_SIZE as usize],
            sparse: None,
            code_size: 0,
        }
    }

    pub(crate) fn new_sparse() -> Self {
        Self {
            dram: Vec::new(),
            sparse: Some(SparseDram::default()),
            code_size: 0,
        }
    }

    /// Set the binary in the memory.
    pub fn initialize(&mut self, binary: Vec<u8>) {
        if let Some(sparse) = &mut self.sparse {
            assert!(
                binary.len() <= DRAM_SIZE as usize,
                "binary exceeds DRAM aperture"
            );
            if let Err(reason) = sparse.write(0, &binary) {
                abort_sparse_allocation(reason);
            }
        } else {
            self.dram.splice(..binary.len(), binary.iter().cloned());
        }
        self.code_size = binary.len() as u64;
    }

    /// Load `size`-bit data from the memory.
    pub fn read(&self, addr: u64, size: u8) -> Result<u64, Exception> {
        let range = self
            .access_range(addr, size)
            .ok_or(Exception::LoadAccessFault)?;
        if let Some(sparse) = &self.sparse {
            let mut bytes = [0; 8];
            sparse.read(range.start, &mut bytes[..range.len()]);
            return Ok(u64::from_le_bytes(bytes));
        }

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
        if let Some(sparse) = &mut self.sparse {
            let bytes = value.to_le_bytes();
            if let Err(reason) = sparse.write(range.start, &bytes[..range.len()]) {
                abort_sparse_allocation(reason);
            }
            return Ok(());
        }

        for (index, byte) in self.dram[range].iter_mut().enumerate() {
            *byte = (value >> (index * 8)) as u8;
        }
        Ok(())
    }

    fn access_range(&self, addr: u64, size: u8) -> Option<Range<usize>> {
        let byte_count = match size {
            BYTE => 1,
            HALFWORD => 2,
            WORD => 4,
            DOUBLEWORD => 8,
            _ => return None,
        };
        let start = usize::try_from(addr.checked_sub(DRAM_BASE)?).ok()?;
        let end = start.checked_add(byte_count)?;
        if end > usize::try_from(DRAM_SIZE).ok()?
            || (self.sparse.is_none() && end > self.dram.len())
        {
            return None;
        }
        Some(start..end)
    }
}

const PAGE_SIZE: usize = 4096;

#[derive(Debug, Default)]
struct SparseDram {
    pages: HashMap<usize, Vec<u8>>,
    #[cfg(test)]
    fail_page: Option<usize>,
}

impl SparseDram {
    fn read(&self, mut offset: usize, mut output: &mut [u8]) {
        while !output.is_empty() {
            let page_offset = offset % PAGE_SIZE;
            let length = output.len().min(PAGE_SIZE - page_offset);
            // The caller provides a zeroed output buffer for absent pages.
            if let Some(page) = self.pages.get(&(offset / PAGE_SIZE)) {
                output[..length].copy_from_slice(&page[page_offset..page_offset + length]);
            }
            output = &mut output[length..];
            offset += length;
        }
    }

    fn write(&mut self, mut offset: usize, mut bytes: &[u8]) -> Result<(), &'static str> {
        if bytes.is_empty() {
            return Ok(());
        }
        let first = offset / PAGE_SIZE;
        let last = (offset + bytes.len() - 1) / PAGE_SIZE;
        self.prepare_pages(first..=last)?;

        while !bytes.is_empty() {
            let page_offset = offset % PAGE_SIZE;
            let length = bytes.len().min(PAGE_SIZE - page_offset);
            let page = self
                .pages
                .get_mut(&(offset / PAGE_SIZE))
                .expect("prepared page");
            page[page_offset..page_offset + length].copy_from_slice(&bytes[..length]);
            bytes = &bytes[length..];
            offset += length;
        }
        Ok(())
    }

    fn prepare_pages(
        &mut self,
        pages: std::ops::RangeInclusive<usize>,
    ) -> Result<(), &'static str> {
        let missing = pages
            .clone()
            .filter(|page| !self.pages.contains_key(page))
            .count();
        if missing == 0 {
            return Ok(());
        }

        self.pages
            .try_reserve(missing)
            .map_err(|_| "page index reservation failed")?;
        let mut pending = Vec::new();
        pending
            .try_reserve_exact(missing)
            .map_err(|_| "staging reservation failed")?;
        for number in pages.filter(|page| !self.pages.contains_key(page)) {
            #[cfg(test)]
            if self.fail_page == Some(number) {
                return Err("injected page allocation failure");
            }

            let mut page = Vec::new();
            page.try_reserve_exact(PAGE_SIZE)
                .map_err(|_| "page allocation failed")?;
            page.resize(PAGE_SIZE, 0);
            pending.push((number, page));
        }
        // Publish pages and mutate guest bytes only after all allocations succeed.
        for (number, page) in pending {
            self.pages.insert(number, page);
        }
        Ok(())
    }
}

fn abort_sparse_allocation(reason: &str) -> ! {
    let _ = writeln!(
        std::io::stderr().lock(),
        "ferrum-rv: sparse DRAM resource failure: {}",
        reason
    );
    std::process::abort()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
