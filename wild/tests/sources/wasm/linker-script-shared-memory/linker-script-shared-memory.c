//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --shared-memory
//#ReferenceLinkers:
//#DiffEnabled:false
//#ExpectError:--shared-memory is not supported with Wasm linker scripts

int value = 1;
