#import <Foundation/Foundation.h>
#include <stdint.h>

int32_t front_native_box(int32_t value) {
    @autoreleasepool {
        NSNumber *number = [NSNumber numberWithInt:value];
        return [number intValue];
    }
}
