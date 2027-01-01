SECTIONS {
    .data.foo 0x1040 : AT(0x2040) {
        KEEP(*(.data.foo))
    }
    .bss 0x3000 : {
        KEEP(*(.bss))
    }
}
