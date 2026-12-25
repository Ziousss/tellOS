use crate::{memory::multiboot_mem::MemoryMapEntry, println};
use multiboot_mem::{MemoryMap, parse_memory_struct};

mod addr_trans;
mod page_alloc;
mod heap;
mod multiboot_mem;

pub use page_alloc::{allocate_physical_page, free_physical_page, page_alloc_init};
pub use addr_trans::{addr_translation, map_page, unmap_page};
pub use heap::{kernel_heap_allocator, kernel_heap_free};

pub(super) const MAX_PHYS_MEM: u64 = 0x100000000;
pub(super) const PAGE_SIZE: u64 = 4096;
const TEN_MIB_FLOOR: u64 = 0xA00000;
pub(super) const MAX_RANGE: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeList {
    pub ranges: [Range; MAX_RANGE],
    pub len: usize,
}

impl RangeList {
    fn push(&mut self, range: Range) {
        self.ranges[self.len] = range;
        self.len += 1;
    }
}

pub fn round_page_up(entry: u64) -> u64 {
    (entry + 4095) & !4095
}

pub fn round_page_down(entry: u64) -> u64 {
    entry & !4095
}

unsafe extern "C" {
    static __kernel_end: u8;
}

pub fn get_kernel_end() -> u64 {
    return &raw const __kernel_end as u64;
}

pub fn parse_range(
    memory_array: &MemoryMap,
    kernel_end: u64,
    boot_info_end: u64,
) -> Option<RangeList> {
    let highest_used = kernel_end.max(boot_info_end).max(TEN_MIB_FLOOR);
    let mut range_list = RangeList {
        ranges: [Range { start: 0, end: 0 }; MAX_RANGE],
        len: 0,
    };
    let base = round_page_up(highest_used);

    for i in 0..memory_array.len {
        let entry: &MemoryMapEntry = &memory_array.entry_array[i];
        let end_entry = entry.base_addr.saturating_add(entry.length);
        if entry.region_type != 1 || base >= end_entry {
            continue;
        }

        let start = round_page_up(highest_used.max(entry.base_addr));
        let end = round_page_down(end_entry.min(MAX_PHYS_MEM));

        if start >= end {
            continue;
        }

        if range_list.len >= MAX_RANGE {
            println!("Too many range. range_list.len >= MAX_RANGE.");
            return None;
        }

        range_list.push(Range { start, end });
    }

    if range_list.len == 0 {
        println!("No usable range found.");
        return None;
    }

    return Some(range_list);
}

pub fn get_range(multiboot_info: u64) -> Option<RangeList> {
    let mbi_ptr = multiboot_info as *const u32;
    let total_size = unsafe { mbi_ptr.read_unaligned() };

    let res = parse_memory_struct(mbi_ptr, total_size);
    if res.is_none() {
        return None;
    }

    let memory_array = res.unwrap();

    let boot_info_end = multiboot_info + total_size as u64;
    let kernel_end = get_kernel_end();

    let usable_range = parse_range(&memory_array, kernel_end, boot_info_end);
    if usable_range.is_none() {
        println!("No usable_range found.");
        return None;
    }

    let range = usable_range.unwrap();

    Some(range)
}
