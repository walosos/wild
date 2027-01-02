//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --wasm-passive-segments --wasm-passive-no-memory --import-memory
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#ExpectError:--wasm-passive-no-memory cannot be combined with --import-memory

__attribute__((section(".data.foo"))) int foo = 7;
