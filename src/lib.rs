#![no_std]
#![feature(abi_x86_interrupt)]

use core::arch::asm;
use crate::{
    interrupts_handler::interrupt_init,
    memory::{
        allocate_physical_page, free_physical_page, page_alloc_init,
        addr_translation, kernel_heap_allocator, kernel_heap_free, map_page, unmap_page,
    },
    vga_buffer::clear_screen,
};

mod interrupts_handler;
mod memory;
mod terminal;
mod vga_buffer;

// Main Rust function, called at the end of the assembly code.
#[unsafe(no_mangle)]
pub extern "C" fn rust_init(multiboot_info: u64) {
    clear_screen();

    if let Err(_error) = page_alloc_init(multiboot_info) {
        println!("Could not initialise page allocator.");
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
