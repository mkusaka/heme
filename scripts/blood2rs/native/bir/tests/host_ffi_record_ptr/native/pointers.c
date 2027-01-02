#include <stddef.h>
#include <stdint.h>

typedef struct { uint32_t a, b; } Pair;
typedef struct { _Bool on[2]; uint8_t kind, word; } Flag;

uint64_t native_pair(Pair *out, const Pair *in, const Pair *maybe) {
    out->a += in->a;
    out->b += maybe ? maybe->b : in->b;
    return (uint64_t)out->a + out->b;
}

long native_word(long n, size_t count, long *out) {
    if (count != 17) return -200;
    *out += n;
    return *out - 13;
}

uint64_t native_flag(Flag *flag, uint8_t invalid) {
    if (invalid == 1) ((unsigned char *)flag->on)[1] = 2;
    else flag->on[1] = 1;
    flag->kind = invalid == 2 ? 2 : 1;
    flag->word = 47;
    return flag->word;
}
