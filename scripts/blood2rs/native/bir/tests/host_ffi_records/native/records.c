#include <stdint.h>
#include <stdlib.h>

typedef struct { float x, y; } Pair;
typedef struct { uint64_t x, y, z; } Wide;
extern Wide native_blood_record(Pair p, Wide w);

Wide native_roundtrip(Pair p, Wide w) {
    return native_blood_record(p, w);
}

typedef struct { uint8_t valid, byte; } ReadOnly;
extern uint64_t native_blood_readonly(const ReadOnly *left, const ReadOnly *right);

uint64_t native_call_readonly(void) {
    const char *mode = getenv("BIR_RECORD_MODE");
    ReadOnly record = { mode && mode[0] == 'i' ? 2 : 1, 23 };
    return native_blood_readonly(&record, mode && mode[0] == 'n' ? 0 : &record);
}
