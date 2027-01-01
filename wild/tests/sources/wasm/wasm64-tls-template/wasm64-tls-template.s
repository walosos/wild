//#Arch:wasm64
//#LinkArgs: --shared-memory --max-memory=131072
//#ReferenceLinkers:
//#ExpectSym: __wasm_init_tls
//#ExpectSharedMemory: true

    .globaltype __tls_base, i64
    .functype __wasm_init_tls (i64) -> ()

    .globl _start
_start:
    .functype _start () -> ()
    i64.const tls_space_a
    call __wasm_init_tls

    # *tls1 == &tls2 in this thread.
    global.get __tls_base
    i64.const tls1@TLSREL
    i64.add
    i64.load 0
    global.get __tls_base
    i64.const tls2@TLSREL
    i64.add
    i64.ne
    if
      unreachable
    end_if

    global.get __tls_base
    i64.const tls1@TLSREL
    i64.add
    i64.load 0
    i64.load 0
    i64.const 42
    i64.ne
    if
      unreachable
    end_if

    # A pointer slot at a non-zero offset within the TLS block is also fixed up.
    global.get __tls_base
    i64.const tls2@TLSREL
    i64.add
    i64.load 8
    global.get __tls_base
    i64.const tls2@TLSREL
    i64.add
    i64.ne
    if
      unreachable
    end_if

    # The first thread's copy still points into its own block.
    i64.const tls_space_a
    i64.const tls1@TLSREL
    i64.add
    i64.load 0
    i64.const tls_space_a
    i64.const tls2@TLSREL
    i64.add
    i64.ne
    if
      unreachable
    end_if
    end_function

    .section .tdata.tls1,"T",@
    .p2align 3
    .globl tls1
tls1:
    .int64 tls2
    .size tls1, 8

    .section .tdata.tls2,"T",@
    .p2align 3
    .globl tls2
tls2:
    .int64 42
    .int64 tls2
    .size tls2, 16

    .section .data.space_a,"",@
    .p2align 3
    .globl tls_space_a
tls_space_a:
    .zero 64
    .size tls_space_a, 64

    .section .custom_section.target_features,"",@
    .int8 3
    .int8 43
    .int8 7
    .ascii "atomics"
    .int8 43
    .int8 11
    .ascii "bulk-memory"
    .int8 43
    .int8 8
    .ascii "memory64"
