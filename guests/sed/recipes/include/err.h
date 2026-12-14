#ifndef WASIVERSE_SED_ERR_H
#define WASIVERSE_SED_ERR_H

#include <stdarg.h>

void err(int eval, const char *fmt, ...) __attribute__((__noreturn__));
void errc(int eval, int code, const char *fmt, ...) __attribute__((__noreturn__));
void errx(int eval, const char *fmt, ...) __attribute__((__noreturn__));
void warn(const char *fmt, ...);
void warnx(const char *fmt, ...);

#endif
