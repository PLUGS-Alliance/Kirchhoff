//! Where a test program keeps its things in a chip's memories. All of it follows from the chip's file.

use cortex::facts::Facts;

/// Bytes of the scratch memory that the tested instructions load from and store to.
pub const SCRATCH: u32 = 128;
/// Bytes from the bottom of the RAM: the main stack ends here, and a load may reach back 4095 bytes from the scratch
/// memory without meeting it.
const MAIN_STACK: u32 = 0x300;
const FREE: u32 = 0x400;
const SCRATCH_AT: u32 = 0x1400;
const VARIABLES_AT: u32 = 0x1600;
const RECORDS_AT: u32 = 0x1680;

#[derive(Clone)]
pub struct Places {
    /// The flash's address, and its size.
    pub code: u32,
    pub code_size: u32,
    pub ram: u32,
    pub ram_size: u32,
    pub main_stack: u32,
    /// The bottom of the memory where a test's own stack may be.
    pub free: u32,
    pub scratch: u32,
    pub variables: u32,
    pub records: u32,
    pub interrupts: u32,
    /// The bits of a priority that the chip has. A base priority is only ever set with these: Renode keeps the others
    /// and compares with them, where the chip has nothing to keep them in.
    pub priorities: u32,
}

/// The first flash and the first RAM of the chip's file.
pub fn places(facts: &Facts) -> Result<Places, String> {
    let mut code = None;
    let mut ram = None;
    for memory in facts.memories.iter() {
        let place = (memory.bases[0], memory.size);
        if memory.fixed && code.is_none() {
            code = Some(place);
        }
        if !memory.fixed && ram.is_none() {
            ram = Some(place);
        }
    }
    let (Some((code, code_size)), Some((ram, ram_size))) = (code, ram) else {
        return Err(format!("{} has no flash or no RAM", facts.id));
    };
    if ram_size < 2 * RECORDS_AT {
        return Err(format!("{} has too little RAM for the test programs", facts.id));
    }
    Ok(Places {
        code,
        code_size,
        ram,
        ram_size,
        main_stack: ram + MAIN_STACK,
        free: ram + FREE,
        scratch: ram + SCRATCH_AT,
        variables: ram + VARIABLES_AT,
        records: ram + RECORDS_AT,
        interrupts: facts.processor.interrupts,
        priorities: 0xFF00 >> facts.processor.priority_bits & 0xFF,
    })
}

impl Places {
    /// Bytes for what a program records.
    pub fn room(&self) -> u32 {
        self.ram + self.ram_size - self.records
    }

    /// The names that every program is assembled with.
    pub fn names(&self) -> Vec<(&'static str, u32)> {
        vec![
            ("CODE", self.code),
            ("MAIN_STACK", self.main_stack),
            ("FREE", self.free),
            ("SCRATCH", self.scratch),
            ("VARIABLES", self.variables),
            ("RECORDS", self.records),
            ("INTERRUPTS", self.interrupts),
        ]
    }
}
