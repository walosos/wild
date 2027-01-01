//#AbstractConfig:base
//#LinkerScript:script.ld
//#Arch:wasm32
//#LinkArgs:--no-entry
//#ReferenceLinkers:
//#DiffEnabled:false
//#RunEnabled:false
//#Contains:WILD_KEEP_MARKER_91c2
//#DoesNotContain:WILD_DISCARD_MARKER_7f3a

//#Config:default-gc:base

//#Config:no-gc-sections:base
//#LinkArgs:--no-gc-sections

__attribute__((section(".data.keep"), used))
const char keep_marker[] = "WILD_KEEP_MARKER_91c2";

__attribute__((section(".data.drop"), used))
const char drop_marker[] = "WILD_DISCARD_MARKER_7f3a";

__attribute__((section(".data.sb"))) int sb_marker = 2;
__attribute__((section(".data.sa"))) int sa_marker = 1;

__attribute__((export_name("sorted_sum"))) int sorted_sum(void) {
  return sa_marker + sb_marker;
}
