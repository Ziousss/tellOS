# tellOS

tellOS is a small x86-64 operating system project written in Rust and assembly. It boots through GRUB using the Multiboot2 protocol and currently provides several basic features such as interrupt handling, VGA text output, and memory management.

This is a learning project and is still under development.

## Current features

- 32-bit boot setup and transition to 64-bit long mode.
- Basic page tables with identity-mapped memory for the kernel's current address range.
- Multiboot2 memory-map parsing and a physical-page allocator for the selected usable ranges.
- A basic kernel heap allocator with allocation and free operations.
- GDT, TSS, IDT, PIC, and PIT initialization.
- Basic CPU exception reporting, timer ticks, and keyboard input.
- VGA text-mode output and a terminal with `clear`, `echo`, `help`, and `uptime` commands.

## Requirements

The Makefile expects these tools to be available in `PATH`:

- Rust nightly, with the `rust-src` component installed (the build uses `-Zbuild-std`).
- GNU Make.
- NASM.
- An x86-64 linker (`ld`).
- GRUB rescue tooling (`grub-mkrescue` or `grub2-mkrescue`) to create a bootable ISO.
- QEMU (`qemu-system-x86_64`) to run the ISO.
- `rust-gdb` for the `make gdb` target.

The Rust target specification is in `x86_64-tellos.json`, and the default Makefile architecture is `x86_64`.

## Build and run

Build the kernel binary:

```sh
make
```

Create the ISO:

```sh
make iso
```

Build the ISO if needed and boot it in QEMU:

```sh
make run
```

## Debugging

Start QEMU paused with its GDB server enabled:

```sh
make debug
```

In another terminal, connect with:

```sh
make gdb
```

Run QEMU with interrupt and CPU reset logging enabled:

```sh
make debug-int
```

This writes the QEMU log to `qemu.log`.

## Clean generated files

```sh
make clean
```

This runs `cargo clean` and removes the `build` directory and `qemu.log`.

## Project layout

- `src/arch/x86_64/` — boot assembly, linker script, and GRUB configuration.
- `src/memory/` — Multiboot2 memory-map parsing, physical-page allocation, address translation, and kernel heap code.
- `src/interrupts_handler/` — GDT, IDT, PIC/PIT setup, and interrupt handlers.
- `src/terminal/` — terminal input and built-in commands.
- `src/vga_buffer/` — VGA text-mode output and printing macros.
- `include/arch/x86_64/` — NASM include files.
