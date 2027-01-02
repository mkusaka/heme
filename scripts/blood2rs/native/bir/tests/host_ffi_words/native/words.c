#include <stdint.h>

extern uint8_t native_blood_tag(uint8_t tag);
uint8_t native_tag(uint8_t code, uint8_t *out, uint8_t mode) {
    *out = mode == 2 ? 13 : code;
    if (mode == 1) return 13;
    return native_blood_tag(mode == 3 ? 13 : code);
}

const uint64_t native_first = 17;
static const uint64_t native_second = 47;
void native_set(const uint64_t **out, uint8_t mode) {
    *out = mode == 4 ? 0 : &native_second;
}
void native_set_opt(const uint64_t **out, uint8_t mode) {
    *out = mode == 0 ? &native_second : 0;
}
uint64_t native_read_word(const uint64_t *p) { return *p; }
