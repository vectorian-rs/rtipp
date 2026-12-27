#import <AppKit/AppKit.h>
#ifdef METAL
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>

static void clearWindow(NSWindow *window, int limit) {
    NSView *view = window.contentView;
    CAMetalLayer *layer = [CAMetalLayer layer];
    layer.device = MTLCreateSystemDefaultDevice();
    layer.maximumDrawableCount = limit;
    layer.pixelFormat = MTLPixelFormatBGRA8Unorm;
    layer.contentsScale = window.backingScaleFactor;
    layer.drawableSize = [view convertRectToBacking:view.bounds].size;
    view.layer = layer;
    view.wantsLayer = YES;
    id<MTLCommandQueue> queue = [layer.device newCommandQueue];
    __block int frames = 0;
    [NSTimer scheduledTimerWithTimeInterval:0.1 repeats:YES block:^(NSTimer *timer) {
        id<CAMetalDrawable> drawable = [layer nextDrawable];
        if (!drawable) return;
        MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
        pass.colorAttachments[0].texture = drawable.texture;
        pass.colorAttachments[0].loadAction = MTLLoadActionClear;
        pass.colorAttachments[0].storeAction = MTLStoreActionStore;
        pass.colorAttachments[0].clearColor = MTLClearColorMake(0.1, 0.12, 0.14, 1);
        id<MTLCommandBuffer> buffer = [queue commandBuffer];
        [[buffer renderCommandEncoderWithDescriptor:pass] endEncoding];
        [buffer presentDrawable:drawable];
        [buffer commit];
        if (++frames == 4) {
            [timer invalidate];
            printf("%lu x %lu, %lu max drawables\n", (unsigned long)drawable.texture.width,
                   (unsigned long)drawable.texture.height, (unsigned long)layer.maximumDrawableCount);
            fflush(stdout);
        }
    }];
}
#endif

int main(int argc, char **argv) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        [app finishLaunching];
        NSWindowStyleMask style = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
            NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable | NSWindowStyleMaskFullSizeContentView;
        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 1160, 740)
            styleMask:style backing:NSBackingStoreBuffered defer:NO];
        window.title = @"rtipp blank control";
        window.titlebarAppearsTransparent = YES;
        [window center];
#ifdef METAL
        clearWindow(window, atoi(argv[1]));
#endif
        [window makeKeyAndOrderFront:nil];
        [app run];
    }
}
