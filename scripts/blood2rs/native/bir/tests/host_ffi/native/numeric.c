#include "native_offset.h"
#include <stdbool.h>
#include <stdint.h>

extern int32_t native_blood_adjust(bool enabled, int32_t amount);

#ifdef __APPLE__
extern int32_t native_objective_offset(int32_t offset);
#endif

int32_t native_numeric(int8_t a, uint16_t b, double c) {
#ifdef __APPLE__
    int32_t base = native_objective_offset(OFFSET);
#else
    int32_t base = OFFSET;
#endif
    return native_blood_adjust(true, base + a + b + (int32_t)(c * 2.0));
}

int32_t native_measure(int32_t *count, int32_t delta) {
    *count += delta;
    return *count + 40;
}

#ifdef __linux__
int32_t native_linux_numeric(void) {
    return native_numeric(-3, 11, 6.5);
}
#endif
