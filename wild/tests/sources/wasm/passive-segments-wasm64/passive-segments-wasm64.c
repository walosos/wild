//#LinkerScript:script.ld
//#Arch:wasm64
//#LinkArgs:--no-entry --wasm-passive-segments --wasm-passive-no-memory
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#NoSection:Memory
//#NoSection:Start
//#ExpectSection:Data
//#ExpectDataSegmentCount:1
//#ExpectPassiveDataSegmentCount:1
//#ExpectPassiveDataSegment:0=0x070000000010000000000000

__attribute__((section(".data.foo"))) int foo = 7;
__attribute__((section(".data.ptr"))) int *ptr = &foo;
