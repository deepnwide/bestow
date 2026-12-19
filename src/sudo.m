// sudo is execute-only and setuid on macOS. A normal user cannot inspect its
// stdin or argv. Only accept the system image and our own live launcher.
#import <Foundation/Foundation.h>
#import <Security/Security.h>
#include <libproc.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/sysctl.h>
#include <unistd.h>

bool bw_system_sudo(void) {
    struct stat s;
    struct statfs fs;
    return lstat("/usr/bin/sudo", &s) == 0 && S_ISREG(s.st_mode) &&
        s.st_uid == 0 && (s.st_mode & S_ISUID) && !(s.st_mode & 0022) &&
        (s.st_flags & SF_RESTRICTED) && statfs("/usr/bin/sudo", &fs) == 0 &&
        (fs.f_flags & MNT_RDONLY);
}

static NSData *codeHash(SecCodeRef code) {
    CFDictionaryRef info = NULL;
    if (SecCodeCheckValidity(code, kSecCSDefaultFlags, NULL) != errSecSuccess ||
        SecCodeCopySigningInformation(code, kSecCSDefaultFlags, &info) != errSecSuccess)
        return nil;
    NSDictionary *attrs = CFBridgingRelease(info);
    return attrs[(__bridge NSString *)kSecCodeInfoUnique];
}

pid_t bw_sudo_launcher(void) {
    @autoreleasepool {
        pid_t pid = getppid();
        char path[PROC_PIDPATHINFO_MAXSIZE] = {0};
        if (pid <= 1 || !bw_system_sudo() || proc_pidpath(pid, path, sizeof(path)) <= 0 ||
            strcmp(path, "/usr/bin/sudo") != 0) return 0;
        struct kinfo_proc proc = {0};
        int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_PID, pid};
        size_t len = sizeof(proc);
        if (sysctl(mib, 4, &proc, &len, NULL, 0) != 0 || len != sizeof(proc) ||
            proc.kp_proc.p_pid != pid) return 0;
        pid_t owner = proc.kp_eproc.e_ppid;
        if (owner <= 1) return 0;
        SecCodeRef launcher = NULL, helper = NULL;
        NSDictionary *attributes = @{(__bridge NSString *)kSecGuestAttributePid: @(owner)};
        if (SecCodeCopyGuestWithAttributes(NULL, (__bridge CFDictionaryRef)attributes,
                                           kSecCSDefaultFlags, &launcher) != errSecSuccess) return 0;
        NSData *hash = codeHash(launcher);
        CFRelease(launcher);
        if (!hash.length || SecCodeCopySelf(kSecCSDefaultFlags, &helper) != errSecSuccess) return 0;
        bool valid = [hash isEqualToData:codeHash(helper)];
        CFRelease(helper);
        return valid && getppid() == pid ? owner : 0;
    }
}
