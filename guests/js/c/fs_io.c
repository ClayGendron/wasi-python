/* WASI preview1 filesystem, stdio, env, clock, random_get, and poll_oneoff timer bindings for guests/js. */
#include "quickjs.h"
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <wasi/api.h>

extern char **environ;

static ssize_t write_all_fd(int fd, const uint8_t *buf, size_t len) {
    size_t done = 0;
    while (done < len) {
        ssize_t n = write(fd, buf + done, len - done);
        if (n < 0) {
            if (errno == EINTR) continue;
            return -1;
        }
        if (n == 0) break;
        done += (size_t)n;
    }
    return (ssize_t)done;
}

static JSValue throw_errno(JSContext *ctx, const char *op, const char *path, int e) {
    JSValue err = JS_NewError(ctx);
    char msg[512];
    snprintf(msg, sizeof(msg), "%s '%s': %s", op, path ? path : "", strerror(e));
    JS_SetPropertyStr(ctx, err, "message", JS_NewString(ctx, msg));
    const char *code = "EIO";
    if (e == ENOENT) code = "ENOENT";
    else if (e == EEXIST) code = "EEXIST";
    else if (e == EISDIR) code = "EISDIR";
    else if (e == ENOTDIR) code = "ENOTDIR";
    else if (e == EROFS) code = "EROFS";
    else if (e == EACCES) code = "EACCES";
    else if (e == EPERM) code = "EPERM";
    else if (e == ENOTEMPTY) code = "ENOTEMPTY";
    JS_SetPropertyStr(ctx, err, "code", JS_NewString(ctx, code));
    return JS_Throw(ctx, err);
}

static JSValue js_io_write(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t fd = 1;
    if (argc < 2 || JS_ToInt32(ctx, &fd, argv[0]) != 0) return JS_UNDEFINED;
    size_t offset = 0, byte_len = 0, bpe = 0;
    JSValue ab = JS_GetTypedArrayBuffer(ctx, argv[1], &offset, &byte_len, &bpe);
    if (!JS_IsException(ab)) {
        size_t ab_size = 0;
        uint8_t *p = JS_GetArrayBuffer(ctx, &ab_size, ab);
        JS_FreeValue(ctx, ab);
        if (p != NULL && byte_len > 0) {
            (void)write_all_fd(fd, p + offset, byte_len);
        }
        return JS_NewInt32(ctx, (int32_t)byte_len);
    }
    JS_FreeValue(ctx, JS_GetException(ctx));
    size_t len = 0;
    const char *s = JS_ToCStringLen(ctx, &len, argv[1]);
    if (s != NULL) {
        if (len > 0) (void)write_all_fd(fd, (const uint8_t *)s, len);
        JS_FreeCString(ctx, s);
    }
    return JS_NewInt32(ctx, (int32_t)len);
}

static JSValue js_read_stdin(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val; (void)argc; (void)argv;
    size_t cap = 4096, len = 0;
    uint8_t *buf = (uint8_t *)malloc(cap);
    if (!buf) return JS_ThrowOutOfMemory(ctx);
    for (;;) {
        if (len == cap) {
            cap *= 2;
            uint8_t *nb = (uint8_t *)realloc(buf, cap);
            if (!nb) { free(buf); return JS_ThrowOutOfMemory(ctx); }
            buf = nb;
        }
        ssize_t n = read(STDIN_FILENO, buf + len, cap - len);
        if (n <= 0) break;
        len += (size_t)n;
    }
    JSValue arr = JS_NewUint8ArrayCopy(ctx, buf, len);
    free(buf);
    return arr;
}

/* One read of standard input, of at most argv[0] bytes, as a read(2) gives it: fewer bytes
 * than asked is not the end, and none is. */
static JSValue js_read_stdin_some(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int64_t want = 0;
    if (argc < 1 || JS_ToInt64(ctx, &want, argv[0]) < 0) return JS_EXCEPTION;
    static const uint8_t none = 0;
    if (want <= 0) return JS_NewUint8ArrayCopy(ctx, &none, 0);
    if (want > (1 << 24)) want = 1 << 24;
    uint8_t *buf = (uint8_t *)malloc((size_t)want);
    if (!buf) return JS_ThrowOutOfMemory(ctx);
    ssize_t n;
    do {
        n = read(STDIN_FILENO, buf, (size_t)want);
    } while (n < 0 && errno == EINTR);
    if (n < 0) {
        int e = errno;
        free(buf);
        return throw_errno(ctx, "read", "0", e);
    }
    JSValue arr = JS_NewUint8ArrayCopy(ctx, buf, (size_t)n);
    free(buf);
    return arr;
}

static JSValue js_fs_read(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    int fd = open(path, O_RDONLY);
    if (fd < 0) {
        int e = errno;
        JSValue ex = throw_errno(ctx, "open", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    size_t cap = 4096, len = 0;
    uint8_t *buf = (uint8_t *)malloc(cap);
    if (!buf) { close(fd); JS_FreeCString(ctx, path); return JS_ThrowOutOfMemory(ctx); }
    for (;;) {
        if (len == cap) {
            cap *= 2;
            uint8_t *nb = (uint8_t *)realloc(buf, cap);
            if (!nb) { free(buf); close(fd); JS_FreeCString(ctx, path); return JS_ThrowOutOfMemory(ctx); }
            buf = nb;
        }
        ssize_t n = read(fd, buf + len, cap - len);
        if (n < 0) {
            int e = errno;
            free(buf); close(fd);
            JSValue ex = throw_errno(ctx, "read", path, e);
            JS_FreeCString(ctx, path);
            return ex;
        }
        if (n == 0) break;
        len += (size_t)n;
    }
    close(fd);
    JS_FreeCString(ctx, path);
    JSValue arr = JS_NewUint8ArrayCopy(ctx, buf, len);
    free(buf);
    return arr;
}

static JSValue js_fs_write(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 2) return JS_ThrowTypeError(ctx, "path and data required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    int append = argc >= 3 && JS_ToBool(ctx, argv[2]) > 0;
    int flags = O_WRONLY | O_CREAT | (append ? O_APPEND : O_TRUNC);
    int fd = open(path, flags, 0666);
    if (fd < 0) {
        int e = errno;
        JSValue ex = throw_errno(ctx, "open", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    size_t offset = 0, byte_len = 0, bpe = 0;
    JSValue ab = JS_GetTypedArrayBuffer(ctx, argv[1], &offset, &byte_len, &bpe);
    ssize_t written = 0;
    if (!JS_IsException(ab)) {
        size_t ab_size = 0;
        uint8_t *p = JS_GetArrayBuffer(ctx, &ab_size, ab);
        if (p != NULL && byte_len > 0) written = write_all_fd(fd, p + offset, byte_len);
        JS_FreeValue(ctx, ab);
    } else {
        JS_FreeValue(ctx, JS_GetException(ctx));
        size_t slen = 0;
        const char *s = JS_ToCStringLen(ctx, &slen, argv[1]);
        if (s != NULL) {
            if (slen > 0) written = write_all_fd(fd, (const uint8_t *)s, slen);
            JS_FreeCString(ctx, s);
        }
    }
    int e = errno;
    close(fd);
    if (written < 0) {
        JSValue ex = throw_errno(ctx, "write", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    return JS_NewInt64(ctx, (int64_t)written);
}

static JSValue js_fs_stat(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    struct stat st;
    int use_lstat = argc >= 2 && JS_ToBool(ctx, argv[1]) > 0;
    int rc = use_lstat ? lstat(path, &st) : stat(path, &st);
    if (rc != 0) {
        int e = errno;
        JSValue ex = throw_errno(ctx, "stat", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    JSValue obj = JS_NewObject(ctx);
    JS_SetPropertyStr(ctx, obj, "size", JS_NewInt64(ctx, (int64_t)st.st_size));
    JS_SetPropertyStr(ctx, obj, "isFile", JS_NewBool(ctx, S_ISREG(st.st_mode)));
    JS_SetPropertyStr(ctx, obj, "isDirectory", JS_NewBool(ctx, S_ISDIR(st.st_mode)));
    JS_SetPropertyStr(ctx, obj, "isSymbolicLink", JS_NewBool(ctx, S_ISLNK(st.st_mode)));
    JS_SetPropertyStr(ctx, obj, "mtimeMs", JS_NewFloat64(ctx, (double)st.st_mtim.tv_sec * 1000.0 + (double)st.st_mtim.tv_nsec / 1e6));
    return obj;
}

static JSValue js_fs_readdir(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    DIR *d = opendir(path);
    if (!d) {
        int e = errno;
        JSValue ex = throw_errno(ctx, "readdir", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    JSValue arr = JS_NewArray(ctx);
    uint32_t idx = 0;
    struct dirent *ent;
    while ((ent = readdir(d)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) continue;
        JS_SetPropertyUint32(ctx, arr, idx++, JS_NewString(ctx, ent->d_name));
    }
    closedir(d);
    return arr;
}

static JSValue js_fs_mkdir(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    int rc = mkdir(path, 0777);
    int e = errno;
    if (rc != 0) {
        JSValue ex = throw_errno(ctx, "mkdir", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    return JS_UNDEFINED;
}

static JSValue js_fs_unlink(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    int rc = unlink(path);
    int e = errno;
    if (rc != 0) {
        JSValue ex = throw_errno(ctx, "unlink", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    return JS_UNDEFINED;
}

static JSValue js_fs_rmdir(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "path required");
    const char *path = JS_ToCString(ctx, argv[0]);
    if (!path) return JS_EXCEPTION;
    int rc = rmdir(path);
    int e = errno;
    if (rc != 0) {
        JSValue ex = throw_errno(ctx, "rmdir", path, e);
        JS_FreeCString(ctx, path);
        return ex;
    }
    JS_FreeCString(ctx, path);
    return JS_UNDEFINED;
}

static JSValue js_fs_rename(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 2) return JS_ThrowTypeError(ctx, "old and new paths required");
    const char *a = JS_ToCString(ctx, argv[0]);
    const char *b = JS_ToCString(ctx, argv[1]);
    if (!a || !b) {
        if (a) JS_FreeCString(ctx, a);
        if (b) JS_FreeCString(ctx, b);
        return JS_EXCEPTION;
    }
    int rc = rename(a, b);
    int e = errno;
    JS_FreeCString(ctx, a);
    JS_FreeCString(ctx, b);
    if (rc != 0) return throw_errno(ctx, "rename", "", e);
    return JS_UNDEFINED;
}

static JSValue js_proc_env(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val; (void)argc; (void)argv;
    JSValue obj = JS_NewObject(ctx);
    if (environ != NULL) {
        for (char **p = environ; *p != NULL; p++) {
            const char *eq = strchr(*p, '=');
            if (!eq) continue;
            size_t klen = (size_t)(eq - *p);
            char *k = (char *)malloc(klen + 1);
            if (!k) continue;
            memcpy(k, *p, klen);
            k[klen] = '\0';
            JS_SetPropertyStr(ctx, obj, k, JS_NewString(ctx, eq + 1));
            free(k);
        }
    }
    return obj;
}

static JSValue js_proc_cwd(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val; (void)argc; (void)argv;
    char buf[PATH_MAX];
    if (getcwd(buf, sizeof(buf)) != NULL) return JS_NewString(ctx, buf);
    return JS_NewString(ctx, "/");
}

static JSValue js_proc_chdir(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    if (argc < 1) return JS_ThrowTypeError(ctx, "dir required");
    const char *dir = JS_ToCString(ctx, argv[0]);
    if (!dir) return JS_EXCEPTION;
    int rc = chdir(dir);
    int e = errno;
    if (rc != 0) {
        JSValue ex = throw_errno(ctx, "chdir", dir, e);
        JS_FreeCString(ctx, dir);
        return ex;
    }
    JS_FreeCString(ctx, dir);
    return JS_UNDEFINED;
}

static JSValue js_proc_exit(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t code = 0;
    if (argc >= 1) JS_ToInt32(ctx, &code, argv[0]);
    __wasi_proc_exit((__wasi_exitcode_t)(code & 0xff));
    return JS_UNDEFINED;
}

static JSValue js_wasi_random_bytes(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    int32_t n = 0;
    if (argc < 1 || JS_ToInt32(ctx, &n, argv[0]) != 0 || n < 0 || n > 65536) {
        return JS_ThrowRangeError(ctx, "randomBytes length must be between 0 and 65536");
    }
    uint8_t *buf = (uint8_t *)malloc(n ? (size_t)n : 1u);
    if (!buf) return JS_ThrowOutOfMemory(ctx);
    if (n > 0) {
        __wasi_errno_t err = __wasi_random_get(buf, (__wasi_size_t)n);
        if (err != 0) {
            free(buf);
            return JS_ThrowPlainError(ctx, "WASI random_get failed (%d)", (int)err);
        }
    }
    JSValue arr = JS_NewUint8ArrayCopy(ctx, buf, (size_t)n);
    free(buf);
    return arr;
}

static JSValue js_wasi_now_ms(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val; (void)argc; (void)argv;
    __wasi_timestamp_t ts = 0;
    (void)__wasi_clock_time_get(__WASI_CLOCKID_REALTIME, 1000, &ts);
    return JS_NewFloat64(ctx, (double)ts / 1e6);
}

/* Added to every monotonic reading. Zero in a run. A session started from a snapshot sets it so
 * that its clock goes on from the snapshot's last reading: each instance's monotonic clock starts
 * near zero, and the program's heap holds readings from the instance the snapshot was taken in. */
__wasi_timestamp_t wasiverse_js_monotonic_offset = 0;

static JSValue js_wasi_mono_ns(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val; (void)argc; (void)argv;
    __wasi_timestamp_t ts = 0;
    (void)__wasi_clock_time_get(__WASI_CLOCKID_MONOTONIC, 1000, &ts);
    return JS_NewBigInt64(ctx, (int64_t)(ts + wasiverse_js_monotonic_offset));
}

/* Zero-Asyncify sleep using WASI poll_oneoff on the monotonic clock. */
static JSValue js_wasi_sleep_ms(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv) {
    (void)this_val;
    double ms = 0.0;
    if (argc >= 1) JS_ToFloat64(ctx, &ms, argv[0]);
    if (!isfinite(ms) || ms <= 0.0) return JS_UNDEFINED;
    if (ms > 86400000.0) ms = 86400000.0;
    __wasi_subscription_t sub;
    memset(&sub, 0, sizeof(sub));
    sub.userdata = 1;
    sub.u.tag = __WASI_EVENTTYPE_CLOCK;
    sub.u.u.clock.id = __WASI_CLOCKID_MONOTONIC;
    sub.u.u.clock.timeout = (__wasi_timestamp_t)(ms * 1e6);
    sub.u.u.clock.precision = 1000;
    sub.u.u.clock.flags = 0;
    __wasi_event_t ev;
    __wasi_size_t nev = 0;
    (void)__wasi_poll_oneoff(&sub, &ev, 1, &nev);
    return JS_UNDEFINED;
}

void wasiverse_register_wasi_io(JSContext *ctx, JSValue global) {
    JS_SetPropertyStr(ctx, global, "__io_write", JS_NewCFunction(ctx, js_io_write, "__io_write", 2));
    JS_SetPropertyStr(ctx, global, "__read_stdin", JS_NewCFunction(ctx, js_read_stdin, "__read_stdin", 0));
    JS_SetPropertyStr(ctx, global, "__read_stdin_some", JS_NewCFunction(ctx, js_read_stdin_some, "__read_stdin_some", 1));
    JS_SetPropertyStr(ctx, global, "__fs_read", JS_NewCFunction(ctx, js_fs_read, "__fs_read", 1));
    JS_SetPropertyStr(ctx, global, "__fs_write", JS_NewCFunction(ctx, js_fs_write, "__fs_write", 3));
    JS_SetPropertyStr(ctx, global, "__fs_stat", JS_NewCFunction(ctx, js_fs_stat, "__fs_stat", 2));
    JS_SetPropertyStr(ctx, global, "__fs_readdir", JS_NewCFunction(ctx, js_fs_readdir, "__fs_readdir", 1));
    JS_SetPropertyStr(ctx, global, "__fs_mkdir", JS_NewCFunction(ctx, js_fs_mkdir, "__fs_mkdir", 1));
    JS_SetPropertyStr(ctx, global, "__fs_unlink", JS_NewCFunction(ctx, js_fs_unlink, "__fs_unlink", 1));
    JS_SetPropertyStr(ctx, global, "__fs_rmdir", JS_NewCFunction(ctx, js_fs_rmdir, "__fs_rmdir", 1));
    JS_SetPropertyStr(ctx, global, "__fs_rename", JS_NewCFunction(ctx, js_fs_rename, "__fs_rename", 2));
    JS_SetPropertyStr(ctx, global, "__proc_env", JS_NewCFunction(ctx, js_proc_env, "__proc_env", 0));
    JS_SetPropertyStr(ctx, global, "__proc_cwd", JS_NewCFunction(ctx, js_proc_cwd, "__proc_cwd", 0));
    JS_SetPropertyStr(ctx, global, "__proc_chdir", JS_NewCFunction(ctx, js_proc_chdir, "__proc_chdir", 1));
    JS_SetPropertyStr(ctx, global, "__proc_exit", JS_NewCFunction(ctx, js_proc_exit, "__proc_exit", 1));
    JS_SetPropertyStr(ctx, global, "__wasi_random_bytes", JS_NewCFunction(ctx, js_wasi_random_bytes, "__wasi_random_bytes", 1));
    JS_SetPropertyStr(ctx, global, "__wasi_now_ms", JS_NewCFunction(ctx, js_wasi_now_ms, "__wasi_now_ms", 0));
    JS_SetPropertyStr(ctx, global, "__wasi_mono_ns", JS_NewCFunction(ctx, js_wasi_mono_ns, "__wasi_mono_ns", 0));
    JS_SetPropertyStr(ctx, global, "__wasi_sleep_ms", JS_NewCFunction(ctx, js_wasi_sleep_ms, "__wasi_sleep_ms", 1));
}
