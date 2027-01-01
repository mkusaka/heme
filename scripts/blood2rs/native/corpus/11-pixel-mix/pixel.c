#include <stdint.h>

uint32_t corpus_blend_u8(uint32_t a, uint32_t b, uint32_t weight) {
    if (weight > 255) weight = 255;
    if (a > 255) a = 255;
    if (b > 255) b = 255;
    return (a * (255 - weight) + b * weight + 127) / 255;
}
