use crate::memory::{Range, get_good_range};
use spin::Mutex;

const FRAME_SIZE: u64 = 4096;
const MAX_FRAMES: usize = 2048;
const BITMAP_BYTES: usize = MAX_FRAMES / 8;

struct FrameAllocator {
    range: Range,
    total_frames: usize,
    bitmap: [u8; BITMAP_BYTES],
}

// For the bitmap, 1 means used, 0 means free.
static FRAME_ALLOCATOR: Mutex<FrameAllocator> = Mutex::new(FrameAllocator {
    range: Range { start: 0, end: 0 },
    total_frames: 0,
    bitmap: [0; BITMAP_BYTES],
});

pub fn initialise_frame_alloc(multiboot_info: u64) -> Result<(), &'static str> {
    let Some(range) = get_good_range(multiboot_info) else {
        return Err("Could not find a usable memory range.");
    };

    if range.start >= range.end {
        return Err("empty or invalid memory range");
    }

    if range.start % FRAME_SIZE != 0 || range.end % FRAME_SIZE != 0 {
        return Err("memory range is not page-aligned");
    }

    let total_frames = ((range.end - range.start) / FRAME_SIZE) as usize;

    if total_frames == 0 || total_frames > MAX_FRAMES {
        return Err("memory range exceeds allocator capacity");
    }

    let mut allocator = FRAME_ALLOCATOR.lock();
    allocator.range = range;
    allocator.total_frames = total_frames;
    allocator.bitmap = [0; BITMAP_BYTES];

    Ok(())
}

pub fn allocate_frame() -> Option<u64> {
    let mut allocator = FRAME_ALLOCATOR.lock();

    for frame_i in 0..allocator.total_frames {
        let byte_i = frame_i / 8;
        let bit_i = frame_i % 8;
        let mask = 1u8 << bit_i;

        if allocator.bitmap[byte_i] & mask == 0 {
            allocator.bitmap[byte_i] |= mask;

            let addr = allocator.range.start + frame_i as u64 * FRAME_SIZE;

            return Some(addr);
        }
    }

    None
}

pub fn free_frame(addr: u64) -> Result<(), &'static str> {
    let mut allocator = FRAME_ALLOCATOR.lock();

    if addr % FRAME_SIZE != 0 {
        return Err("address is not page-aligned");
    }

    if addr < allocator.range.start || addr >= allocator.range.end {
        return Err("Address is outside managed range");
    }

    let frame_i = ((addr - allocator.range.start) / FRAME_SIZE) as usize;
    let byte_i = frame_i / 8;
    let bit_i = frame_i % 8;
    let mask = 1u8 << bit_i;

    if (allocator.bitmap[byte_i] >> bit_i) & 0x1 == 0 {
        return Err("Double frees are not allowed.");
    }

    allocator.bitmap[byte_i] &= !mask;
    Ok(())
}
