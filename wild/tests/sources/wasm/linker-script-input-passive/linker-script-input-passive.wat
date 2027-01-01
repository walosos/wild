;;#LinkerScript:script.ld
;;#Arch:wasm32
;;#ReferenceLinkers:
;;#DiffEnabled:false
;;#ExpectError:Wasm input passive data segment.*not supported with linker scripts

(module
  (memory (export "memory") 1)
  (data "\2A\00\00\00")
  (func (export "_start")
    i32.const 0
    i32.const 0
    i32.const 4
    memory.init 0
  )
)
