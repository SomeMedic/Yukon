#pragma once

#include <stddef.h>
#include <stdint.h>

#define YUKON_UPDATE_ABI_VERSION 1

#define YUKON_UPDATE_MAX_MANIFEST_BYTES 4096

#define YUKON_UPDATE_SIGNATURE_BYTES 64

#define YUKON_UPDATE_PUBLIC_KEY_BYTES 32

#define YUKON_UPDATE_SHA256_BYTES 32

#define YUKON_UPDATE_MAX_VERSION_BYTES 64

#define YUKON_UPDATE_MAX_PACKAGE_BYTES 536870912

#define YUKON_UPDATE_KIND_DEB 0

#define YUKON_UPDATE_KIND_TARBALL 1

#define YUKON_UPDATE_KIND_APPIMAGE 2

#define YUKON_UPDATE_CHANNEL_STABLE 0

#define YUKON_UPDATE_CHANNEL_NIGHTLY 1

#define YUKON_UPDATE_WINDOWS_MAX_MANIFEST_BYTES 65536

#define YUKON_UPDATE_WINDOWS_MAX_INSTALLER_BYTES 1073741824

#define YUKON_UPDATE_WINDOWS_MAX_URL_BYTES 512

#define YUKON_UPDATE_WINDOWS_CPU_X64 0

#define YUKON_UPDATE_WINDOWS_CPU_ARM64 1

typedef enum yukon_update_status {
  YUKON_UPDATE_STATUS_OK = 0,
  YUKON_UPDATE_STATUS_INVALID_ARGUMENT = 1,
  YUKON_UPDATE_STATUS_TOO_LARGE = 2,
  YUKON_UPDATE_STATUS_MANIFEST = 3,
  YUKON_UPDATE_STATUS_SIGNATURE = 4,
  YUKON_UPDATE_STATUS_NOT_NEWER = 5,
  YUKON_UPDATE_STATUS_KIND = 6,
  YUKON_UPDATE_STATUS_VERSION = 7,
  YUKON_UPDATE_STATUS_CHANNEL = 8,
} yukon_update_status;

typedef struct yukon_update_package {
  uint64_t size;
  uint8_t sha256[YUKON_UPDATE_SHA256_BYTES];
} yukon_update_package;

typedef struct yukon_update_windows_package {
  uint64_t build;
  uint64_t bytes;
  uint8_t sha256[YUKON_UPDATE_SHA256_BYTES];
  size_t version_len;
  uint8_t version[YUKON_UPDATE_MAX_VERSION_BYTES];
  size_t url_len;
  uint8_t url[YUKON_UPDATE_WINDOWS_MAX_URL_BYTES];
} yukon_update_windows_package;

#ifdef __cplusplus
extern "C" {
#endif

uint32_t yukon_update_abi_version(void);

enum yukon_update_status yukon_update_verify_linux(const uint8_t *manifest,
                                                   size_t manifest_len,
                                                   const uint8_t *signature,
                                                   size_t signature_len,
                                                   const uint8_t *public_key,
                                                   size_t public_key_len,
                                                   const uint8_t *version,
                                                   size_t version_len,
                                                   const uint8_t *installed,
                                                   size_t installed_len,
                                                   uint32_t kind,
                                                   struct yukon_update_package *out);

enum yukon_update_status yukon_update_verify_windows(const uint8_t *manifest,
                                                     size_t manifest_len,
                                                     const uint8_t *signature,
                                                     size_t signature_len,
                                                     const uint8_t *public_key,
                                                     size_t public_key_len,
                                                     const uint8_t *published_under,
                                                     size_t published_under_len,
                                                     uint32_t cpu,
                                                     uint64_t current_build,
                                                     struct yukon_update_windows_package *out);

enum yukon_update_status yukon_update_compare_versions(const uint8_t *left,
                                                       size_t left_len,
                                                       const uint8_t *right,
                                                       size_t right_len,
                                                       int32_t *out);

enum yukon_update_status yukon_update_channel_of(const uint8_t *version,
                                                 size_t version_len,
                                                 uint32_t *out);

enum yukon_update_status yukon_update_check_offer(const uint8_t *candidate,
                                                  size_t candidate_len,
                                                  const uint8_t *installed,
                                                  size_t installed_len,
                                                  uint32_t channel);

#ifdef __cplusplus
}
#endif
