/* Canonical Host Door bridge (`wasiverse_host::call` + `host_alloc`) for guests/js. */
#include "quickjs.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

__attribute__((import_module("wasiverse_host"), import_name("call")))
extern int32_t wasiverse_host_call(const uint8_t *req_ptr, uint32_t req_len,
                                   uint32_t *resp_ptr_out, uint32_t *resp_len_out);

__attribute__((export_name("host_alloc")))
void *host_alloc(uint32_t len) {
    return malloc(len ? (size_t)len : 1u);
}

static JSValue js_wasiverse_host_call(JSContext *ctx, JSValueConst this_val,
                                      int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) {
        return JS_ThrowTypeError(ctx, "wasiverse:host.call expects a Uint8Array or string");
    }
    size_t req_len = 0;
    const uint8_t *req_ptr = NULL;
    const char *str_tmp = NULL;
    size_t offset = 0, byte_len = 0, bpe = 0;
    JSValue ab = JS_GetTypedArrayBuffer(ctx, argv[0], &offset, &byte_len, &bpe);
    if (!JS_IsException(ab)) {
        size_t ab_size = 0;
        uint8_t *ab_ptr = JS_GetArrayBuffer(ctx, &ab_size, ab);
        JS_FreeValue(ctx, ab);
        if (ab_ptr == NULL) {
            return JS_ThrowTypeError(ctx, "invalid Uint8Array buffer");
        }
        req_ptr = ab_ptr + offset;
        req_len = byte_len;
    } else {
        JS_FreeValue(ctx, JS_GetException(ctx));
        str_tmp = JS_ToCStringLen(ctx, &req_len, argv[0]);
        if (str_tmp == NULL) {
            return JS_ThrowTypeError(ctx, "expected Uint8Array or string");
        }
        req_ptr = (const uint8_t *)str_tmp;
    }

    uint32_t resp_ptr = 0;
    uint32_t resp_len = 0;
    int32_t rc = wasiverse_host_call(req_ptr, (uint32_t)req_len, &resp_ptr, &resp_len);
    if (str_tmp != NULL) {
        JS_FreeCString(ctx, str_tmp);
    }

    if (rc == 0) {
        uint8_t *buf = (uint8_t *)(uintptr_t)resp_ptr;
        JSValue arr = JS_NewUint8ArrayCopy(ctx, buf ? buf : (const uint8_t *)"", resp_len);
        if (buf != NULL) {
            free(buf);
        }
        return arr;
    }
    if (rc == -1) {
        return JS_ThrowPlainError(ctx, "host door is not enabled in the sandbox");
    }
    if (rc == -2) {
        return JS_ThrowPlainError(ctx, "host door rejected or failed the request");
    }
    return JS_ThrowPlainError(ctx, "host door failed with status %d", (int)rc);
}

void wasiverse_register_host_door(JSContext *ctx, JSValue global) {
    JS_SetPropertyStr(ctx, global, "__wasiverse_host_call",
                      JS_NewCFunction(ctx, js_wasiverse_host_call, "__wasiverse_host_call", 1));
}
