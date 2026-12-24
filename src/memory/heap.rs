use crate::{memory::allocate_frame, println};
use spin::Mutex;

const PAGE_SIZE: u64 = 4096;

struct HeapState {
    page_base: Option<u64>,
    used: u64,
}

static HEAP: Mutex<HeapState> = Mutex::new(HeapState {
    page_base: None,
    used: 0,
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

    let page_base = match heap.page_base {
        Some(base) => base,
        None => {
            let tmp = allocate_frame();
            if tmp == None {
                println!("allocate_frame returned none for page_base.");
                return None;
            }

            let base = tmp.unwrap();
            heap.page_base = Some(base);

            base
        }
    };

    let current = page_base.checked_add(heap.used)?;

    let remainder = current % alignment;
    let padding = if remainder == 0 {
        0
    } else {
        alignment - remainder
    };

    let allocation_start = current.checked_add(padding)?;
    let allocation_end = allocation_start.checked_add(requested_size)?;
    let page_end = page_base.checked_add(PAGE_SIZE)?;

    if allocation_end > page_end {
        println!("allocation_end > page_end.");
        return None;
    }

    heap.used = allocation_end - page_base;

    Some(allocation_start)
}