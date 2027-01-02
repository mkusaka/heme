#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

typedef struct { float x, y; } Pair;
typedef struct { uint64_t x, y, z; } Wide;
extern Wide native_blood_record(Pair p, Wide w);

Wide native_roundtrip(Pair p, Wide w) {
    return native_blood_record(p, w);
}

/* SysV x86-64 gives this record separate SSE and integer ABI classes. */
typedef struct { double value; uint64_t word; } Mixed;
extern Mixed native_blood_mixed(Mixed input);

Mixed native_roundtrip_mixed(Mixed input) {
    Mixed result = native_blood_mixed(input);
    result.value -= 0.5;
    result.word ^= 6;
    return result;
}

typedef struct { uint8_t valid, byte; } ReadOnly;
extern uint64_t native_blood_readonly(const ReadOnly *left, const ReadOnly *right);

uint64_t native_call_readonly(void) {
    const char *mode = getenv("BIR_RECORD_MODE");
    ReadOnly record = { mode && mode[0] == 'i' ? 2 : 1, 23 };
    return native_blood_readonly(&record, mode && mode[0] == 'n' ? 0 : &record);
}

extern uint64_t native_blood_slice(uint8_t first, const uint8_t *flags, size_t len, uint8_t last);

uint64_t native_call_slice(void) {
    const char *mode = getenv("BIR_RECORD_MODE");
    uint8_t flags[] = { 1, mode && mode[0] == 'b' ? 2 : 0, 1 };
    if (mode && mode[0] == 'c') return native_blood_slice(7, 0, 1, 19);
    if (mode && mode[0] == 'o') return native_blood_slice(7, flags, SIZE_MAX, 19);
    if (native_blood_slice(7, 0, 0, 19) != 19) return 0;
    return native_blood_slice(7, flags, sizeof flags, 19);
}
