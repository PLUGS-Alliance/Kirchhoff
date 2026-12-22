//! Asks LLVM's disassembler which pairs of halfwords are an instruction of the chip's processor.
//!
//! An outside tool, like Renode: `cortexcheck` compiles it with the pinned toolchain's `rustc` against the LLVM
//! library that the toolchain holds, runs it, and reads its answers. No crate depends on it.
//!
//! `llvm PAIRS ANSWERS`: PAIRS holds two halfwords for each question, low byte first. ANSWERS gets one byte for each:
//! how many bytes long the instruction is, or 0 if LLVM knows none, or calls it unpredictable.

use std::ffi::{c_char, c_int, c_void};

extern "C" {
    fn LLVMInitializeARMTargetInfo();
    fn LLVMInitializeARMTargetMC();
    fn LLVMInitializeARMDisassembler();
    fn LLVMCreateDisasmCPU(
        triple: *const c_char, cpu: *const c_char, info: *mut c_void, kind: c_int, get: *const c_void, look: *const c_void,
    ) -> *mut c_void;
    fn LLVMDisasmInstruction(of: *mut c_void, bytes: *mut u8, size: u64, at: u64, out: *mut c_char, room: usize) -> usize;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pairs = std::fs::read(&args[1]).expect("the pairs");
    let mut answers = Vec::new();
    unsafe {
        LLVMInitializeARMTargetInfo();
        LLVMInitializeARMTargetMC();
        LLVMInitializeARMDisassembler();
        let nothing = std::ptr::null_mut();
        let of = LLVMCreateDisasmCPU(
            c"thumbv7em-none-eabi".as_ptr(), c"cortex-m4".as_ptr(), nothing, 0, std::ptr::null(), std::ptr::null(),
        );
        assert!(!of.is_null(), "LLVM has no such disassembler");
        let mut text = [0 as c_char; 256];
        // LLVM remembers an if-then instruction and reads the next four as its block. These four end the block.
        let mut filler = [0x00u8, 0xBF, 0x00, 0xBF];
        for pair in pairs.chunks_exact(4) {
            let mut four = [pair[0], pair[1], pair[2], pair[3]];
            answers.push(LLVMDisasmInstruction(of, four.as_mut_ptr(), 4, 0, text.as_mut_ptr(), 256) as u8);
            if pair[1] == 0xBF {
                for _ in 0..4 {
                    LLVMDisasmInstruction(of, filler.as_mut_ptr(), 4, 0, text.as_mut_ptr(), 256);
                }
            }
        }
    }
    std::fs::write(&args[2], answers).expect("the answers");
}
