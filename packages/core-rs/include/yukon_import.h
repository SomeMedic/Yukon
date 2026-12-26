#pragma once

#include <stddef.h>
#include <stdint.h>

#define YUKON_IMPORT_ABI_VERSION 1

#define YUKON_IMPORT_MAX_INPUT_BYTES ((64 * 1024) * 1024)

typedef enum yukon_import_status {
  YUKON_IMPORT_STATUS_OK = 0,
  YUKON_IMPORT_STATUS_INVALID_ARGUMENT = 1,
  YUKON_IMPORT_STATUS_TOO_LARGE = 2,
  YUKON_IMPORT_STATUS_NOT_FOUND = 3,
  YUKON_IMPORT_STATUS_UNREADABLE = 4,
} yukon_import_status;

typedef struct yukon_import_bytes {
  const uint8_t *ptr;
  size_t len;
} yukon_import_bytes;

typedef struct yukon_import_buf {
  uint8_t *ptr;
  size_t len;
} yukon_import_buf;

#ifdef __cplusplus
extern "C" {
#endif

uint32_t yukon_import_abi_version(void);

enum yukon_import_status yukon_import_chromium_bookmarks(const struct yukon_import_bytes *bookmarks,
                                                         const struct yukon_import_bytes *account_bookmarks,
                                                         struct yukon_import_buf *out);

enum yukon_import_status yukon_import_netscape_bookmarks(const struct yukon_import_bytes *html,
                                                         struct yukon_import_buf *out);

void yukon_import_buf_free(struct yukon_import_buf *buf);

#ifdef __cplusplus
}
#endif
