#include <stdint.h>

typedef struct { float x, y; } Pair;
typedef struct { uint64_t x, y, z; } Wide;
extern Wide native_blood_record(Pair p, Wide w);

Wide native_roundtrip(Pair p, Wide w) {
    return native_blood_record(p, w);
}
