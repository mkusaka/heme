#import <Foundation/Foundation.h>
#include <stdint.h>

int32_t native_objective_offset(int32_t offset) {
    @autoreleasepool {
        NSNumber *boxed = [NSNumber numberWithInt:offset];
        return [boxed intValue];
    }
}
