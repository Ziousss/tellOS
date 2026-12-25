use crate::{
    memory::{MAX_PHYS_MEM, MAX_RANGE, PAGE_SIZE, Range, RangeList, get_range}, println,
};
use spin::Mutex;

const MAX_PHYSICAL_PAGES: usize = (MAX_PHYS_MEM / PAGE_SIZE) as usize;
const BITMAP_BYTES: usize = MAX_PHYSICAL_PAGES / 8;

struct PageAllocator {
    range_list: RangeList,
    total_pages: usize,
    bitmap: [u8; BITMAP_BYTES],
}

// For the bitmap, 1 means used, 0 means free.
static PHYSICAL_PAGE_ALLOCATOR: Mutex<PageAllocator> = Mutex::new(PageAllocator {
    range_list: RangeList {
        ranges: [Range { start: 0, end: 0 }; MAX_RANGE],
        len: 0,
    },
    total_pages: 0,
    bitmap: [0; BITMAP_BYTES],
});

pub fn page_alloc_init(multiboot_info: u64) -> Result<(), &'static str> {
    let Some(range_list) = get_range(multiboot_info) else {
        return Err("Could not find a usable memory range.");
    };

    let mut total_pages: usize = 0;
    for range in &range_list.ranges[0..range_list.len] {
        if range.start >= range.end {
            return Err("End of range is smaller than start.");
        }

        if range.start % PAGE_SIZE != 0 || range.end % PAGE_SIZE != 0 {
            return Err("Start and end of range are not page-aligned.");
        }

        total_pages += ((range.end - range.start) / PAGE_SIZE) as usize;
    }

    if total_pages == 0 {
        return Err("No pages found.");
    } else if total_pages > MAX_PHYSICAL_PAGES {
        return Err("Too many pages; the bitmap in page_alloc.rs is not large enough.");
    }

    let mut allocator = PHYSICAL_PAGE_ALLOCATOR.lock();

    allocator.range_list = range_list;
    allocator.total_pages = total_pages;
    allocator.bitmap = [0; BITMAP_BYTES];

    Ok(())
}

pub fn allocate_physical_page() -> Option<u64> {
    let mut allocator = PHYSICAL_PAGE_ALLOCATOR.lock();

    for page_i in 0..allocator.total_pages {
        let byte_i = page_i / 8;
        let bit_i = page_i % 8;
        let mask = 1u8 << bit_i;

        if allocator.bitmap[byte_i] & mask != 0 {
            continue;
        }

        let mut remaining = page_i;
        for range_index in 0..allocator.range_list.len {
            let range = allocator.range_list.ranges[range_index];
            let pages_in_range = ((range.end - range.start) / PAGE_SIZE) as usize;

            if remaining < pages_in_range {
                allocator.bitmap[byte_i] |= mask;
                let addr = range.start + remaining as u64 * PAGE_SIZE;
                return Some(addr);
            }

            remaining -= pages_in_range;
        }

        println!("Could not find a range for physical page index.");
        return None;
    }

    println!("Could not find an available physical page.");
    None
}

pub fn free_physical_page(addr: u64) -> Result<(), &'static str> {
    let mut allocator = PHYSICAL_PAGE_ALLOCATOR.lock();

    if addr % PAGE_SIZE != 0 {
        return Err("Freed address is not page-aligned");
    }

    let mut pages_before: usize = 0;
    let mut page_index = None;

    for range in &allocator.range_list.ranges[0..allocator.range_list.len] {
        if addr >= range.start && addr < range.end {
            let pages_in_range = ((addr - range.start) / PAGE_SIZE) as usize;
            page_index = Some(pages_before + pages_in_range);
            break;
        }

        let pages_in_range = ((range.end - range.start) / PAGE_SIZE) as usize;
        pages_before += pages_in_range;
    }

    let Some(page_i) = page_index else {
        return Err("Address is outside managed ranges.");
    };

    let byte_i = page_i / 8;
    let bit_i = page_i % 8;
    let mask = 1u8 << bit_i;

    if (allocator.bitmap[byte_i] >> bit_i) & 0x1 == 0 {
        return Err("Double frees are not allowed.");
    }

    allocator.bitmap[byte_i] &= !mask;
    Ok(())
}
