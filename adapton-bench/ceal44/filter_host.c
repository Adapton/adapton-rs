// Report 044. Link with the CEAL-generated main, which initializes the runtime.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
extern void cealtesthook_input_generate(long), cealtesthook_run_core(void),
    cealtesthook_input_iter_begin(void), cealtesthook_input_iter_change(void),
    cealtesthook_input_iter_next(void), ceal_propagate(void);
extern long answer(void);

static long *input;
static long pos;
long __wrap_random_long(void) { return input[pos++]; }
static long now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000000L + t.tv_nsec;
}
extern void check_all(void);
static long remaining, index44, size44;
void emit(long x) {
    if (remaining) {
        --remaining;
        if (x != 99999) abort();
    } else {
        while (index44 < size44 && input[index44] <= 20) ++index44;
        if (index44 == size44 || input[index44++] != x) abort();
    }
}
static void verify(long n, long i) {
    remaining = i;
    index44 = 0;
    size44 = n;
    check_all();
    while (index44 < n && input[index44] <= 20) ++index44;
    if (remaining || index44 != n) abort();
}
int cealtestperf_main(int argc, char **argv) {
    if (argc != 3 && argc != 4) return 1;
    long n = atol(argv[1]), ns[129], v[129], sum = 0;
    unsigned seed = atoi(argv[2]);
    input = calloc(n, sizeof(long));
    if (!input) return 2;
    for (long j = 0; j < n; ++j) {
        seed = 1664525u * seed + 1013904223u;
        input[j] = seed % 1000;
        sum += input[j] > 20;
    }
    long t = now();
    cealtesthook_input_generate(n);
    cealtesthook_run_core();
    v[0] = answer();
    ns[0] = now() - t;
    if (argc == 4) verify(n, 0);
    if (pos != n) return 3;
    cealtesthook_input_iter_begin();
    for (int i = 1; i <= 16; ++i) {
        t = now();
        cealtesthook_input_iter_change();
        ceal_propagate();
        v[i] = answer();
        ns[i] = now() - t;
        if (argc == 4) verify(n, i);
        cealtesthook_input_iter_next();
    }
    for (int i = 0; i <= 16; ++i) {
        if (v[i] != sum + i) return 4;
        printf("%d,%ld,%ld\n", i, ns[i], v[i]);
    }
    free(input);
    return 0;
}
