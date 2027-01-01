//#LinkerScript:script.ld
//#Arch:wasm64
//#LinkArgs:--no-entry --export=foo
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#ExpectSym:foo address=4160

__attribute__((section(".data.foo"))) int foo = 7;
