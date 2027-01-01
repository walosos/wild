//#LinkerScript:script.ld
//#Arch:wasm32
//#CompArgs:-matomics
//#ReferenceLinkers:
//#DiffEnabled:false
//#ExpectError:Wasm TLS data segment.*not supported with linker scripts

_Thread_local int tls_var = 1;

void _start(void) {
  if (tls_var != 1) {
    __builtin_trap();
  }
}
