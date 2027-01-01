//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --export=foo
//#ReferenceLinkers:
//#DiffEnabled:false
//#WasmRunner:driver.wat
//#ExpectSym:foo address=4160

#include <stdint.h>

__attribute__((section(".data.foo"))) int foo = 0x11223344;

extern char __foo_start[];
extern char __foo_end[];

__attribute__((export_name("get_foo_addr"))) uintptr_t get_foo_addr(void) {
  return (uintptr_t)&foo;
}

__attribute__((export_name("get_start_addr"))) uintptr_t get_start_addr(void) {
  return (uintptr_t)__foo_start;
}

__attribute__((export_name("get_end_addr"))) uintptr_t get_end_addr(void) {
  return (uintptr_t)__foo_end;
}

__attribute__((export_name("get_lma_value"))) int get_lma_value(void) {
  return *(volatile int *)0x2040;
}
