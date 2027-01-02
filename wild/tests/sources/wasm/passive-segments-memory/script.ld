SECTIONS {
    .data 0x30000 : AT(0x1000) {
        KEEP(*(.data.foo))
    }
}
