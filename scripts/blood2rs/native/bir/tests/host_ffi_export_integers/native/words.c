#include <stddef.h>
#include <stdint.h>

extern long native_blood_long(long word, size_t size);
extern size_t native_blood_size(size_t word);

uint8_t native_integer_roundtrip(void) {
    return native_blood_long(-7, SIZE_MAX) == -47 &&
           native_blood_size(SIZE_MAX) == SIZE_MAX - 1 ? 47 : 1;
}
