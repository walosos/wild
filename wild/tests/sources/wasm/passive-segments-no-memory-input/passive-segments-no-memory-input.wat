;;#LinkerScript:script.ld
;;#Arch:wasm32
;;#LinkArgs:--no-entry --wasm-passive-segments --wasm-passive-no-memory
;;#ReferenceLinkers:
;;#DiffEnabled:false
;;#RunEnabled:false
;;#ExpectError:incompatible with input memory declaration

(module
  (memory 1)
  (func (export "_start") (result i32)
    i32.const 0
    i32.load)
)
