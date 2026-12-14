/* Wasiverse JS/TS sandbox host over QuickJS-ng 0.18.0 + OXC + SQLite 3.54.1. */
#include "quickjs.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wasi/api.h>

extern void wasiverse_register_host_door(JSContext *ctx, JSValue global);
extern void wasiverse_register_sqlite(JSContext *ctx, JSValue global);
extern void wasiverse_register_wasi_io(JSContext *ctx, JSValue global);

/* Rust staticlib exports (guests/js/src/lib.rs) */
extern void wasiverse_js_free(uint8_t *ptr, size_t len);
extern int32_t wasiverse_js_transpile_ts(const uint8_t *src, size_t src_len,
                                         const uint8_t *fname, size_t fname_len,
                                         uint8_t **out_ptr, size_t *out_len);
extern int32_t wasiverse_js_parse_toml(const uint8_t *src, size_t src_len,
                                       uint8_t **out_ptr, size_t *out_len);
extern int32_t wasiverse_js_parse_yaml(const uint8_t *src, size_t src_len,
                                       uint8_t **out_ptr, size_t *out_len);
extern int32_t wasiverse_js_zlib(int32_t mode, const uint8_t *data, size_t data_len,
                                 uint8_t **out_ptr, size_t *out_len);
extern int32_t wasiverse_js_hash(int32_t alg, const uint8_t *key, size_t key_len,
                                 const uint8_t *data, size_t data_len,
                                 uint8_t **out_ptr, size_t *out_len);
extern int32_t wasiverse_js_glob_match(const uint8_t *pat, size_t pat_len,
                                       const uint8_t *text, size_t text_len);
extern int32_t wasiverse_js_semver(int32_t op, const uint8_t *a, size_t a_len,
                                   const uint8_t *b, size_t b_len);

extern const uint8_t wasiverse_bootstrap_js[];
extern const size_t wasiverse_bootstrap_js_len;

static int extract_bytes(JSContext *ctx, JSValueConst val, const uint8_t **ptr, size_t *len,
                         const char **cstr_out) {
    *cstr_out = NULL;
    size_t offset = 0, byte_len = 0, bpe = 0;
    JSValue ab = JS_GetTypedArrayBuffer(ctx, val, &offset, &byte_len, &bpe);
    if (!JS_IsException(ab)) {
        size_t ab_size = 0;
        uint8_t *ab_ptr = JS_GetArrayBuffer(ctx, &ab_size, ab);
        JS_FreeValue(ctx, ab);
        if (!ab_ptr) return -1;
        *ptr = ab_ptr + offset;
        *len = byte_len;
        return 0;
    }
    JS_FreeValue(ctx, JS_GetException(ctx));
    const char *s = JS_ToCStringLen(ctx, len, val);
    if (!s) return -1;
    *ptr = (const uint8_t *)s;
    *cstr_out = s;
    return 0;
}

static JSValue js_oxc_transpile(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "source required");
    size_t slen = 0, flen = 0;
    const char *src = JS_ToCStringLen(ctx, &slen, argv[0]);
    if (!src) return JS_EXCEPTION;
    const char *fname = argc >= 2 ? JS_ToCStringLen(ctx, &flen, argv[1]) : NULL;
    const char *eff_name = fname ? fname : "input.ts";
    if (!fname) flen = strlen(eff_name);
    uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    int32_t rc = wasiverse_js_transpile_ts((const uint8_t *)src, slen,
                                           (const uint8_t *)eff_name, flen,
                                           &out_ptr, &out_len);
    JS_FreeCString(ctx, src);
    if (fname) JS_FreeCString(ctx, fname);
    if (rc != 0) {
        JSValue err = JS_ThrowSyntaxError(ctx, "%.*s", (int)out_len,
                                          out_ptr ? (const char *)out_ptr : "transpile failed");
        if (out_ptr) wasiverse_js_free(out_ptr, out_len);
        return err;
    }
    JSValue s = JS_NewStringLen(ctx, out_ptr ? (const char *)out_ptr : "", out_len);
    if (out_ptr) wasiverse_js_free(out_ptr, out_len);
    return s;
}

static JSValue js_parse_toml(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "TOML input required");
    size_t slen = 0;
    const char *src = JS_ToCStringLen(ctx, &slen, argv[0]);
    if (!src) return JS_EXCEPTION;
    uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    int32_t rc = wasiverse_js_parse_toml((const uint8_t *)src, slen, &out_ptr, &out_len);
    JS_FreeCString(ctx, src);
    if (rc != 0) {
        JSValue err = JS_ThrowSyntaxError(ctx, "%.*s", (int)out_len,
                                          out_ptr ? (const char *)out_ptr : "invalid TOML");
        if (out_ptr) wasiverse_js_free(out_ptr, out_len);
        return err;
    }
    JSValue s = JS_NewStringLen(ctx, out_ptr ? (const char *)out_ptr : "{}", out_len);
    if (out_ptr) wasiverse_js_free(out_ptr, out_len);
    return s;
}

static JSValue js_parse_yaml(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "YAML input required");
    size_t slen = 0;
    const char *src = JS_ToCStringLen(ctx, &slen, argv[0]);
    if (!src) return JS_EXCEPTION;
    uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    int32_t rc = wasiverse_js_parse_yaml((const uint8_t *)src, slen, &out_ptr, &out_len);
    JS_FreeCString(ctx, src);
    if (rc != 0) {
        JSValue err = JS_ThrowSyntaxError(ctx, "%.*s", (int)out_len,
                                          out_ptr ? (const char *)out_ptr : "invalid YAML");
        if (out_ptr) wasiverse_js_free(out_ptr, out_len);
        return err;
    }
    JSValue s = JS_NewStringLen(ctx, out_ptr ? (const char *)out_ptr : "null", out_len);
    if (out_ptr) wasiverse_js_free(out_ptr, out_len);
    return s;
}

static JSValue js_zlib_op(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t mode = 0;
    if (argc < 2 || JS_ToInt32(ctx, &mode, argv[0]) != 0) {
        return JS_ThrowTypeError(ctx, "zlib expects (mode, data)");
    }
    const uint8_t *ptr = NULL;
    size_t len = 0;
    const char *cstr = NULL;
    if (extract_bytes(ctx, argv[1], &ptr, &len, &cstr) != 0) {
        return JS_ThrowTypeError(ctx, "invalid data buffer");
    }
    uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    int32_t rc = wasiverse_js_zlib(mode, ptr, len, &out_ptr, &out_len);
    if (cstr) JS_FreeCString(ctx, cstr);
    if (rc != 0) {
        JSValue err = JS_ThrowPlainError(ctx, "%.*s", (int)out_len,
                                    out_ptr ? (const char *)out_ptr : "zlib error");
        if (out_ptr) wasiverse_js_free(out_ptr, out_len);
        return err;
    }
    JSValue arr = JS_NewUint8ArrayCopy(ctx, out_ptr ? out_ptr : (const uint8_t *)"", out_len);
    if (out_ptr) wasiverse_js_free(out_ptr, out_len);
    return arr;
}

static JSValue js_crypto_hash(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t alg = 0;
    if (argc < 3 || JS_ToInt32(ctx, &alg, argv[0]) != 0) {
        return JS_ThrowTypeError(ctx, "hash expects (alg, key, data)");
    }
    const uint8_t *kptr = (const uint8_t *)"";
    size_t klen = 0;
    const char *kcstr = NULL;
    if (!JS_IsNull(argv[1]) && !JS_IsUndefined(argv[1])) {
        if (extract_bytes(ctx, argv[1], &kptr, &klen, &kcstr) != 0) {
            return JS_ThrowTypeError(ctx, "invalid key buffer");
        }
    }
    const uint8_t *dptr = NULL;
    size_t dlen = 0;
    const char *dcstr = NULL;
    if (extract_bytes(ctx, argv[2], &dptr, &dlen, &dcstr) != 0) {
        if (kcstr) JS_FreeCString(ctx, kcstr);
        return JS_ThrowTypeError(ctx, "invalid data buffer");
    }
    uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    int32_t rc = wasiverse_js_hash(alg, kptr, klen, dptr, dlen, &out_ptr, &out_len);
    if (kcstr) JS_FreeCString(ctx, kcstr);
    if (dcstr) JS_FreeCString(ctx, dcstr);
    if (rc != 0) {
        JSValue err = JS_ThrowPlainError(ctx, "crypto hash error");
        if (out_ptr) wasiverse_js_free(out_ptr, out_len);
        return err;
    }
    JSValue arr = JS_NewUint8ArrayCopy(ctx, out_ptr ? out_ptr : (const uint8_t *)"", out_len);
    if (out_ptr) wasiverse_js_free(out_ptr, out_len);
    return arr;
}

static JSValue js_glob_match(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 2) return JS_FALSE;
    size_t plen = 0, tlen = 0;
    const char *pat = JS_ToCStringLen(ctx, &plen, argv[0]);
    const char *txt = JS_ToCStringLen(ctx, &tlen, argv[1]);
    if (!pat || !txt) {
        if (pat) JS_FreeCString(ctx, pat);
        if (txt) JS_FreeCString(ctx, txt);
        return JS_EXCEPTION;
    }
    int32_t rc = wasiverse_js_glob_match((const uint8_t *)pat, plen, (const uint8_t *)txt, tlen);
    JS_FreeCString(ctx, pat);
    JS_FreeCString(ctx, txt);
    return JS_NewBool(ctx, rc != 0);
}

static JSValue js_semver(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t op = 0;
    if (argc < 3 || JS_ToInt32(ctx, &op, argv[0]) != 0) return JS_ThrowTypeError(ctx, "semver args");
    size_t alen = 0, blen = 0;
    const char *a = JS_ToCStringLen(ctx, &alen, argv[1]);
    const char *b = JS_ToCStringLen(ctx, &blen, argv[2]);
    if (!a || !b) {
        if (a) JS_FreeCString(ctx, a);
        if (b) JS_FreeCString(ctx, b);
        return JS_EXCEPTION;
    }
    int32_t rc = wasiverse_js_semver(op, (const uint8_t *)a, alen, (const uint8_t *)b, blen);
    JS_FreeCString(ctx, a);
    JS_FreeCString(ctx, b);
    return JS_NewInt32(ctx, rc);
}

static JSValue js_eval_module(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 2) return JS_ThrowTypeError(ctx, "evalModule expects (code, filename)");
    size_t clen = 0;
    const char *code = JS_ToCStringLen(ctx, &clen, argv[0]);
    const char *fname = JS_ToCString(ctx, argv[1]);
    if (!code || !fname) {
        if (code) JS_FreeCString(ctx, code);
        if (fname) JS_FreeCString(ctx, fname);
        return JS_EXCEPTION;
    }
    int flags = JS_EVAL_TYPE_MODULE;
    if (argc >= 3 && JS_ToBool(ctx, argv[2]) == 0) {
        flags = JS_EVAL_TYPE_GLOBAL;
    }
    JSValue res = JS_Eval(ctx, code, clen, fname, flags);
    JS_FreeCString(ctx, code);
    JS_FreeCString(ctx, fname);
    return res;
}

static char *wasiverse_module_normalize(JSContext *ctx, const char *base_name,
                                        const char *name, void *opaque) {
    (void)opaque;
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue fn = JS_GetPropertyStr(ctx, global, "__resolve_module_specifier");
    JS_FreeValue(ctx, global);
    if (!JS_IsFunction(ctx, fn)) {
        JS_FreeValue(ctx, fn);
        return js_strdup(ctx, name);
    }
    JSValue args[2] = { JS_NewString(ctx, base_name ? base_name : ""), JS_NewString(ctx, name) };
    JSValue ret = JS_Call(ctx, fn, JS_UNDEFINED, 2, args);
    JS_FreeValue(ctx, args[0]);
    JS_FreeValue(ctx, args[1]);
    JS_FreeValue(ctx, fn);
    if (JS_IsException(ret)) return NULL;
    const char *s = JS_ToCString(ctx, ret);
    JS_FreeValue(ctx, ret);
    if (!s) return NULL;
    char *copy = js_strdup(ctx, s);
    JS_FreeCString(ctx, s);
    return copy;
}

static JSModuleDef *wasiverse_module_loader(JSContext *ctx, const char *module_name, void *opaque) {
    (void)opaque;
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue fn = JS_GetPropertyStr(ctx, global, "__load_module_source");
    JS_FreeValue(ctx, global);
    if (!JS_IsFunction(ctx, fn)) {
        JS_FreeValue(ctx, fn);
        JS_ThrowReferenceError(ctx, "module loader unavailable for '%s'", module_name);
        return NULL;
    }
    JSValue arg = JS_NewString(ctx, module_name);
    JSValue src_val = JS_Call(ctx, fn, JS_UNDEFINED, 1, &arg);
    JS_FreeValue(ctx, arg);
    JS_FreeValue(ctx, fn);
    if (JS_IsException(src_val)) return NULL;
    size_t len = 0;
    const char *src = JS_ToCStringLen(ctx, &len, src_val);
    JS_FreeValue(ctx, src_val);
    if (!src) return NULL;
    JSValue func_val = JS_Eval(ctx, src, len, module_name,
                               JS_EVAL_TYPE_MODULE | JS_EVAL_FLAG_COMPILE_ONLY);
    JS_FreeCString(ctx, src);
    if (JS_IsException(func_val)) return NULL;
    JSModuleDef *m = (JSModuleDef *)JS_VALUE_GET_PTR(func_val);
    JS_FreeValue(ctx, func_val);
    return m;
}

static void print_value_error(JSContext *ctx, JSValueConst exc) {
    const char *msg = JS_ToCString(ctx, exc);
    if (msg) {
        fprintf(stderr, "%s\n", msg);
        JS_FreeCString(ctx, msg);
    }
    if (JS_IsObject(exc)) {
        JSValue stack = JS_GetPropertyStr(ctx, exc, "stack");
        if (!JS_IsUndefined(stack) && !JS_IsNull(stack)) {
            const char *st = JS_ToCString(ctx, stack);
            if (st && *st) {
                fprintf(stderr, "%s\n", st);
                JS_FreeCString(ctx, st);
            }
        }
        JS_FreeValue(ctx, stack);
    }
}

static void print_exception(JSContext *ctx) {
    JSValue exc = JS_GetException(ctx);
    print_value_error(ctx, exc);
    JS_FreeValue(ctx, exc);
}

typedef struct {
    int count;
    char *last_msg;
} RejectionState;

static void wasiverse_promise_rejection_tracker(JSContext *ctx, JSValueConst promise,
                                                JSValueConst reason, bool is_handled,
                                                void *opaque) {
    (void)promise;
    RejectionState *st = (RejectionState *)opaque;
    if (!st) return;
    if (!is_handled) {
        st->count++;
        const char *msg = JS_ToCString(ctx, reason);
        if (msg) {
            free(st->last_msg);
            st->last_msg = strdup(msg);
            JS_FreeCString(ctx, msg);
        }
    } else if (st->count > 0) {
        st->count--;
        if (st->count == 0) {
            free(st->last_msg);
            st->last_msg = NULL;
        }
    }
}

static int drain_event_loop(JSRuntime *rt, JSContext *ctx) {
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue step_timers = JS_GetPropertyStr(ctx, global, "__step_timers");
    JS_FreeValue(ctx, global);
    for (;;) {
        JSContext *pctx = NULL;
        int err = 0;
        while ((err = JS_ExecutePendingJob(rt, &pctx)) > 0) {
            /* drain microtasks */
        }
        if (err < 0) {
            print_exception(pctx ? pctx : ctx);
            JS_FreeValue(ctx, step_timers);
            return 1;
        }
        if (!JS_IsFunction(ctx, step_timers)) break;
        JSValue has_more = JS_Call(ctx, step_timers, JS_UNDEFINED, 0, NULL);
        if (JS_IsException(has_more)) {
            print_exception(ctx);
            JS_FreeValue(ctx, step_timers);
            return 1;
        }
        int cont = JS_ToBool(ctx, has_more);
        JS_FreeValue(ctx, has_more);
        if (!cont) break;
    }
    JS_FreeValue(ctx, step_timers);
    return 0;
}

int main(int argc, char **argv) {
    JSRuntime *rt = JS_NewRuntime();
    if (!rt) {
        fputs("wasiverse-js: failed to allocate QuickJS runtime\n", stderr);
        return 1;
    }
    RejectionState rej_state = {0, NULL};
    /* Bound JS C-stack recursion to <= 2 MiB (<= 8 MiB Wasm stack / 4) so stack overflows raise
     * catchable RangeError instead of trapping WebAssembly linear memory. */
    JS_SetMaxStackSize(rt, 2u * 1024u * 1024u);
    JS_SetModuleLoaderFunc(rt, wasiverse_module_normalize, wasiverse_module_loader, NULL);
    JS_SetHostPromiseRejectionTracker(rt, wasiverse_promise_rejection_tracker, &rej_state);

    JSContext *ctx = JS_NewContext(rt);
    if (!ctx) {
        JS_FreeRuntime(rt);
        return 1;
    }

    JSValue global = JS_GetGlobalObject(ctx);
    wasiverse_register_host_door(ctx, global);
    wasiverse_register_sqlite(ctx, global);
    wasiverse_register_wasi_io(ctx, global);

    JS_SetPropertyStr(ctx, global, "__oxc_transpile", JS_NewCFunction(ctx, js_oxc_transpile, "__oxc_transpile", 2));
    JS_SetPropertyStr(ctx, global, "__parse_toml", JS_NewCFunction(ctx, js_parse_toml, "__parse_toml", 1));
    JS_SetPropertyStr(ctx, global, "__parse_yaml", JS_NewCFunction(ctx, js_parse_yaml, "__parse_yaml", 1));
    JS_SetPropertyStr(ctx, global, "__zlib_op", JS_NewCFunction(ctx, js_zlib_op, "__zlib_op", 2));
    JS_SetPropertyStr(ctx, global, "__crypto_hash", JS_NewCFunction(ctx, js_crypto_hash, "__crypto_hash", 3));
    JS_SetPropertyStr(ctx, global, "__glob_match", JS_NewCFunction(ctx, js_glob_match, "__glob_match", 2));
    JS_SetPropertyStr(ctx, global, "__semver", JS_NewCFunction(ctx, js_semver, "__semver", 3));
    JS_SetPropertyStr(ctx, global, "__eval_code", JS_NewCFunction(ctx, js_eval_module, "__eval_code", 3));

    JSValue js_argv = JS_NewArray(ctx);
    for (int i = 0; i < argc; i++) {
        JS_SetPropertyUint32(ctx, js_argv, (uint32_t)i, JS_NewString(ctx, argv[i] ? argv[i] : ""));
    }
    JS_SetPropertyStr(ctx, global, "__raw_argv", js_argv);
    JS_FreeValue(ctx, global);

    JSValue boot = JS_Eval(ctx, (const char *)wasiverse_bootstrap_js, wasiverse_bootstrap_js_len,
                           "<wasiverse-bootstrap>", JS_EVAL_TYPE_GLOBAL);
    int exit_code = 0;
    if (JS_IsException(boot)) {
        print_exception(ctx);
        exit_code = 1;
    } else {
        JS_FreeValue(ctx, boot);
        JSValue g2 = JS_GetGlobalObject(ctx);
        JSValue run_cli = JS_GetPropertyStr(ctx, g2, "__wasiverse_main");
        JS_FreeValue(ctx, g2);
        if (JS_IsFunction(ctx, run_cli)) {
            JSValue res = JS_Call(ctx, run_cli, JS_UNDEFINED, 0, NULL);
            if (JS_IsException(res)) {
                print_exception(ctx);
                exit_code = 1;
            } else {
                int32_t code = 0;
                if (JS_IsNumber(res) && JS_ToInt32(ctx, &code, res) == 0) exit_code = code;
                JS_FreeValue(ctx, res);
                if (drain_event_loop(rt, ctx) != 0) exit_code = 1;
                if (rej_state.count > 0) {
                    if (rej_state.last_msg) fprintf(stderr, "%s\n", rej_state.last_msg);
                    if (exit_code == 0) exit_code = 1;
                }
                /* Check if async runner / bun:test updated process.exitCode */
                JSValue g3 = JS_GetGlobalObject(ctx);
                JSValue proc_obj = JS_GetPropertyStr(ctx, g3, "process");
                JSValue ec = JS_GetPropertyStr(ctx, proc_obj, "exitCode");
                int32_t pec = 0;
                if (JS_IsNumber(ec) && JS_ToInt32(ctx, &pec, ec) == 0 && pec != 0) exit_code = pec;
                JS_FreeValue(ctx, ec);
                JS_FreeValue(ctx, proc_obj);
                JS_FreeValue(ctx, g3);
            }
        }
        JS_FreeValue(ctx, run_cli);
    }

    free(rej_state.last_msg);
    JS_FreeContext(ctx);
    JS_FreeRuntime(rt);
    return exit_code;
}
