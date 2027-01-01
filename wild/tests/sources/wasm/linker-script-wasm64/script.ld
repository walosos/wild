SECTIONS {
    .data.foo 0x1040 : AT(0x2040) {
        __foo_start = .;
        *(.data.foo)
        __foo_end = .;
    }
    ASSERT(ADDR(.data.foo) == 0x1040, "ADDR(.data.foo) mismatch")
    ASSERT(__foo_end - __foo_start == 4, "__foo size mismatch")
}
