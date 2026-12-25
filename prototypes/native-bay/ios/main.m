#import <Foundation/Foundation.h>
#include <stdlib.h>

// Winit starts UIApplication on the main thread and owns the app delegate.
extern void tetrilaunch_main(void);

int main(void) {
    @autoreleasepool {
        NSURL *root = [[NSFileManager defaultManager]
            URLForDirectory:NSApplicationSupportDirectory
            inDomain:NSUserDomainMask appropriateForURL:nil create:YES error:nil];
        if (!root || setenv("XDG_DATA_HOME", root.fileSystemRepresentation, 1) != 0) {
            NSLog(@"Unable to open the application support directory");
            return EXIT_FAILURE;
        }
        tetrilaunch_main();
    }
    return EXIT_SUCCESS;
}
