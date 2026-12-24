use crate::println;
use multiboot_mem::MemoryMap;

mod addr_trans;
mod frame_alloc;
mod get_good_range;
mod heap;
mod multiboot_mem;

pub use frame_alloc::{allocate_frame, free_frame, initialise_frame_alloc};
pub use get_good_range::get_good_range;
pub use heap::kernel_heap_allocator;
pub use heap::kernel_heap_free;

const MAPPED_LIMIT: u64 = 0x800000;
const ONE_MIB_FLOOR: u64 = 0x100000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: u64,
    pub end: u64,
}

unsafe extern "C" {
    static __kernel_end: u8;
}

pub fn get_kernel_end() -> u64 {
    return &raw const __kernel_end as u64;
}

pub fn get_range(memory_array: &MemoryMap, kernel_end: u64, boot_info_end: u64) -> Option<Range> {
    let highest_used = kernel_end.max(boot_info_end).max(ONE_MIB_FLOOR);

    let base = (highest_used + 4095) & !4095;
    let mut region_end_opt = None;

    for i in 0..memory_array.len {
        let e = &memory_array.entry_array[i];
        let end_e = e.base_addr.saturating_add(e.length);
        if e.region_type == 1 && e.base_addr <= base && base < end_e {
            region_end_opt = Some(end_e);
            break;
        }
    }

    if region_end_opt.is_none() {
        return None;
    }

    let region_end = region_end_opt.unwrap();
    let limit = region_end.min(MAPPED_LIMIT) & !4095;

    if limit <= base {
        println!("Base lim condition not met");
        return None;
    }

    return Some(Range {
        start: base,
        end: limit,
    });
}
