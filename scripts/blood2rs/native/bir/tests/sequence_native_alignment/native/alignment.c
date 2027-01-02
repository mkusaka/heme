#include <stddef.h>
#include <stdint.h>

uint8_t probe_aligned_slice(const void *items, uint64_t count, uint64_t expected) {
    return items != NULL && ((uintptr_t)items & 127U) == 0 && count == expected;
}
