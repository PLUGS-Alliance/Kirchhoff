//! Writes what Renode needs: a platform, made from the chip's file, and a script that runs programs on it.
//!
//! The memories' places, the priority bits, the clock and the parts come from the chip's file. The processor, the
//! interrupt controller, the tick timer and the watchdogs are Renode's own.

use cortex::facts::{Facts, PartKind};

/// Renode's processor carries out this many million instructions in a second of its time. Its clock and its
/// instructions are apart, so this only has to be a whole number.
pub fn platform(facts: &Facts) -> String {
    let mut out = format!("// {}, written by cortexcheck from chips/{}.json.\n\n", facts.id, facts.id);
    for memory in facts.memories.iter() {
        out.push_str(&format!("{}: Memory.MappedMemory @ {{ ", memory.id));
        for (k, base) in memory.bases.iter().enumerate() {
            out.push_str(&format!("{}sysbus {:#x}", if k > 0 { "; " } else { "" }, base));
        }
        out.push_str(&format!(" }}\n    size: {:#x}\n\n", memory.size));
    }
    let mask = 0xFF00u32 >> facts.processor.priority_bits & 0xFF;
    out.push_str(&format!(
        "nvic: IRQControllers.NVIC @ sysbus 0xE000E000\n    priorityMask: {:#x}\n    systickFrequency: {}\n    \
         IRQ -> cpu@0\n\ncpu: CPU.CortexM @ sysbus\n    cpuType: \"cortex-m4\"\n    nvic: nvic\n",
        mask, facts.hertz
    ));
    for part in facts.parts.iter() {
        match &part.kind {
            PartKind::Independent(slow) => out.push_str(&format!(
                "\n{}: Timers.STM32_IndependentWatchdog @ sysbus {:#x}\n    frequency: {}\n    windowOption: {}\n",
                part.id, part.base, slow.hertz, slow.window
            )),
            PartKind::Requests(_) => {
                out.push_str(&format!("\n{}: Timers.NRF52840_Watchdog @ sysbus {:#x}\n", part.id, part.base));
                if let Some(interrupt) = part.interrupt {
                    out.push_str(&format!("    -> nvic@{}\n", interrupt));
                }
            }
            _ => {}
        }
    }
    out
}

/// One program for Renode to run.
pub struct Job {
    pub image: String,
    /// Where what it leaves in RAM goes.
    pub out: String,
    /// How long it runs, in seconds of Renode's time.
    pub seconds: String,
}

/// A script that runs programs one after the other on one machine.
pub fn script(facts: &Facts, platform: &str, code: u32, ram: (u32, u32), mips: u32, jobs: &[Job]) -> String {
    let name = &facts.memories.iter().find(|memory| memory.bases[0] == ram.0).map(|memory| memory.id.clone());
    let ram_name = match name {
        Some(id) => id.clone(),
        None => String::from("sram"),
    };
    let mut out = String::from("logLevel 3\nmach create \"chip\"\n");
    out.push_str(&format!("machine LoadPlatformDescription @{}\n", platform));
    out.push_str(&format!("cpu PerformanceInMips {}\n", mips));
    for job in jobs {
        out.push_str(&format!("sysbus.{} ZeroAll\n", ram_name));
        out.push_str(&format!("sysbus LoadBinary @{} {:#x}\n", job.image, code));
        out.push_str(&format!("machine Reset\ncpu VectorTableOffset {:#x}\n", code));
        out.push_str(&format!("emulation RunFor \"{}\"\n", job.seconds));
        out.push_str(&format!("sysbus.{} DumpBinary @{} 0 {:#x}\n", ram_name, job.out, ram.1));
    }
    out.push_str("quit\n");
    out
}
