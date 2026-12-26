#ifndef YUKON_ENGINE_API_H_
#define YUKON_ENGINE_API_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#if defined(_WIN32) && (defined(_M_IX86) || defined(_M_X64) || defined(__i386__) || defined(__x86_64__))
#define YUKON_CALL __cdecl
#else
#define YUKON_CALL
#endif

#if defined(__cplusplus)
#define YUKON_STATIC_ASSERT(condition, message) static_assert(condition, message)
#else
#define YUKON_STATIC_ASSERT(condition, message) _Static_assert(condition, message)
#endif

#define YUKON_ENGINE_API_VERSION 2
#define YUKON_ENGINE_API_MIN_VERSION 1
#define YUKON_ENGINE_API_V1_SIZE 40
#define YUKON_APP_ABI_VERSION 2

#define YUKON_ENGINE_OK 0
#define YUKON_ENGINE_ERROR_UNSUPPORTED 1
#define YUKON_ENGINE_ERROR_BAD_ARGUMENT 2
#define YUKON_ENGINE_ERROR_WRONG_THREAD 3
#define YUKON_ENGINE_ERROR_STOPPING 4

#define YUKON_ENGINE_FD_READABLE 0x1u
#define YUKON_ENGINE_FD_WRITABLE 0x2u

#define YUKON_ENGINE_SURFACE_NONE 0u
#define YUKON_ENGINE_SURFACE_WIN32 1u
#define YUKON_ENGINE_SURFACE_X11 2u
#define YUKON_ENGINE_SURFACE_WAYLAND 3u

#define YUKON_ENGINE_WINDOW_SURFACE_V1_SIZE 32u

#define YUKON_APP_START_OK 0

#define YUKON_APP_ABI_VERSION_SYMBOL "YukonAppAbiVersion"
#define YUKON_APP_START_SYMBOL "YukonAppStart"
#define YUKON_APP_PRE_TRANSLATE_MESSAGE_SYMBOL "YukonAppPreTranslateMessage"
#define YUKON_APP_STOP_SYMBOL "YukonAppStop"
#define YUKON_APP_START_FAILURE_SYMBOL "YukonAppStartFailure"
#define YUKON_APP_START_FAILURE_TEXT_SYMBOL "YukonAppStartFailureText"

#if defined(_WIN32)
#define YUKON_APP_LIBRARY_NAME "YukonApp.dll"
#else
#define YUKON_APP_LIBRARY_NAME "libyukon_app.so"
#endif

typedef void (YUKON_CALL *YukonEngineReply)(void *context, const char *json);
typedef void (YUKON_CALL *YukonEngineEventSink)(void *context, const char *topic, const char *json);
typedef void (YUKON_CALL *YukonEngineTask)(void *context);
typedef void (YUKON_CALL *YukonEngineFdReady)(void *context, int32_t fd, uint32_t ready);
typedef void (YUKON_CALL *YukonEngineAsk)(void *context, const char *questionJson, YukonEngineReply answer, void *answerContext);

typedef struct YukonEngineDisplay {
  uint32_t size;
  uint32_t kind;
  const char *name;
  void *nativeDisplay;
} YukonEngineDisplay;

typedef struct YukonEngineWindowSurface {
  uint32_t size;
  uint32_t kind;
  uint64_t windowHandle;
  void *nativeDisplay;
  void *nativeSurface;
  void *nativeShellSurface;
  void *nativeToplevel;
} YukonEngineWindowSurface;

typedef struct YukonEngineApi {
  uint32_t version;
  uint32_t size;
  void (YUKON_CALL *setEventSink)(YukonEngineEventSink sink, void *context);
  void (YUKON_CALL *hostCall)(const char *verb, const char *argsJson, uint64_t windowHandle, YukonEngineReply reply, void *context);
  void (YUKON_CALL *engineCall)(const char *name, const char *profileDir, const char *argsJson, YukonEngineReply reply, void *context);
  const char *(YUKON_CALL *testGateRefusal)(void);
  int32_t (YUKON_CALL *postTask)(uint64_t delayMicroseconds, YukonEngineTask task, void *context);
  uint64_t (YUKON_CALL *watchFd)(int32_t fd, uint32_t interest, YukonEngineFdReady ready, void *context);
  void (YUKON_CALL *unwatchFd)(uint64_t watch);
  const YukonEngineDisplay *(YUKON_CALL *display)(void);
  int32_t (YUKON_CALL *attachWindow)(const YukonEngineWindowSurface *surface);
  void (YUKON_CALL *detachWindow)(uint64_t windowHandle);
  void (YUKON_CALL *setQuestionHandler)(YukonEngineAsk ask, void *context);
  void (YUKON_CALL *setDisplayDispatch)(YukonEngineTask dispatch, void *context);
} YukonEngineApi;

typedef uint32_t (YUKON_CALL *YukonAppAbiVersionFunction)(void);
typedef int32_t (YUKON_CALL *YukonAppStartFunction)(const YukonEngineApi *engine);
typedef int32_t (YUKON_CALL *YukonAppPreTranslateFunction)(const void *message);
typedef void (YUKON_CALL *YukonAppStopFunction)(void);
typedef const char *(YUKON_CALL *YukonAppStartFailureTextFunction)(void);
typedef int (YUKON_CALL *YukonAppRunFunction)(void);
typedef const wchar_t *(YUKON_CALL *YukonAppStartFailureFunction)(void);

YUKON_STATIC_ASSERT(offsetof(YukonEngineApi, setEventSink) == 8, "the table starts with two 32-bit words");
YUKON_STATIC_ASSERT(sizeof(uint64_t) == 8, "64-bit handles are 8 bytes");

#if UINTPTR_MAX == 0xFFFFFFFFFFFFFFFFu
YUKON_STATIC_ASSERT(offsetof(YukonEngineApi, postTask) == YUKON_ENGINE_API_V1_SIZE, "the v1 table is 40 bytes");
YUKON_STATIC_ASSERT(offsetof(YukonEngineApi, setDisplayDispatch) == 96, "setDisplayDispatch is the last v2 field");
YUKON_STATIC_ASSERT(sizeof(YukonEngineApi) == 104, "the v2 table is 104 bytes");
YUKON_STATIC_ASSERT(sizeof(YukonEngineDisplay) == 24, "YukonEngineDisplay is 24 bytes");
YUKON_STATIC_ASSERT(offsetof(YukonEngineDisplay, nativeDisplay) == 16, "nativeDisplay follows name");
YUKON_STATIC_ASSERT(sizeof(YukonEngineWindowSurface) == 48, "YukonEngineWindowSurface is 48 bytes");
YUKON_STATIC_ASSERT(offsetof(YukonEngineWindowSurface, windowHandle) == 8, "windowHandle follows kind");
YUKON_STATIC_ASSERT(offsetof(YukonEngineWindowSurface, nativeSurface) == 24, "nativeSurface follows nativeDisplay");
YUKON_STATIC_ASSERT(offsetof(YukonEngineWindowSurface, nativeShellSurface) == YUKON_ENGINE_WINDOW_SURFACE_V1_SIZE, "the shell surface follows the v1 fields");
YUKON_STATIC_ASSERT(offsetof(YukonEngineWindowSurface, nativeToplevel) == 40, "nativeToplevel is the last field");
#endif

#ifdef __cplusplus
}
#endif

#endif
