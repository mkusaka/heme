#include <stdint.h>

typedef struct { uint8_t prefix; uint64_t payload; } Padded;
extern uint64_t native_blood_padded(Padded p);

uint8_t native_padded_roundtrip(void) {
    return native_blood_padded((Padded){ 21, 26 }) == 47 ? 47 : 1;
}
