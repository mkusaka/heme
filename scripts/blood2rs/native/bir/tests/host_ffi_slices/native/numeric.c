#include "native_offset.h"
#include <stddef.h>
#include <stdint.h>

int32_t native_numeric(int8_t a, uint16_t b, double c) {
    return OFFSET + a + b + (int32_t)(c * 2.0);
}

uint64_t native_slice(const uint8_t *a, size_t na, uint16_t *b, size_t nb, const uint8_t *check, uint32_t mark) {
    if (na != 3 || nb != 2 || a[0] != 'a' || a[1] != 0 || a[2] != 'z' || b[0] != 3) return 0;
    if (check != a + 2 || mark != 47) return 0;
    b[1] = 47;
    return nb;
}

uint64_t native_bool_sink(_Bool *output, size_t n, uint8_t invalid) {
    if (n == 2) {
        if (invalid) ((unsigned char *)output)[1] = 2;
        else output[1] = 1;
    }
    return n;
}

typedef struct { uint8_t one; uint64_t two; } Padded;
uint64_t native_padded_slice(Padded *output, size_t n) {
    if (n == 2) output[1].two = 47;
    return n;
}
