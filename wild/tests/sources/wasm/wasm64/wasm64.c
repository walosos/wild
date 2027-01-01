//#Arch:wasm64
//#Object:other.c
//#LinkArgs: --export=__stack_pointer --export=__global_base
//#ExpectSym: _start
//#ExpectSym: memory
//#ExpectSym: __stack_pointer address=65536
//#ExpectSym: __global_base address=65536

extern int other_value;
extern char __global_base;
extern char __data_end;
extern char __heap_base;

int value = 42;
int* ptr = &value;
int* ptrs[2] = {&value, &other_value};
int table[8] = {1, 2, 3, 4, 5, 6, 7, 8};

typedef void (*fn)(void);
void helper(void) {}
fn fp = helper;

_Thread_local int tls_value = 7;

void _start(void) {
  if (*ptr != 42 || ptrs[0] != &value || ptrs[1] != &other_value) {
    __builtin_trap();
  }
  if (other_value != 9 || table[7] != 8) {
    __builtin_trap();
  }
  if (fp != helper) {
    __builtin_trap();
  }
  if (tls_value != 7) {
    __builtin_trap();
  }
  unsigned long global_base = (unsigned long)&__global_base;
  unsigned long data_end = (unsigned long)&__data_end;
  unsigned long heap_base = (unsigned long)&__heap_base;
  if (global_base != 65536) {
    __builtin_trap();
  }
  if ((unsigned long)&value < global_base || (unsigned long)&value >= data_end) {
    __builtin_trap();
  }
  if (heap_base < data_end) {
    __builtin_trap();
  }
}
