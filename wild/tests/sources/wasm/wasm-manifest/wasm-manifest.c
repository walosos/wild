//#LinkerScript:script.ld
//#Arch:wasm64
//#LinkArgs:--no-entry --export=foo --wasm-manifest
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#ExpectSection:wasm-bios.manifest
//#Contains:WBMF
//#ExpectSym:foo address=4160

__attribute__((section(".data.foo"))) int foo = 7;
__attribute__((section(".bss"))) int bss[4];
