//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --wasm-passive-segments --wasm-passive-no-memory --wasm-manifest
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#NoSection:Data
//#NoSection:Memory
//#NoSection:Start
//#ExpectSection:wasm-bios.manifest
//#ExpectDataSegmentCount:0
//#ExpectPassiveDataSegmentCount:0

__attribute__((section(".bss"))) char bss[16];
