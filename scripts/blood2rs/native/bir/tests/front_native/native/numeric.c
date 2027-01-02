#include <stdint.h>

extern int32_t front_support_delta(void);

#ifdef __APPLE__
extern int32_t front_native_box(int32_t value);
#endif

int32_t front_native_value(int32_t value) {
    int32_t sum = FRONT_NATIVE_BASE + value + front_support_delta();
#ifdef __APPLE__
    return front_native_box(sum);
#else
    return sum;
#endif
}
