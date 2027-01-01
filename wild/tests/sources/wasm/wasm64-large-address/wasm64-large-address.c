//#Arch:wasm64
//#LinkArgs: -z stack-size=4294967296 --stack-first --export=__stack_pointer --export=__global_base
//#ExpectSym: __stack_pointer address=4294967296
//#ExpectSym: __global_base address=4294967296
//#RunEnabled: false

int value = 42;

void _start(void) {
  if (value != 42) {
    __builtin_trap();
  }
}
