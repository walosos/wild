SECTIONS {
    . = 0x80;
    . = ALIGN(0x100);

    .data.empty : {
        __empty = .;
    }

    .data.foo 0x1040 : AT(0x2040) {
        __foo_start = .;
        KEEP(*(.data.foo))
        __foo_end = .;
    }

    ASSERT(ADDR(.data.foo) == 0x1040, "ADDR(.data.foo) mismatch")
    ASSERT(__foo_start == 0x1040, "__foo_start mismatch")
    ASSERT(__foo_end - __foo_start == 4, "__foo_end mismatch")
    ASSERT(__empty == 0x100, "__empty mismatch")
}
