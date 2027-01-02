#include <stdint.h>
#include <stdlib.h>

extern uint8_t probe_advance(uint8_t *, _Bool *);

uint8_t probe_drive_enum(void) {
    uint8_t phase = getenv("PROBE_INVALID_TAG") ? 250 : 1;
    _Bool enabled = 1;
    uint8_t rc = probe_advance(&phase, &enabled);
    return rc == 47 && phase == 2 && !enabled ? 47 : 3;
}
