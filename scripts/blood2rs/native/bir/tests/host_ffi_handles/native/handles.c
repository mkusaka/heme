#include <stdint.h>

typedef int32_t (*Callback)(int32_t);

const uint64_t native_static_word = 23;
int32_t native_plus_one(int32_t x) { return x + 1; }
Callback native_handle_echo(Callback f) { return f; }
Callback native_handle_null(void) { return 0; }
int32_t native_handle_invoke(Callback f, int32_t n) { return f ? f(n) : 19; }
uint64_t native_handle_data(const uint64_t *word) {
    return word == &native_static_word ? *word : 0;
}
