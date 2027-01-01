//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry
//#ReferenceLinkers:
//#DiffEnabled:false
//#ExpectError:undefined symbol: __global_base
//#ExpectError:undefined symbol: __data_end
//#ExpectError:undefined symbol: __heap_base

extern char __global_base[];
extern char __data_end[];
extern char __heap_base[];

__attribute__((export_name("get_global_base"))) unsigned long get_global_base(void) {
  return (unsigned long)&__global_base;
}

__attribute__((export_name("get_data_end"))) unsigned long get_data_end(void) {
  return (unsigned long)&__data_end;
}

__attribute__((export_name("get_heap_base"))) unsigned long get_heap_base(void) {
  return (unsigned long)&__heap_base;
}
