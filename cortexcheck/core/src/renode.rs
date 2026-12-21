//! Writes what Renode needs: a platform, made from the chip's file, and a script that runs programs on it.
//!
//! The memories' places, the priority bits, the clock and the parts come from the chip's file. The processor, the
//! interrupt controller, the tick timer and the watchdogs are Renode's own.

use cortex::board::Pin;
use cortex::converter::Input;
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

/// A name that Renode's platform files take.
fn plain(id: &str) -> String {
    id.replace('-', "_")
}

/// The ports, timers and converters, for the check that reaches them: Renode's own models, with what the chip's file
/// says of their places, their reset values, their interrupts and the pins they drive. `volts` are the voltages at the
/// pins, in millionths of a volt.
pub fn parts(facts: &Facts, volts: &[(Pin, u32)], reference: f64) -> String {
    let mut out = String::new();
    let port_of = |pin: Pin| {
        facts.parts.iter().find(|part| matches!(&part.kind, PartKind::Port(port) if port.letter == pin.letter))
    };
    // The ports first, because the timers name them.
    for part in facts.parts.iter() {
        if let PartKind::Port(port) = &part.kind {
            out.push_str(&format!(
                "\n{}: GPIOPort.STM32_GPIOPort @ sysbus <{:#x}, +{:#x}>\n    modeResetValue: {:#x}\n    \
                 outputSpeedResetValue: {:#x}\n    pullUpPullDownResetValue: {:#x}\n",
                plain(&part.id), part.base, part.size, port.mode, port.speed, port.pull
            ));
        }
    }
    for (k, part) in facts.parts.iter().enumerate() {
        match &part.kind {
            PartKind::Timer(timer) => {
                let top = if timer.wide { u32::MAX } else { 0xFFFF };
                out.push_str(&format!(
                    "\n{}: Timers.STM32_Timer @ sysbus <{:#x}, +{:#x}>\n    frequency: {}\n    initialLimit: {:#x}\n",
                    plain(&part.id), part.base, part.size, facts.hertz, top
                ));
                match (part.interrupt, timer.compare_interrupt) {
                    (Some(own), Some(other)) => out.push_str(&format!(
                        "    UpdateInterrupt -> nvic@{}\n    CaptureCompareInterrupt -> nvic@{}\n", own, other
                    )),
                    (Some(own), None) => out.push_str(&format!("    IRQ -> nvic@{}\n", own)),
                    _ => {}
                }
                for channel in 0..timer.channels as usize {
                    let mut ends = Vec::new();
                    for (pin, role, timer, driven) in facts.wires.iter() {
                        if *timer == k && *driven == channel {
                            if let Some(port) = port_of(*pin) {
                                ends.push(format!("{}#{}@{}", plain(&port.id), pin.number, role));
                            }
                        }
                    }
                    if !ends.is_empty() {
                        out.push_str(&format!("    {} -> {}\n", channel, ends.join(" | ")));
                    }
                }
            }
            PartKind::Converters(converters) => {
                for (unit, inputs) in converters.inputs.iter().enumerate() {
                    let name = format!("{}_{}", plain(&part.id), unit + 1);
                    out.push_str(&format!(
                        "\n{}: Analog.STM32L5_ADC @ sysbus <{:#x}, +0x100>\n    referenceVoltage: {:?}\n    \
                         externalEventFrequency: 1000\n",
                        name, part.base + 0x100 * unit as u32, reference
                    ));
                    if let Some(interrupt) = part.interrupt {
                        out.push_str(&format!("    IRQ -> nvic@{}\n", interrupt));
                    }
                    for (channel, input) in inputs.iter() {
                        let Input::Pin(pin) = input else { continue };
                        if let Some(one) = volts.iter().find(|one| one.0 == *pin) {
                            out.push_str(&format!(
                                "\n{}_at_{}: Analog.NamedDiscreteValues @ {} {}\n    namedMicroVoltValues: \
                                 {{\"on\": {}}}\n",
                                name, channel, name, channel, one.1
                            ));
                        }
                    }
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
