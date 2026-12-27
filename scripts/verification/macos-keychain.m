#import <Foundation/Foundation.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <Security/Security.h>
#include <unistd.h>

static OSStatus readRecord(NSDictionary *query, NSData **value) {
    CFTypeRef result = NULL;
    OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
    *value = CFBridgingRelease(result);
    return status;
}

static BOOL isolated(SecKeychainRef chain) {
    CFArrayRef list = NULL;
    if (!chain || SecKeychainCopySearchList(&list) != errSecSuccess || !list) return NO;
    BOOL included = CFArrayContainsValue(list, CFRangeMake(0, CFArrayGetCount(list)), chain);
    CFRelease(list);
    return !included;
}

static BOOL checkKeychain(NSString *path, NSMutableDictionary *report) {
    SecKeychainRef chain = NULL;
    CFTypeRef item = NULL;
    NSString *passphrase = NSUUID.UUID.UUIDString;
    NSMutableData *secret = [NSMutableData dataWithLength:32];
    NSMutableData *replacement = [NSMutableData dataWithLength:32];
    NSString *name = [@"Yukon QA " stringByAppendingString:NSUUID.UUID.UUIDString];
    NSData *value = nil;
    BOOL complete = NO;
    OSStatus code;
    SecKeychainStatus state = 0;
    report[@"stage"] = @"random";
    if (SecRandomCopyBytes(kSecRandomDefault, secret.length, secret.mutableBytes) != errSecSuccess ||
        SecRandomCopyBytes(kSecRandomDefault, replacement.length, replacement.mutableBytes) != errSecSuccess) return NO;
    report[@"stage"] = @"create";
    const char *key = passphrase.UTF8String;
    code = SecKeychainCreate(path.fileSystemRepresentation, (UInt32)strlen(key), key, false, NULL, &chain);
    if (code != errSecSuccess || !chain) {
        report[@"status"] = @(code);
        return NO;
    }
    @try {
        report[@"stage"] = @"isolation";
        if (!isolated(chain)) return NO;
        NSDictionary *identity = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: name,
            (__bridge id)kSecAttrAccount: @"Yukon QA"
        };
        NSMutableDictionary *add = [identity mutableCopy];
        add[(__bridge id)kSecUseKeychain] = (__bridge id)chain;
        add[(__bridge id)kSecValueData] = secret;
        add[(__bridge id)kSecReturnRef] = @YES;
        NSMutableDictionary *query = [identity mutableCopy];
        query[(__bridge id)kSecMatchSearchList] = @[(__bridge id)chain];
        query[(__bridge id)kSecMatchLimit] = (__bridge id)kSecMatchLimitOne;
        query[(__bridge id)kSecReturnData] = @YES;
        report[@"stage"] = @"add";
        code = SecItemAdd((__bridge CFDictionaryRef)add, &item);
        if (code != errSecSuccess || !item || CFGetTypeID(item) != SecKeychainItemGetTypeID()) return NO;
        report[@"stage"] = @"container";
        SecKeychainRef container = NULL;
        code = SecKeychainItemCopyKeychain((SecKeychainItemRef)item, &container);
        BOOL privateItem = code == errSecSuccess && container && CFEqual(chain, container);
        if (container) CFRelease(container);
        if (!privateItem || !isolated(chain)) return NO;
        report[@"isolated"] = @YES;
        report[@"stage"] = @"read";
        code = readRecord(query, &value);
        if (code != errSecSuccess || ![secret isEqualToData:value]) return NO;
        report[@"read"] = @YES;
        report[@"stage"] = @"update";
        code = SecKeychainItemModifyAttributesAndData((SecKeychainItemRef)item, NULL, (UInt32)replacement.length, replacement.bytes);
        if (code != errSecSuccess) return NO;
        code = readRecord(query, &value);
        if (code != errSecSuccess || ![replacement isEqualToData:value]) return NO;
        report[@"updated"] = @YES;
        report[@"stage"] = @"lock";
        code = SecKeychainLock(chain);
        if (code != errSecSuccess) return NO;
        code = SecKeychainGetStatus(chain, &state);
        if (code != errSecSuccess || (state & kSecUnlockStateStatus)) return NO;
        report[@"stage"] = @"locked-read";
        code = readRecord(query, &value);
        if (value || (code != errSecInteractionNotAllowed && code != errSecAuthFailed)) return NO;
        report[@"lockedReadStatus"] = @(code);
        report[@"stage"] = @"unlock";
        code = SecKeychainUnlock(chain, (UInt32)strlen(key), key, true);
        if (code != errSecSuccess) return NO;
        code = readRecord(query, &value);
        if (code != errSecSuccess || ![replacement isEqualToData:value]) return NO;
        report[@"unlocked"] = @YES;
        report[@"stage"] = @"delete";
        code = SecKeychainItemDelete((SecKeychainItemRef)item);
        if (code != errSecSuccess) return NO;
        code = readRecord(query, &value);
        if (code != errSecItemNotFound || value) return NO;
        report[@"recordRemoved"] = @YES;
        report[@"stage"] = @"isolation";
        complete = isolated(chain);
    } @finally {
        if (!complete && code != errSecSuccess) report[@"status"] = @(code);
        [secret resetBytesInRange:NSMakeRange(0, secret.length)];
        [replacement resetBytesInRange:NSMakeRange(0, replacement.length)];
        if (item) CFRelease(item);
        report[@"keychainRemoved"] = @((BOOL)(SecKeychainDelete(chain) == errSecSuccess));
        CFRelease(chain);
    }
    return complete && [report[@"keychainRemoved"] boolValue];
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 2 || strcmp(argv[1], "--temporary") != 0) return 2;
        LAContext *context = [LAContext new];
        BOOL biometric = [context canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:NULL];
        NSMutableDictionary *report = [@{
            @"touchIDAvailable": @((BOOL)(biometric && context.biometryType == LABiometryTypeTouchID)),
            @"ownerPolicyAvailable": @([context canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:NULL]),
            @"complete": @NO
        } mutableCopy];
        char path[PATH_MAX];
        NSString *format = [NSTemporaryDirectory() stringByAppendingPathComponent:@"yukon-qa.XXXXXX"];
        if (![format getFileSystemRepresentation:path maxLength:sizeof(path)] || !mkdtemp(path)) return 1;
        NSString *directory = [NSString stringWithUTF8String:path];
        NSString *file = [directory stringByAppendingPathComponent:@"qa.keychain"];
        BOOL ok = SecKeychainSetUserInteractionAllowed(false) == errSecSuccess && checkKeychain(file, report);
        BOOL clean = [[NSFileManager defaultManager] removeItemAtPath:directory error:NULL];
        report[@"temporaryFolderRemoved"] = @(clean);
        report[@"complete"] = @((BOOL)(ok && clean));
        if (ok && clean) [report removeObjectForKey:@"stage"];
        NSData *json = [NSJSONSerialization dataWithJSONObject:report options:NSJSONWritingSortedKeys error:NULL];
        if (json) fwrite(json.bytes, 1, json.length, stdout);
        puts("");
        return ok && clean && json ? 0 : 1;
    }
}
