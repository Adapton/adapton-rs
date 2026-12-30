// Immutable payloads live for one process. A CEAL scalar holds a handle.
// The LP64 driver only changes the first chunk, never an interior element.
#include <stdbool.h>
#include <stdint.h>
_Static_assert(sizeof(long) == sizeof(void *), "requires LP64");
extern bool boundary(uint64_t, uint64_t);
typedef struct { long size, data[]; } Chunk;
static Chunk *allocate_chunk(long n) {
    Chunk *p = malloc(sizeof(Chunk) + n*sizeof(long));
    if (!p) abort();
    p->size = n;
    return p;
}
static uint64_t prefix;
static long k, head_id, next_id, copies, cuts;
static Chunk **initial;
static long prepare(long n) {
    const char *s = getenv("SYMBOL44");
    prefix = s ? strtoull(s, NULL, 10) << 32 : 0;
    initial = calloc(n, sizeof(*initial));
    if (!initial) abort();
    head_id = 1;
    next_id = n;
    long count = 0;
    for (long i = 0; i < n;) {
        long j = i+1;
        while (j < n && !boundary(prefix | (j+1), k)) ++j;
        Chunk *p = allocate_chunk(j-i);
        for (long a = i; a < j; ++a) p->data[a-i] = input[a];
        initial[count++] = p;
        i = j;
    }
    return count;
}
long __wrap_random_long(void) { return (long)initial[pos++]; }
long new_leaf(void) { return boundary(prefix | head_id, k); }
long push_chunk(long old) {
    Chunk *p = (Chunk *)old;
    long n = p ? p->size : 0;
    Chunk *q = allocate_chunk(n+1);
    q->data[0] = 99999;
    for (long i = 0; i < n; ++i) q->data[i+1] = p->data[i];
    head_id = ++next_id;
    copies += n;
    cuts += !p;
    return (long)q;
}
long width(long h) { return ((Chunk *)h)->size; }
long select_chunk(long h) {
    Chunk *p = (Chunk *)h, *q = allocate_chunk(p->size);
    q->size = 0;
    for (long i = 0; i < p->size; ++i)
        if (p->data[i] > 20) q->data[q->size++] = p->data[i];
    return q->size ? (long)q : 0;
}
long sum_chunk(long h) {
    Chunk *p = (Chunk *)h;
    long s = 0;
    for (long i = 0; i < p->size; ++i) s += p->data[i];
    return s;
}
void emit(long);
void emit_chunk(long h) {
    Chunk *p = (Chunk *)h;
    for (long i = 0; i < p->size; ++i) emit(p->data[i]);
}
