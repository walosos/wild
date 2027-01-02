//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --wasm-passive-segments --wasm-passive-no-memory --wasm-manifest
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#NoSection:Memory
//#NoSection:Import
//#NoSection:Start
//#ExpectSection:Data
//#ExpectSection:wasm-bios.manifest
//#Contains:WBMF
//#ExpectDataSegmentCount:1
//#ExpectPassiveDataSegmentCount:1
//#ExpectPassiveDataSegment:0=0x0700000000100000

__attribute__((section(".data.foo"))) int foo = 7;
__attribute__((section(".data.ptr"))) int *ptr = &foo;
__attribute__((section(".bss"))) char bss[16];
