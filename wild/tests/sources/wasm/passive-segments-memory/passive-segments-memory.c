//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --wasm-passive-segments --import-memory
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#ExpectMemoryImport:env/memory initial=4
//#NoSection:Memory
//#NoSection:Start
//#ExpectSection:Data
//#ExpectDataSegmentCount:1
//#ExpectPassiveDataSegmentCount:1

__attribute__((section(".data.foo"))) int foo = 7;
