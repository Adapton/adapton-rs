#!/bin/bash
# From a clean, disposable matthewhammer/ceal cc67ef1 checkout, with
# OCaml 4.05.0 (including Unix/Str), GNU make and GCC 14 on PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
test "$(git rev-parse HEAD)" = cc67ef1ad336649b2362c39faaccdd08ba59d728
(
  cd cil
  sed -i 's/binaryExists ocamlopt; then/true; then/' configure
  sed -i 's/(Obj.magic format : string)/(string_of_format format)/' ocamlutil/pretty.ml
  sed -i 's/Stats.reset Stats.HardwareIfAvail;/Stats.reset Stats.Disabled;/' src/main.ml
  ./configure
  mkdir -p obj/x86_LINUX
  gcc -std=gnu89 -I"$(ocamlc -where)" -c ocamlutil/perfcount.c -o obj/x86_LINUX/perfcount.o
  # Older CIL passes -lstr even when OCaml has renamed the archive.
  ln -sf "$(ocamlc -where)/libcamlstr.a" obj/x86_LINUX/libstr.a
  LIBRARY_PATH="$PWD/obj/x86_LINUX:${LIBRARY_PATH:-}" make cilly NATIVECAML=
)
bash "$here/runtime44.sh"
mkdir -p pilot
cp "$here/host.c" pilot/
bash "$here/pilot.sh"
