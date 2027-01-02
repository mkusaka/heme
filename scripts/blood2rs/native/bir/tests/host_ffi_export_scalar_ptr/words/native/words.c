#include <stdint.h>
#include <stdlib.h>

extern uint32_t probe_borrow_words(uint32_t *, uint32_t *, _Bool *);

uint32_t probe_drive_words(void) {
    uint32_t first = 17;
    uint32_t second = 29;
    _Bool flag = 1;
    const char *mode = getenv("PROBE_WORDS_MODE");
    if (mode && mode[0] == 'n') return probe_borrow_words(NULL, &second, &flag);
    if (mode && mode[0] == 'a') return probe_borrow_words(&first, &first, &flag);
    uint32_t rc = probe_borrow_words(&first, &second, &flag);
    return rc == 47 && first == 24 && second == 40 && !flag ? 47 : 4;
}
