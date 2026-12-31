// The Finder's space bar on a Markdown file: the page crates/quicklook makes, given to Quick Look as data.
#import <Foundation/Foundation.h>
#import <QuickLookUI/QuickLookUI.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

extern uint8_t *quiet_preview(const char *path, size_t *len);
extern void quiet_preview_free(uint8_t *p, size_t len);

@interface QuietPreview : QLPreviewProvider <QLPreviewingController>
@end

@implementation QuietPreview
- (void)providePreviewForFileRequest:(QLFilePreviewRequest *)request completionHandler:(void (^)(QLPreviewReply *, NSError *))done {
    NSURL *url = request.fileURL;
    QLPreviewReply *reply = [[QLPreviewReply alloc] initWithDataOfContentType:UTTypeHTML contentSize:CGSizeMake(820, 900)
        dataCreationBlock:^NSData *(QLPreviewReply *r, NSError **error) {
            size_t len = 0;
            uint8_t *p = quiet_preview(url.fileSystemRepresentation, &len);
            if (!p) { if (error) *error = [NSError errorWithDomain:NSCocoaErrorDomain code:NSFileReadUnknownError userInfo:nil]; return nil; }
            NSData *d = [NSData dataWithBytes:p length:len];
            quiet_preview_free(p, len);
            r.stringEncoding = NSUTF8StringEncoding;
            return d;
        }];
    done(reply, nil);
}
@end
