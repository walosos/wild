//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry --no-stack-first -z stack-size=0x20000 --initial-memory=0x20000 --export=__stack_pointer
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#ExpectSym:__stack_pointer address=0

int data = 5;

__attribute__((export_name("get_data"))) int get_data(void) {
  return data;
}
