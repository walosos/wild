SECTIONS {
    .data.keep 0x1000 : {
        KEEP(*(.data.keep))
    }

    .data.sorted 0x2000 : {
        *(SORT_BY_NAME(.data.s*))
        ASSERT(sa_marker < sb_marker, "SORT_BY_NAME order mismatch");
    }

    /DISCARD/ : {
        *(.data.drop)
    }
}
