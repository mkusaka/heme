#include <stdint.h>

#ifdef __APPLE__
extern int32_t front_native_box(int32_t value);
#endif

int32_t front_native_value(int32_t value) {
    int32_t sum = FRONT_NATIVE_BASE + value;
#ifdef __APPLE__
    return front_native_box(sum);
#else
    return sum;
#endif
}
