use crate::{
    interrupts_handler::read_cr3, memory::{PAGE_SIZE, allocate_physical_page},
};
use core::{arch::asm, ptr::write_volatile};

const ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
const HUGE_PAGE: u64 = 1 << 7;

pub fn addr_translation(virt: u64) -> Option<u64> {
    let p4_index = (virt >> 39) & 0x1ff;
    let p3_index = (virt >> 30) & 0x1ff;
    let p2_index = (virt >> 21) & 0x1ff;
    let p1_index = (virt >> 12) & 0x1ff;
    let offset = virt & 0xfff;

    let cr3 = read_cr3();
    let p1_entry;

    unsafe {
        let p4_entry = read_entry(cr3, p4_index)?;
        let p3_entry = read_entry(p4_entry, p3_index)?;
        let p2_entry = read_entry(p3_entry, p2_index)?;
        p1_entry = read_entry(p2_entry, p1_index)?;
    }

    let phys_addr = (p1_entry & ADDR_MASK) | offset;

    Some(phys_addr)
}

unsafe fn read_entry(table: u64, index: u64) -> Option<u64> {
    let pointer = (table & ADDR_MASK) as *const u64;
    let entry = unsafe { pointer.add(index as usize).read_volatile() };

    if entry & 1 == 0 {
        return None;
    }

    Some(entry)
}

pub fn map_page(virt_addr: u64, phys_addr: u64) -> Result<(), &'static str>{
    if virt_addr % PAGE_SIZE != 0 {
        return Err("virt_addr is not page-aligned.");
    } else if phys_addr % PAGE_SIZE != 0 {
        return Err("phys_addr is not page-aligned.");
    } else if phys_addr == 0 || virt_addr == 0 {
        return Err("Not allowed to map anything to physical 0.");
    }
    
    let upper_bits = virt_addr >> 48;
    let is_cannonical = if virt_addr & (1 << 47) == 0 {
        upper_bits == 0
    } else {
        upper_bits == 0xffff
    };

    if !is_cannonical {
        return Err("virt_addr is not is_cannonical");
    }

    if phys_addr & !ADDR_MASK != 0 {
        return Err("phys_addr exceeds the supported physical address width.");
    }

    let p4_index = ((virt_addr >> 39) & 0x1ff) as usize;
    let p3_index = ((virt_addr >> 30) & 0x1ff) as usize;
    let p2_index = ((virt_addr >> 21) & 0x1ff) as usize;
    let p1_index = ((virt_addr >> 12) & 0x1ff) as usize;

    let p4_table = read_cr3() & ADDR_MASK;
    let p3_table = unsafe { get_or_create_table(p4_table, p4_index)? };
    let p2_table = unsafe { get_or_create_table(p3_table, p3_index)? };
    let p1_table = unsafe { get_or_create_table(p2_table, p2_index)? };

    let p1_entry = (p1_table as *mut u64).wrapping_add(p1_index as usize);
    let old_entry = unsafe { p1_entry.read_volatile() };

    if old_entry & PRESENT != 0 {
        return Err("Virtual page is already mapped.");
    }

    unsafe {
        p1_entry.write_volatile(phys_addr | PRESENT | WRITABLE);
        asm!(
            "invlpg [{}]", 
            in(reg) virt_addr, 
            options(nostack, preserves_flags)
        );
    }

    Ok(())
}

pub fn unmap_page(virt_addr: u64) -> Result<u64, &'static str> {
    if virt_addr % PAGE_SIZE != 0 {
        return Err("virt_addr is not page-aligned.");
    }

    let upper_bits = virt_addr >> 48;
    let is_canonical = if virt_addr & (1 << 47) == 0 {
        upper_bits == 0
    } else {
        upper_bits == 0xffff
    };

    if !is_canonical {
        return Err("virt_addr is not is_canonical");
    }

    let p4_index = ((virt_addr >> 39) & 0x1ff) as usize;
    let p3_index = ((virt_addr >> 30) & 0x1ff) as usize;
    let p2_index = ((virt_addr >> 21) & 0x1ff) as usize;
    let p1_index = ((virt_addr >> 12) & 0x1ff) as usize;

    let p4_table = read_cr3() & ADDR_MASK;
    let p3_table = unsafe { 
        let parent_table = (p4_table as *mut u64).wrapping_add(p4_index);
        let entry = parent_table.read_volatile();
        if entry & PRESENT == 0 {
            return Err("Virtual page is already unmapped.");
        }

        entry & ADDR_MASK
    };

    let p2_table = unsafe { 
        let parent_table = (p3_table as *mut u64).wrapping_add(p3_index);
        let entry = parent_table.read_volatile();
        if entry & PRESENT == 0 {
            return Err("Virtual page is already unmapped.");
        }

        if entry & HUGE_PAGE != 0 {
            return Err("Huge pages unsupported");
        }

        entry & ADDR_MASK
    };

    let p1_table = unsafe { 
        let parent_table = (p2_table as *mut u64).wrapping_add(p2_index);
        let entry = parent_table.read_volatile();
        if entry & PRESENT == 0 {
            return Err("Virtual page is already unmapped.");
        }

        if entry & HUGE_PAGE != 0 {
            return Err("Huge pages unsupported");
        }

        entry & ADDR_MASK
    };

    let p1_entry = (p1_table as *mut u64).wrapping_add(p1_index as usize);
    let p1_content = unsafe { p1_entry.read_volatile() };

    if p1_content & PRESENT == 0 {
        return Err("Virtual page is already unmapped.");
    }

    let phys_addr = p1_content & ADDR_MASK;

    unsafe {
        p1_entry.write_volatile(0);
        asm!(
            "invlpg [{}]", 
            in(reg) virt_addr, 
            options(nostack, preserves_flags)
        );
    }

    Ok(phys_addr)
}

unsafe fn get_or_create_table(parent_table: u64, index: usize) -> Result<u64, &'static str> {
    let parent_entry = unsafe { (parent_table as *mut u64).wrapping_add(index) };
    let mut entry = unsafe { parent_entry.read_volatile() };

    if entry & PRESENT != 0 {
        if entry & HUGE_PAGE != 0 {
            return Err("Cannot walk through a huge-page mapping");
        }

        if entry & WRITABLE == 0 {
            entry |= WRITABLE;
            unsafe { parent_entry.write_volatile(entry) };
        }

        return Ok(entry & ADDR_MASK);
    }

    let table_page = allocate_physical_page().ok_or("Could not allocate a page-table page.")?;

    let table_pointer = table_page as *mut u64;
    for i in 0..512 {
        unsafe { table_pointer.add(i).write_volatile(0); }
    }

    unsafe { parent_entry.write_volatile(table_page | PRESENT | WRITABLE) };

    Ok(table_page)
}