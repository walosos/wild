//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry
//#ReferenceLinkers:
//#DiffEnabled:false
//#ExpectError:Wasm data segment.*\.data\.orphan.*not placed

__attribute__((section(".data.orphan"))) int orphan = 1;

__attribute__((export_name("get_orphan"))) int get_orphan(void) {
  return orphan;
}
