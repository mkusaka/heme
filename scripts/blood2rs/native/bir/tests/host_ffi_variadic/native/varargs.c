#include <stdarg.h>
#include <stdint.h>

uint64_t check_variadic(uint64_t tag, ...) {
    va_list args;
    va_start(args, tag);
    const int a = va_arg(args, int);
    const double b = va_arg(args, double);
    const uint64_t c = va_arg(args, uint64_t);
    const double d = va_arg(args, double);
    const char *e = va_arg(args, const char *);
    va_end(args);
    if (tag != 733 || a != -751 || b != 2.5 || c != UINT64_C(0xf123456789abcdef) || d != -37.25) return 2;
    if (e == 0 || e[1] != '\0') return 3;
    if (e[0] == 'x') return 47;
    if (e[0] == 'w') return 46;
    return 5;
}
