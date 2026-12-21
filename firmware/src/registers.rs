//! The chip's registers, as far as this program uses them. The addresses and bits are from ST's header `stm32g431xx.h`.

use core::ptr::{read_volatile, write_volatile};

#[derive(Clone, Copy)]
pub struct Register(pub u32);

impl Register {
    pub fn get(self) -> u32 {
        unsafe { read_volatile(self.0 as *const u32) }
    }

    pub fn set(self, value: u32) {
        unsafe { write_volatile(self.0 as *mut u32, value) }
    }

    pub fn on(self, bits: u32) {
        self.set(self.get() | bits);
    }

    pub fn off(self, bits: u32) {
        self.set(self.get() & !bits);
    }

    /// Puts a value into a field of so many bits.
    pub fn field(self, place: u32, bits: u32, value: u32) {
        let mask = (1 << bits) - 1 << place;
        self.set(self.get() & !mask | value << place);
    }

    pub fn wait(self, bits: u32) {
        while self.get() & bits == 0 {}
    }
}

pub const RCC_CR: Register = Register(0x4002_1000);
pub const RCC_CFGR: Register = Register(0x4002_1008);
pub const RCC_PLLCFGR: Register = Register(0x4002_100C);
pub const RCC_AHB2ENR: Register = Register(0x4002_104C);
pub const RCC_APB1ENR1: Register = Register(0x4002_1058);
pub const RCC_APB2ENR: Register = Register(0x4002_1060);
pub const FLASH_ACR: Register = Register(0x4002_2000);
/// What the factory sets once and the program can't change: who may read or load the flash, which pages can't be written, and where the
/// chip starts.
pub const FLASH_OPTR: Register = Register(0x4002_2020);
pub const FLASH_WRP1AR: Register = Register(0x4002_202C);
pub const FLASH_SEC1R: Register = Register(0x4002_2070);
/// The keys, the status and the control of the flash's program step.
pub const FLASH_KEYR: Register = Register(0x4002_2008);
pub const FLASH_SR: Register = Register(0x4002_2010);
pub const FLASH_CR: Register = Register(0x4002_2014);
/// The one-time area: 1 KB that is written a double word at a time, and never erased.
pub const ONE_TIME: u32 = 0x1FFF_7000;
pub const PWR_CR5: Register = Register(0x4000_7080);

pub const IWDG_KR: Register = Register(0x4000_3000);
pub const IWDG_PR: Register = Register(0x4000_3004);
pub const IWDG_RLR: Register = Register(0x4000_3008);
pub const IWDG_SR: Register = Register(0x4000_300C);

/// The registers of a port, by their distance from its start.
pub const PORTS: [u32; 2] = [0x4800_0000, 0x4800_0400];
pub const MODER: u32 = 0x00;
pub const PUPDR: u32 = 0x0C;
pub const IDR: u32 = 0x10;
pub const BSRR: u32 = 0x18;
pub const AFR: u32 = 0x20;

pub const TIM1: u32 = 0x4001_2C00;
pub const TIM2: u32 = 0x4000_0000;
pub const TIM6: u32 = 0x4000_1000;
pub const CR1: u32 = 0x00;
pub const CR2: u32 = 0x04;
pub const EGR: u32 = 0x14;
pub const CCMR1: u32 = 0x18;
pub const CCMR2: u32 = 0x1C;
pub const CCER: u32 = 0x20;
pub const CNT: u32 = 0x24;
pub const PSC: u32 = 0x28;
pub const ARR: u32 = 0x2C;
pub const BDTR: u32 = 0x44;
pub const TIM1_CCR1: Register = Register(TIM1 + 0x34);
pub const TIM2_CCR3: Register = Register(TIM2 + 0x3C);

pub const ADC1: u32 = 0x5000_0000;
pub const ADC2: u32 = 0x5000_0100;
pub const ADC_CCR: Register = Register(0x5000_0308);
pub const ISR: u32 = 0x00;
pub const IER: u32 = 0x04;
pub const CR: u32 = 0x08;
pub const CFGR: u32 = 0x0C;
pub const CFGR2: u32 = 0x10;
pub const SMPR1: u32 = 0x14;
pub const SMPR2: u32 = 0x18;
pub const SQR1: u32 = 0x30;
pub const DR: u32 = 0x40;
pub const JSQR: u32 = 0x4C;
pub const JDR1: u32 = 0x80;

pub const OPAMP1_CSR: Register = Register(0x4001_0300);

pub const SYST_CSR: Register = Register(0xE000_E010);
pub const SYST_RVR: Register = Register(0xE000_E014);
pub const SYST_CVR: Register = Register(0xE000_E018);
pub const NVIC_ISER0: Register = Register(0xE000_E100);
pub const NVIC_IPR4: Register = Register(0xE000_E410);
pub const SCB_ICSR: Register = Register(0xE000_ED04);
pub const SCB_SHPR3: Register = Register(0xE000_ED20);
pub const MPU_CTRL: Register = Register(0xE000_ED94);
pub const MPU_RNR: Register = Register(0xE000_ED98);
pub const MPU_RBAR: Register = Register(0xE000_ED9C);
pub const MPU_RASR: Register = Register(0xE000_EDA0);
