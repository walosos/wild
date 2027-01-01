(module
  (import "test" "memory" (memory 1))
  (import "test" "get_foo_addr" (func $get_foo_addr (result i32)))
  (import "test" "get_start_addr" (func $get_start_addr (result i32)))
  (import "test" "get_end_addr" (func $get_end_addr (result i32)))
  (import "test" "get_lma_value" (func $get_lma_value (result i32)))

  (func (export "_start")
    call $get_foo_addr
    i32.const 0x1040
    i32.ne
    if
      unreachable
    end

    call $get_start_addr
    i32.const 0x1040
    i32.ne
    if
      unreachable
    end

    call $get_end_addr
    i32.const 0x1044
    i32.ne
    if
      unreachable
    end

    call $get_lma_value
    i32.const 0x11223344
    i32.ne
    if
      unreachable
    end
  )
)
