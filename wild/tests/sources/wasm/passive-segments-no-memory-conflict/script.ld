SECTIONS {
    .data 0x1000 : {
        KEEP(*(.data.foo))
    }
}
