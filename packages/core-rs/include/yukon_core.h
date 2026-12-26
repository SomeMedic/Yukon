#pragma once

#include <stddef.h>
#include <stdint.h>

#define YUKON_ABI_VERSION 1

#define YUKON_ENTROPY_BYTES 32

#define YUKON_MAX_PAYLOAD_BYTES ((1024 * 1024) * 1024)

#define YUKON_MAX_SEALED_FILE_BYTES (YUKON_MAX_PAYLOAD_BYTES + 4096)

#define YUKON_MAX_LABEL_BYTES (64 * 1024)

#define YUKON_MAX_PASSWORD_FIELD_BYTES YUKON_MAX_PAYLOAD_BYTES

#define YUKON_MAX_SEALED_PASSWORD_BYTES (YUKON_MAX_PAYLOAD_BYTES + (YUKON_MAX_PAYLOAD_BYTES / 2))

#define YUKON_MAX_PHRASE_BYTES 4096

#define YUKON_MAX_LISTING_JSON_BYTES ((16 * 1024) * 1024)

typedef enum yukon_status {
  YUKON_STATUS_OK = 0,
  YUKON_STATUS_INVALID_ARGUMENT = 1,
  YUKON_STATUS_TOO_LARGE = 2,
  YUKON_STATUS_FORMAT = 3,
  YUKON_STATUS_AUTHENTICATION = 4,
  YUKON_STATUS_PHRASE = 5,
  YUKON_STATUS_RANDOM = 6,
  YUKON_STATUS_OUTPUT_IN_USE = 7,
} yukon_status;

typedef struct yukon_sync_keys yukon_sync_keys;

typedef struct yukon_buf {
  uint8_t *ptr;
  size_t len;
} yukon_buf;

#ifdef __cplusplus
extern "C" {
#endif

uint32_t yukon_abi_version(void);

void yukon_buf_free(struct yukon_buf *buf);

enum yukon_status yukon_sync_keys_new(const uint8_t *entropy,
                                      size_t entropy_len,
                                      struct yukon_sync_keys **out);

void yukon_sync_keys_free(struct yukon_sync_keys *keys);

enum yukon_status yukon_sync_chain_tag(const struct yukon_sync_keys *keys, struct yukon_buf *out);

enum yukon_status yukon_sync_scope_tag(const struct yukon_sync_keys *keys,
                                       const uint8_t *scope,
                                       size_t scope_len,
                                       struct yukon_buf *out);

enum yukon_status yukon_sync_seal(const struct yukon_sync_keys *keys,
                                  const uint8_t *payload,
                                  size_t payload_len,
                                  const uint8_t *scope_tag,
                                  size_t scope_tag_len,
                                  const uint8_t *file_id,
                                  size_t file_id_len,
                                  struct yukon_buf *out);

enum yukon_status yukon_sync_open(const struct yukon_sync_keys *keys,
                                  const uint8_t *file,
                                  size_t file_len,
                                  const uint8_t *scope_tag,
                                  size_t scope_tag_len,
                                  const uint8_t *file_id,
                                  size_t file_id_len,
                                  struct yukon_buf *out);

enum yukon_status yukon_sync_seal_password(const struct yukon_sync_keys *keys,
                                           const uint8_t *password,
                                           size_t password_len,
                                           const uint8_t *origin,
                                           size_t origin_len,
                                           const uint8_t *username,
                                           size_t username_len,
                                           struct yukon_buf *out);

enum yukon_status yukon_sync_open_password(const struct yukon_sync_keys *keys,
                                           const uint8_t *sealed,
                                           size_t sealed_len,
                                           const uint8_t *origin,
                                           size_t origin_len,
                                           const uint8_t *username,
                                           size_t username_len,
                                           struct yukon_buf *out);

enum yukon_status yukon_sync_new_file_id(struct yukon_buf *out);

enum yukon_status yukon_phrase_generate_entropy(struct yukon_buf *out);

enum yukon_status yukon_phrase_from_entropy(const uint8_t *entropy,
                                            size_t entropy_len,
                                            struct yukon_buf *out);

enum yukon_status yukon_phrase_to_entropy(const uint8_t *text,
                                          size_t text_len,
                                          struct yukon_buf *out);

enum yukon_status yukon_vault_list(const uint8_t *request,
                                   size_t request_len,
                                   struct yukon_buf *out);

#ifdef __cplusplus
}
#endif
