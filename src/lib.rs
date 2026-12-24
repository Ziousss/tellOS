#![no_std]
#![feature(abi_x86_interrupt)]

use core::arch::asm;

use crate::{
    interrupts_handler::interrupt_init, memory::initialise_frame_alloc, vga_buffer::clear_screen,
};

mod interrupts_handler;
mod memory;
mod terminal;
mod vga_buffer;

// Main Rust function, called at the end of the assembly code.
#[unsafe(no_mangle)]
pub extern "C" fn rust_init(multiboot_info: u64) {
    clear_screen();

    if let Err(_error) = initialise_frame_alloc(multiboot_info) {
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
