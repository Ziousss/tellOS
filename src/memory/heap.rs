use crate::{
    memory::{allocate_frame, heap},
    println,
};
use spin::Mutex;

const PAGE_SIZE: u64 = 4096;
const MAX_PAGES: usize = 10;
const MAX_BLOCK: usize = 256;

#[derive(Clone, Copy)]
struct Block {
    start_addr: u64,
    length: u64,
    allocated: bool,
    alignment: u64,
}

#[derive(Clone, Copy)]
struct PageState {
    frame_base: u64,
    active: bool,
    block_counter: usize,
    blocks: [Block; MAX_BLOCK],
}

impl PageState {
    fn new(base: u64, alignment: u64) -> Self {
        Self {
            frame_base: base,
            active: true,
            block_counter: 1,
            blocks: [Block {
                start_addr: base,
                length: 4096,
                allocated: false,
                alignment: alignment,
            }; MAX_BLOCK],
        }
    }
}

impl Block {
    fn new(start_addr: u64, length: u64, allocated: bool, alignment: u64) -> Self {
        Self {
            start_addr,
            length,
            allocated,
            alignment,
        }
    }
}

struct HeapState {
    page_counter: usize,
    pages: [PageState; MAX_PAGES],
}

static HEAP: Mutex<HeapState> = Mutex::new(HeapState {
    page_counter: 0,
    pages: [PageState {
        frame_base: 0,
        active: false,
        block_counter: 0,
        blocks: [Block {
            start_addr: 0,
            length: 0,
            allocated: false,
            alignment: 0,
        }; MAX_BLOCK],
    }; MAX_PAGES],
});

// In the scenario with one page available and 0 in heap
pub fn kernel_heap_allocator(requested_size: u64, alignment: u64) -> Option<u64> {
    if alignment == 0
        || requested_size == 0
        || requested_size > PAGE_SIZE
        || !alignment.is_power_of_two()
        || alignment > PAGE_SIZE
    {
        println!("One of the condition did not get satified.");
        return None;
    }

    let mut heap = HEAP.lock();

    // Looking first for available space in an older page
    if let Some(block_address) = find_free_block(&mut heap, requested_size, alignment) {
        return Some(block_address);
    };

    // No space found, allocate a new page if possible
    if heap.page_counter >= MAX_PAGES {
        println!("Not enough space in blocks for this allocation and MAX_PAGES has been reached.");
        return None;
    }

    let Some(new_page) = allocate_frame() else {
        println!("allocate_frame failed for new page in kernel_heap_allocator.");
        return None;
    };

    let index = heap.page_counter;
    heap.page_counter += 1;
    heap.pages[index] = PageState::new(new_page, alignment);

    if let Some(block_address) = find_free_block(&mut heap, requested_size, alignment) {
        return Some(block_address);
    };

    println!("Something went wrong.");
    None
}

fn find_free_block(heap: &mut HeapState, req_size: u64, alignment: u64) -> Option<u64> {
    for page_index in 0..heap.page_counter {
        let page = &mut heap.pages[page_index];

        if !page.active {
            continue;
        }

        for block_index in 0..page.block_counter {
            let old_block = page.blocks[block_index];

            let Some(allocation_start) = check_block(&old_block, req_size, alignment) else {
                continue;
            };

            let old_end = old_block.start_addr.checked_add(old_block.length)?;
            let allocation_end = allocation_start.checked_add(req_size)?;

            let prefix_length = allocation_start - old_block.start_addr;
            let suffix_length = old_end - allocation_end;

            let extra_slots = usize::from(prefix_length > 0) + usize::from(suffix_length > 0);

            if page.block_counter + extra_slots > MAX_BLOCK {
                continue;
            }

            page.blocks[block_index] = Block::new(allocation_start, req_size, true, alignment);

            if prefix_length > 0 {
                page.blocks[page.block_counter] =
                    Block::new(old_block.start_addr, prefix_length, false, 1);
                page.block_counter += 1;
            }

            if suffix_length > 0 {
                page.blocks[page.block_counter] =
                    Block::new(allocation_end, suffix_length, false, 1);
                page.block_counter += 1;
            }

            return Some(allocation_start)
        }
    }

    None
}

fn check_block(block: &Block, req_size: u64, alignment: u64) -> Option<u64> {
    if block.allocated || block.length == 0 {
        return None;
    }

    let block_end = block.start_addr.checked_add(block.length)?;

    let remainder = block.start_addr % alignment;
    let padding = if remainder == 0 {
        0
    } else {
        alignment - remainder
    };

    let allocation_start = block.start_addr.checked_add(padding)?;
    let allocation_end = allocation_start.checked_add(req_size)?;

    if allocation_end > block_end {
        return None; // Block too small for this allocation
    }

    Some(allocation_start)
}
