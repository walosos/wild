SECTIONS {
    .data 0x1000 : AT(0x2000) {
        KEEP(*(.data.foo))
        KEEP(*(.data.ptr))
    }
    .bss 0x3000 : {
        KEEP(*(.bss))
    }
}
