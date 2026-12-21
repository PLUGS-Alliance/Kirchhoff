/* Where the program goes in the STM32G431KB: 128 KB of flash, and the first 22 KB of RAM. */
MEMORY
{
  FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 128K
  RAM (rwx) : ORIGIN = 0x20000000, LENGTH = 22K
}

ENTRY(reset)

SECTIONS
{
  .text : ALIGN(8)
  {
    __vectors = .;
    KEEP(*(.vectors))
    *(.text .text.*)
    *(.rodata .rodata.*)
    . = ALIGN(8);
  } > FLASH

  .data : ALIGN(4)
  {
    __data_start = .;
    *(.data .data.*)
    . = ALIGN(4);
    __data_end = .;
  } > RAM AT > FLASH
  __data_load = LOADADDR(.data);
  /* The build puts the program's sum here. */
  __image_end = ALIGN(LOADADDR(.data) + SIZEOF(.data), 4);

  .bss (NOLOAD) : ALIGN(4)
  {
    __bss_start = .;
    *(.bss .bss.* COMMON)
    . = ALIGN(4);
    __bss_end = .;
  } > RAM

  /* The handlers' stack: what is left, and at least a kilobyte of it. */
  __stack_low = ALIGN(__bss_end, 8);
  __stack_top = ORIGIN(RAM) + LENGTH(RAM);
  ASSERT(__stack_top - __stack_low >= 1024, "no space for the handlers' stack")

  /DISCARD/ : { *(.ARM.exidx .ARM.exidx.* .ARM.extab .ARM.extab.* .comment .ARM.attributes) }
}
