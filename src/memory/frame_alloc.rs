use crate::{memory::{MAPPED_LIMIT, MAX_RANGE, Range, RangeList, get_range}, println};
use spin::Mutex;

const FRAME_SIZE: u64 = 4096;
const MAX_FRAMES: usize = (MAPPED_LIMIT / FRAME_SIZE) as usize;
const BITMAP_BYTES: usize = MAX_FRAMES / 8;

struct FrameAllocator {
    range_list: RangeList,
    total_frames: usize,
    bitmap: [u8; BITMAP_BYTES],
}

// For the bitmap, 1 means used, 0 means free.
static FRAME_ALLOCATOR: Mutex<FrameAllocator> = Mutex::new(FrameAllocator {
    range_list: RangeList { 
        ranges: [Range {
            start: 0, end: 0
        }; MAX_RANGE],
        len: 0,
     },
    total_frames: 0,
    bitmap: [0; BITMAP_BYTES],
});

pub fn initialise_frame_alloc(multiboot_info: u64) -> Result<(), &'static str> {
    let Some(range_list) = get_range(multiboot_info) else {
        return Err("Could not find a usable memory range.");
    };

    let mut total_frame: usize = 0;
    for range in &range_list.ranges[0..range_list.len] {
        if range.start >= range.end {
            return Err("End of range is smaller than start.");
        }

        if range.start % FRAME_SIZE != 0 || range.end % FRAME_SIZE != 0 {
            return Err("Start and end of range not apage aligned.");
        }

        total_frame += ((range.end - range.start) / FRAME_SIZE) as usize;
    }

    if total_frame == 0 {
        return Err("No frame found.");
    } else if total_frame > MAX_FRAMES {
        return Err("Too many frames, BITMAP in frame_alloc.rs will not be big enough.");
    }

    let mut allocator = FRAME_ALLOCATOR.lock();

    allocator.range_list = range_list;
    allocator.total_frames = total_frame;
    allocator.bitmap = [0; BITMAP_BYTES];
    
    Ok(())
}

pub fn allocate_frame() -> Option<u64> {
    let mut allocator = FRAME_ALLOCATOR.lock();

    for frame_i in 0..allocator.total_frames {
        let byte_i = frame_i / 8;
        let bit_i = frame_i % 8;
        let mask = 1u8 << bit_i;

        if allocator.bitmap[byte_i] & mask != 0 {
            continue;
        }

        let mut remaining = frame_i;
        for range_index in 0..allocator.range_list.len {
            let range = allocator.range_list.ranges[range_index];
            let frame_amount = ((range.end - range.start) / FRAME_SIZE) as usize;

            if remaining < frame_amount {
                allocator.bitmap[byte_i] |= mask;
                let addr = range.start + remaining as u64 * FRAME_SIZE;
                return Some(addr)
            }

            remaining -= frame_amount;
        }

        println!("Could not find range index.");
        return None;
    }

    println!("Could not find an available frame index.");
    None
}

pub fn free_frame(addr: u64) -> Result<(), &'static str> {
    let mut allocator = FRAME_ALLOCATOR.lock();

    if addr % FRAME_SIZE != 0 {
        return Err("Freed address is not page-aligned");
    }

    let mut frames_before:usize = 0;
    let mut frame_index = None;

    for range in &allocator.range_list.ranges[0..allocator.range_list.len]{
        if addr >= range.start && addr < range.end {
            let frames_in_range = ((addr - range.start) / FRAME_SIZE) as usize;
            frame_index = Some(frames_before + frames_in_range);
            break;
        }

        let frames_in_range = ((range.end - range.start) / FRAME_SIZE) as usize;
        frames_before += frames_in_range;
    }

    let Some(frame_i) = frame_index else {
        return Err("Address is outside managed ranges.");
    };

    let byte_i = frame_i / 8;
    let bit_i = frame_i % 8;
    let mask = 1u8 << bit_i;

    if (allocator.bitmap[byte_i] >> bit_i) & 0x1 == 0 {
        return Err("Double frees are not allowed.");
    }

    allocator.bitmap[byte_i] &= !mask;
    Ok(())
}
