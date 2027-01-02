#include <stdint.h>
#include <stdlib.h>

extern const uint64_t *native_blood_handle(const uint64_t *p, uint8_t zero);
extern const uint64_t *native_blood_optional_handle(const uint64_t *p, uint8_t zero);

uint8_t native_handle_roundtrip(void) {
    static const uint64_t word = 47;
    const char *mode = getenv("BIR_HANDLE_MODE");
    if (mode && mode[0] == 'p') return native_blood_handle(0, 0) == 0;
    if (mode && mode[0] == 'r') return native_blood_handle(&word, 1) == 0;
    if (mode && mode[0] == 's') return native_blood_optional_handle(&word, 1) == 0;
    return native_blood_handle(&word, 0) == &word &&
           native_blood_optional_handle(&word, 0) == &word &&
           native_blood_optional_handle(0, 0) == 0 ? 47 : 1;
}
