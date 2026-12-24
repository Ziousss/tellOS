#![no_std]
#![feature(abi_x86_interrupt)]

use core::arch::asm;

use crate::{
    interrupts_handler::interrupt_init,
    memory::{get_good_range, initialise_frame_alloc, kernel_heap_allocator},
    vga_buffer::clear_screen,
};

mod interrupts_handler;
mod memory;
mod terminal;
mod vga_buffer;

// This is the main rust function.
// It is called at the end of the assembly code.
#[unsafe(no_mangle)]
pub extern "C" fn rust_init(multiboot_info: u64) {
    // First thing to do!
    clear_screen();

    let Some(range) = get_good_range(multiboot_info) else {
        println!("Could not find a usable memory range.");
        return;
    };

    if let Err(_error) = initialise_frame_alloc(range) {
        println!("Could not initialise frame allocator.");
        return;
    }

    interrupt_init();

    println!("Memory allocator initialised");
    println!("Kernel ready to use!!");
    terminal::run();
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    unsafe {
        crate::vga_buffer::WRITER.force_unlock();
    }
    println!("KERNEL PANIC: {}", info);
    loop {
        unsafe {
            asm!("hlt", options(nomem, nostack, preserves_flags));
        }
    }
}
