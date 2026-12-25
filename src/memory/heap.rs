use crate::{
    memory::{allocate_physical_page, free_physical_page, PAGE_SIZE}, println,
};
use spin::Mutex;

const MAX_HEAP_PAGES: usize = 10;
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
    page_base: u64,
    active: bool,
    block_counter: usize,
    blocks: [Block; MAX_BLOCK],
}

impl PageState {
    fn new(base: u64, alignment: u64) -> Self {
        Self {
            page_base: base,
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
    pages: [PageState; MAX_HEAP_PAGES],
}

static HEAP: Mutex<HeapState> = Mutex::new(HeapState {
    page_counter: 0,
    pages: [PageState {
        page_base: 0,
        active: false,
        block_counter: 0,
        blocks: [Block {
            start_addr: 0,
            length: 0,
            allocated: false,
            alignment: 0,
        }; MAX_BLOCK],
    }; MAX_HEAP_PAGES],
});

// This function gives us access to some kind of heap for the kernel.
//
// Currently, it allocates anything under 4096 bytes and has limitations
// regarding the maximum number of pages and blocks in pages.
pub fn kernel_heap_allocator(requested_size: u64, alignment: u64) -> Option<u64> {
    if alignment == 0
        || requested_size == 0
        || requested_size > PAGE_SIZE
        || !alignment.is_power_of_two()
        || alignment > PAGE_SIZE
    {
        println!("One of the conditions was not satisfied.");
        return None;
    }

    let mut heap = HEAP.lock();

    if let Some(block_address) = find_free_block(&mut heap, requested_size, alignment) {
        return Some(block_address);
    };

    if heap.page_counter >= MAX_HEAP_PAGES {
        println!("Not enough space in blocks for this allocation and MAX_HEAP_PAGES has been reached.");
        return None;
    }

    let Some(new_page) = allocate_physical_page() else {
        println!("allocate_physical_page failed in kernel_heap_allocator.");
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

// Returns the address of an available block of this size or None if not found.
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

            return Some(allocation_start);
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

// This function lets us free memory we won't further need.
//
// It implements a basic free system based on a boolean held
// by the blocks themselves.
//
// It also implements a basic consolidation system and can free
// an empty page except when it is the only page.
pub fn kernel_heap_free(address: u64) -> Result<(), &'static str> {
    let mut heap = HEAP.lock();

    let mut tmp_index: Option<usize> = None;
    for i in 0..heap.page_counter {
        if heap.pages[i].page_base + 4096 > address && heap.pages[i].page_base <= address {
            tmp_index = Some(i);
            break;
        }
    }

    if tmp_index == None {
        return Err("This block is not contained in any tracked page.");
    }

    let page_index: usize = tmp_index.unwrap();
    tmp_index = None;

    for i in 0..heap.pages[page_index].block_counter {
        if address == heap.pages[page_index].blocks[i].start_addr {
            tmp_index = Some(i);
        }
    }

    if tmp_index == None {
        return Err("This address does not redirect to any block.");
    }

    let block_index = tmp_index.unwrap() as usize;

    if address % (heap.pages[page_index].blocks[block_index].alignment) != 0 {
        return Err("Address unaligned.");
    }

    let cur_page: &mut PageState = &mut heap.pages[page_index];

    if !cur_page.blocks[block_index].allocated {
        return Err("This block is not yet allocated so cannot be freed.");
    }

    cur_page.blocks[block_index].allocated = false;

    // This loop handles the consolidation.
    //
    // It goes through the nearby blocks of the one being freed
    // and then checks if they are already free. If so, we consolidate
    // and start again for new blocks. If not, end the loop.
    let mut current_index = block_index;
    loop {
        let current = cur_page.blocks[current_index];
        let mut merged = false;

        for other_index in 0..cur_page.block_counter {
            if other_index == current_index {
                continue;
            }

            let other = cur_page.blocks[other_index];

            if other.allocated {
                continue;
            }

            let current_end = current.start_addr + current.length;
            let other_end = other.start_addr + other.length;

            if other_end == current.start_addr {
                cur_page.blocks[current_index].start_addr = other.start_addr;
                cur_page.blocks[current_index].length += other.length;
            } else if current_end == other.start_addr {
                cur_page.blocks[current_index].length += other.length;
            } else {
                continue;
            }

            for index in other_index..(cur_page.block_counter - 1) {
                cur_page.blocks[index] = cur_page.blocks[index + 1];
            }

            cur_page.block_counter -= 1;

            if other_index < current_index {
                current_index -= 1;
            }

            merged = true;
            break;
        }

        if !merged {
            break;
        }
    }

    let mut free_page_size = 0;

    for i in 0..cur_page.block_counter {
        if !cur_page.blocks[i].allocated {
            free_page_size += cur_page.blocks[i].length;
        }
    }

    let is_last_page = heap.page_counter == 1;
    if free_page_size != PAGE_SIZE || is_last_page {
        return Ok(());
    }

    // page is empty, we can free it.
    if free_physical_page(heap.pages[page_index].page_base).is_err() {
        return Err("Could not free an empty physical page.");
    }

    for index in page_index..(heap.page_counter - 1) {
        heap.pages[index] = heap.pages[index + 1];
    }
    heap.page_counter -= 1;

    Ok(())
}
