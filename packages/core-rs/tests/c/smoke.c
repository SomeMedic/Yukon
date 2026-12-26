#include <stdio.h>
#include <string.h>

#include "yukon_core.h"

static int fail(const char *what) {
  fprintf(stderr, "yukon_core smoke failed: %s\n", what);
  return 1;
}

static int same(const yukon_buf *buf, const char *text) {
  return buf->len == strlen(text) && memcmp(buf->ptr, text, buf->len) == 0;
}

int main(void) {
  uint8_t entropy[YUKON_ENTROPY_BYTES] = {0};
  yukon_sync_keys *keys = NULL;
  yukon_buf chain = {0}, scope = {0}, sealed = {0}, opened = {0}, wrong = {0};
  const char *payload = "from C";
  int status = 0;
  if (yukon_abi_version() != YUKON_ABI_VERSION) return fail("abi version");
  if (yukon_sync_keys_new(entropy, sizeof entropy, &keys) != YUKON_STATUS_OK) return fail("keys");
  if (yukon_sync_chain_tag(keys, &chain) != YUKON_STATUS_OK || !same(&chain, "gbcx4r55mk3rlaegbggknyx4ta")) status = fail("chain tag");
  if (yukon_sync_scope_tag(keys, (const uint8_t *)"app", 3, &scope) != YUKON_STATUS_OK || !same(&scope, "nr4ncp5iyqzqgjn6ol4zksqtne")) status = fail("scope tag");
  if (yukon_sync_seal(keys, (const uint8_t *)payload, strlen(payload), scope.ptr, scope.len, (const uint8_t *)"f1", 2, &sealed) != YUKON_STATUS_OK || sealed.len != 4 + 12 + 1024 + 16) status = fail("seal");
  if (yukon_sync_open(keys, sealed.ptr, sealed.len, scope.ptr, scope.len, (const uint8_t *)"f1", 2, &opened) != YUKON_STATUS_OK || !same(&opened, payload)) status = fail("open");
  if (yukon_sync_open(keys, sealed.ptr, sealed.len, scope.ptr, scope.len, (const uint8_t *)"f2", 2, &wrong) != YUKON_STATUS_AUTHENTICATION || !same(&wrong, "{\"code\":\"authentication\"}")) status = fail("wrong file id");
  yukon_buf_free(&chain);
  yukon_buf_free(&scope);
  yukon_buf_free(&sealed);
  yukon_buf_free(&opened);
  yukon_buf_free(&wrong);
  if (chain.ptr != NULL || chain.len != 0) status = fail("free resets the buffer");
  yukon_sync_keys_free(keys);
  if (status == 0) printf("yukon_core smoke passed\n");
  return status;
}
