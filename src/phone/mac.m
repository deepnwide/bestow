#import <AppKit/AppKit.h>
#import <Security/Security.h>
#import <CoreImage/CoreImage.h>

// The standalone CLI uses the macOS file-based Keychain (TN3137).
// Suppress its UI in this process only. Never unlock a keychain or rewrite
// the ACL. Verify the policy on every thread before accessing an item.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static bool nonInteractiveKeychain(void) {
    Boolean enabled = true;
    return SecKeychainSetUserInteractionAllowed(false) == errSecSuccess &&
           SecKeychainGetUserInteractionAllowed(&enabled) == errSecSuccess && !enabled;
}
#pragma clang diagnostic pop

// Only public peer metadata leaves Keychain. Keys are addressed by a fresh
// pairing-specific tag so two pairing attempts cannot overwrite one another.
static NSDictionary *keyQuery(const char *pid) {
    NSString *tag=[@"com.simhong.bestow.cli.sign." stringByAppendingString:@(pid)];
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassKey,
             (__bridge id)kSecAttrKeyClass:(__bridge id)kSecAttrKeyClassPrivate,
             (__bridge id)kSecAttrKeyType:(__bridge id)kSecAttrKeyTypeECSECPrimeRandom,
             (__bridge id)kSecAttrApplicationTag:[tag dataUsingEncoding:NSUTF8StringEncoding]};
}
static NSDictionary *peerQuery(void) {
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
             (__bridge id)kSecAttrService:@"com.simhong.bestow.cli.relay.v1",
             (__bridge id)kSecAttrAccount:@"paired-phone"};
}
static int copyOut(NSData *data, unsigned char *out, size_t cap) {
    if (!data || !data.length || data.length>cap) return -1;
    memcpy(out,data.bytes,data.length);
    return (int)data.length;
}

SecKeyRef bw_create(const char *pid,unsigned char *out,size_t cap) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return NULL;
        NSDictionary *key=keyQuery(pid);
        NSDictionary *attrs=@{
            (__bridge id)kSecAttrKeyType:(__bridge id)kSecAttrKeyTypeECSECPrimeRandom,
            (__bridge id)kSecAttrKeySizeInBits:@256,
            (__bridge id)kSecPrivateKeyAttrs:@{
                (__bridge id)kSecAttrApplicationTag:key[(__bridge id)kSecAttrApplicationTag],
                (__bridge id)kSecAttrLabel:@"bestow",
                (__bridge id)kSecAttrIsPermanent:@YES,
                (__bridge id)kSecAttrIsExtractable:@NO,
                (__bridge id)kSecAttrCanSign:@YES
            }};
        SecKeyRef sk=SecKeyCreateRandomKey((__bridge CFDictionaryRef)attrs,NULL);
        if(!sk) return NULL;
        SecKeyRef pk=SecKeyCopyPublicKey(sk);
        NSData *data=pk ? CFBridgingRelease(SecKeyCopyExternalRepresentation(pk,NULL)) : nil;
        if(pk) CFRelease(pk);
        if(copyOut(data,out,cap)!=65) {
            SecItemDelete((__bridge CFDictionaryRef)key);
            CFRelease(sk);
            return NULL;
        }
        return sk;
    }
}

SecKeyRef bw_acquire(const char *pid) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return NULL;
        NSMutableDictionary *q=[keyQuery(pid) mutableCopy];
        q[(__bridge id)kSecReturnRef]=@YES;
        CFTypeRef ref=NULL;
        if(SecItemCopyMatching((__bridge CFDictionaryRef)q,&ref)!=errSecSuccess) return NULL;
        return (SecKeyRef)ref;
    }
}

void bw_release(SecKeyRef ref) { CFRelease(ref); }

int bw_sign(SecKeyRef ref,const unsigned char *input,size_t n,unsigned char *out,size_t cap) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return -1;
        NSData *data=[NSData dataWithBytes:input length:n];
        NSData *sig=CFBridgingRelease(SecKeyCreateSignature((SecKeyRef)ref,
            kSecKeyAlgorithmECDSASignatureMessageX962SHA256,(__bridge CFDataRef)data,NULL));
        return copyOut(sig,out,cap);
    }
}

int bw_load(unsigned char *out,size_t cap) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return -1;
        NSMutableDictionary *q=[peerQuery() mutableCopy];
        q[(__bridge id)kSecReturnData]=@YES;
        CFTypeRef data=NULL;
        OSStatus status=SecItemCopyMatching((__bridge CFDictionaryRef)q,&data);
        if(status==errSecItemNotFound) return 0;
        if(status!=errSecSuccess) return -1;
        return copyOut(CFBridgingRelease(data),out,cap);
    }
}

int bw_save(const unsigned char *data,size_t n) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return 0;
        NSMutableDictionary *q=[peerQuery() mutableCopy];
        q[(__bridge id)kSecValueData]=[NSData dataWithBytes:data length:n];
        NSDictionary *changes=@{(__bridge id)kSecValueData:q[(__bridge id)kSecValueData]};
        OSStatus status=SecItemUpdate((__bridge CFDictionaryRef)peerQuery(),(__bridge CFDictionaryRef)changes);
        if(status==errSecItemNotFound) status=SecItemAdd((__bridge CFDictionaryRef)q,NULL);
        return status==errSecSuccess;
    }
}

int bw_delete(const char *pid,int peer) {
    @autoreleasepool {
        if (!nonInteractiveKeychain()) return 0;
        OSStatus s=SecItemDelete((__bridge CFDictionaryRef)keyQuery(pid));
        if(s!=errSecSuccess && s!=errSecItemNotFound) return 0;
        if(!peer) return 1;
        s=SecItemDelete((__bridge CFDictionaryRef)peerQuery());
        return s==errSecSuccess || s==errSecItemNotFound;
    }
}

// QR bytes and confirmation digits stay in process, never in arguments,
// temporary files, the clipboard or terminal output.
extern int bw_scan_ready(void);
// The private QR and the comparison code share one panel layout. No Return
// shortcut is bound to an approval, even when the panel has keyboard focus.
@interface BWPairPanel : NSPanel
@end
@implementation BWPairPanel
- (void)cancelOperation:(id)sender { [NSApp stopModalWithCode:NSModalResponseCancel]; [self orderOut:nil]; }
- (void)performClose:(id)sender { [self cancelOperation:sender]; }
- (void)confirmPair:(id)sender { [NSApp stopModalWithCode:NSModalResponseOK]; }
@end

static NSTextField *pairLabel(NSString *text, CGFloat size, NSFontWeight weight) {
    NSTextField *field=[NSTextField wrappingLabelWithString:text];
    field.alignment=NSTextAlignmentCenter;
    field.font=[NSFont systemFontOfSize:size weight:weight];
    field.preferredMaxLayoutWidth=376;
    field.selectable=NO;
    return field;
}

static NSImageView *pairImage(const unsigned char *qr, size_t n) {
    CIFilter *filter=[CIFilter filterWithName:@"CIQRCodeGenerator"];
    [filter setValue:[NSData dataWithBytes:qr length:n] forKey:@"inputMessage"];
    [filter setValue:@"M" forKey:@"inputCorrectionLevel"];
    CIImage *image=filter.outputImage;
    if(!image || image.extent.size.width<=0) return nil;
    // Render whole modules and keep a white quiet zone on all four sides.
    CGFloat scale=floor(336/(image.extent.size.width+8));
    if(scale<1) return nil;
    image=[image imageByApplyingTransform:CGAffineTransformMakeScale(scale,scale)];
    CGImageRef cg=[[CIContext contextWithOptions:nil] createCGImage:image fromRect:image.extent];
    if(!cg) return nil;
    NSSize size=NSMakeSize(CGImageGetWidth(cg),CGImageGetHeight(cg));
    NSImageView *view=[[NSImageView alloc] init];
    view.wantsLayer=YES;
    view.layer.backgroundColor=NSColor.whiteColor.CGColor;
    view.layer.cornerRadius=14;
    view.imageScaling=NSImageScaleNone;
    view.image=[[NSImage alloc] initWithCGImage:cg size:size];
    CGImageRelease(cg);
    [view.widthAnchor constraintEqualToConstant:336].active=YES;
    [view.heightAnchor constraintEqualToConstant:336].active=YES;
    return view;
}

static int pairPanel(NSString *title, NSString *body, NSString *cancel, NSString *ok,
                     const unsigned char *qr, size_t n, unsigned int timeout) {
    BWPairPanel *panel=[[BWPairPanel alloc] initWithContentRect:NSMakeRect(0,0,432,360)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
        backing:NSBackingStoreBuffered defer:NO];
    panel.title=@"bestow";
    panel.releasedWhenClosed=NO;
    panel.restorable=NO;
    panel.hidesOnDeactivate=NO;
    panel.excludedFromWindowsMenu=YES;
    NSArray<NSString *> *parts=[body componentsSeparatedByString:@"\n\n"];
    NSStackView *stack=[NSStackView stackViewWithViews:@[]];
    stack.orientation=NSUserInterfaceLayoutOrientationVertical;
    stack.alignment=NSLayoutAttributeCenterX;
    stack.spacing=14;
    stack.edgeInsets=NSEdgeInsetsMake(22,28,20,28);
    [stack addArrangedSubview:pairLabel(title,21,NSFontWeightSemibold)];
    NSTextField *hint=pairLabel(parts.firstObject,14,NSFontWeightRegular);
    hint.textColor=NSColor.secondaryLabelColor;
    [hint.widthAnchor constraintEqualToConstant:376].active=YES;
    [stack addArrangedSubview:hint];
    if(n) {
        NSImageView *image=pairImage(qr,n);
        if(!image) return 0;
        [stack addArrangedSubview:image];
    } else if(parts.count>1) {
        if(parts.count!=2 || parts.lastObject.length!=6) return 0;
        NSString *digits=parts.lastObject;
        NSString *code=[NSString stringWithFormat:@"%@  %@",[digits substringToIndex:3],[digits substringFromIndex:3]];
        NSTextField *number=pairLabel(code,40,NSFontWeightSemibold);
        number.font=[NSFont monospacedDigitSystemFontOfSize:40 weight:NSFontWeightSemibold];
        [stack addArrangedSubview:number];
    }
    NSString *initial=[NSString stringWithFormat:@"%02u:%02u",timeout/60,timeout%60];
    NSTextField *clock=pairLabel(initial,14,NSFontWeightMedium);
    clock.font=[NSFont monospacedDigitSystemFontOfSize:14 weight:NSFontWeightMedium];
    clock.textColor=NSColor.secondaryLabelColor;
    NSButton *dismiss=[NSButton buttonWithTitle:cancel target:panel action:@selector(cancelOperation:)];
    dismiss.keyEquivalent=@"\033";
    NSStackView *footer=[NSStackView stackViewWithViews:@[clock,[[NSView alloc] init],dismiss]];
    footer.spacing=10;
    if(!n) {
        NSButton *confirm=[NSButton buttonWithTitle:ok target:panel action:@selector(confirmPair:)];
        confirm.keyEquivalent=@"";
        [footer addArrangedSubview:confirm];
    }
    [footer.widthAnchor constraintEqualToConstant:376].active=YES;
    [stack addArrangedSubview:footer];
    panel.contentView=stack;
    [panel setContentSize:NSMakeSize(432,stack.fittingSize.height)];
    [panel center];
    [panel makeFirstResponder:dismiss];
    [NSApp activate];
    NSDate *end=[NSDate dateWithTimeIntervalSinceNow:timeout];
    NSTimer *timer=[NSTimer timerWithTimeInterval:0.15 repeats:YES block:^(NSTimer *t) {
        NSInteger left=(NSInteger)ceil(end.timeIntervalSinceNow);
        if(left<=0) { [NSApp abortModal]; return; }
        if(n && bw_scan_ready()) { [NSApp stopModalWithCode:NSModalResponseOK]; return; }
        NSString *time=[NSString stringWithFormat:@"%02ld:%02ld",(long)(left/60),(long)(left%60)];
        if(![time isEqualToString:clock.stringValue]) clock.stringValue=time;
    }];
    [[NSRunLoop mainRunLoop] addTimer:timer forMode:NSModalPanelRunLoopMode];
    NSModalResponse response=[NSApp runModalForWindow:panel];
    [timer invalidate];
    [panel orderOut:nil];
    return response==NSModalResponseOK && end.timeIntervalSinceNow>0;
}

int bw_dialog(const char *title,const char *body,const char *cancel,const char *ok,
              const unsigned char *qr,size_t n,unsigned int timeout) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        return pairPanel(@(title),@(body),@(cancel),@(ok),qr,n,timeout);
    }
}

// Refuse redirects, cached responses, cookies and unbounded relay bodies.
@interface BWSession : NSObject <NSURLSessionDataDelegate>
@property NSMutableData *body;
@property NSInteger status;
@property dispatch_semaphore_t done;
@end
@implementation BWSession
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
    willPerformHTTPRedirection:(NSHTTPURLResponse *)response newRequest:(NSURLRequest *)request
    completionHandler:(void (^)(NSURLRequest *))complete { complete(nil); }
- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)task didReceiveData:(NSData *)data {
    if(self.body.length+data.length>65536) { [task cancel]; return; }
    [self.body appendData:data];
}
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task didCompleteWithError:(NSError *)error {
    self.status=error ? 0 : [(NSHTTPURLResponse *)task.response statusCode];
    dispatch_semaphore_signal(self.done);
}
@end

int bw_http(const char *url,const char *method,const unsigned char *payload,size_t n,
            unsigned int timeout,unsigned char *out,size_t cap,size_t *used) {
    @autoreleasepool {
        NSURLSessionConfiguration *config=[NSURLSessionConfiguration ephemeralSessionConfiguration];
        config.URLCache=nil;
        config.HTTPCookieStorage=nil;
        config.URLCredentialStorage=nil;
        config.timeoutIntervalForResource=timeout;
        BWSession *handler=[BWSession new];
        handler.body=[NSMutableData data];
        handler.done=dispatch_semaphore_create(0);
        NSURLSession *session=[NSURLSession sessionWithConfiguration:config delegate:handler delegateQueue:nil];
        NSMutableURLRequest *req=[NSMutableURLRequest requestWithURL:[NSURL URLWithString:@(url)]];
        req.HTTPMethod=@(method);
        NSData *data=[NSData dataWithBytes:payload length:n];
        if([req.HTTPMethod isEqualToString:@"POST"]) {
            req.HTTPBody=data;
            if ([req.URL.path isEqualToString:@"/relay/requests"])
                [req setValue:@"wait=55" forHTTPHeaderField:@"Prefer"];
            [req setValue:@"application/json" forHTTPHeaderField:@"Content-Type"];
        } else {
            [req setValue:[[NSString alloc] initWithData:data encoding:NSASCIIStringEncoding] forHTTPHeaderField:@"X-Bestow"];
        }
        [[session dataTaskWithRequest:req] resume];
        long result=dispatch_semaphore_wait(handler.done,dispatch_time(DISPATCH_TIME_NOW,(int64_t)(timeout+1)*NSEC_PER_SEC));
        [session invalidateAndCancel];
        if(result || !handler.status || handler.body.length>cap) return 0;
        *used=handler.body.length;
        if(*used) memcpy(out,handler.body.bytes,*used);
        return (int)handler.status;
    }
}
