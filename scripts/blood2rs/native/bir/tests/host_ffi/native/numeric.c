#include "native_offset.h"
#include <stdint.h>

int32_t native_numeric(int8_t a, uint16_t b, double c) {
    return OFFSET + a + b + (int32_t)(c * 2.0);
}
