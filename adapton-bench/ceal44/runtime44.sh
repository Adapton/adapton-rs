set -eu
cd src/lib
# Build a static archive instead of relying on GCC's obsolete -combine.
sed '/^CEAL_FLAGS += -DCEAL_\(DEBUG\|BASEMM_STATS\|ANALYTIC_STATS\)/d' Makefile >Makefile.pilot
make -f Makefile.pilot -B CFLAGS="-O2 -std=gnu99 -fcommon -Wno-incompatible-pointer-types" ../../bin/lib/libceal.h ../../bin/lib/libceal.a
