#include <errno.h>
#include <regex.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#undef regexec
#undef fchown
#undef fchmod

#ifndef REG_STARTEND
#define REG_STARTEND 0x4000
#endif

void err(int eval, const char *fmt, ...) {
    int saved = errno;
    va_list ap;
    fputs("sed: ", stderr);
    if (fmt != NULL) {
        va_start(ap, fmt);
        vfprintf(stderr, fmt, ap);
        va_end(ap);
        fputs(": ", stderr);
    }
    fprintf(stderr, "%s\n", strerror(saved));
    exit(eval);
}

void errc(int eval, int code, const char *fmt, ...) {
    va_list ap;
    fputs("sed: ", stderr);
    if (fmt != NULL) {
        va_start(ap, fmt);
        vfprintf(stderr, fmt, ap);
        va_end(ap);
        fputs(": ", stderr);
    }
    fprintf(stderr, "%s\n", strerror(code));
    exit(eval);
}

void errx(int eval, const char *fmt, ...) {
    va_list ap;
    fputs("sed: ", stderr);
    if (fmt != NULL) {
        va_start(ap, fmt);
        vfprintf(stderr, fmt, ap);
        va_end(ap);
    }
    fputc('\n', stderr);
    exit(eval);
}

void warn(const char *fmt, ...) {
    int saved = errno;
    va_list ap;
    fputs("sed: ", stderr);
    if (fmt != NULL) {
        va_start(ap, fmt);
        vfprintf(stderr, fmt, ap);
        va_end(ap);
        fputs(": ", stderr);
    }
    fprintf(stderr, "%s\n", strerror(saved));
}

void warnx(const char *fmt, ...) {
    va_list ap;
    fputs("sed: ", stderr);
    if (fmt != NULL) {
        va_start(ap, fmt);
        vfprintf(stderr, fmt, ap);
        va_end(ap);
    }
    fputc('\n', stderr);
}

int wasiverse_sed_regexec(const regex_t *preg, const char *string, size_t nmatch,
                          regmatch_t pmatch[], int eflags) {
    if ((eflags & REG_STARTEND) == 0 || pmatch == NULL) {
        return regexec(preg, string, nmatch, pmatch, eflags & ~REG_STARTEND);
    }
    regoff_t start = pmatch[0].rm_so;
    regoff_t stop = pmatch[0].rm_eo;
    if (start < 0 || stop < start) {
        return REG_NOMATCH;
    }
    size_t slice_len = (size_t)(stop - start);
    char *copy = (char *)malloc(slice_len + 1);
    if (copy == NULL) {
        return REG_ESPACE;
    }
    memcpy(copy, string + start, slice_len);
    copy[slice_len] = '\0';
    int rc = regexec(preg, copy, nmatch, pmatch, eflags & ~REG_STARTEND);
    free(copy);
    if (rc == 0) {
        for (size_t i = 0; i < nmatch; i++) {
            if (pmatch[i].rm_so != -1) {
                pmatch[i].rm_so += start;
            }
            if (pmatch[i].rm_eo != -1) {
                pmatch[i].rm_eo += start;
            }
        }
    }
    return rc;
}

int wasiverse_sed_fchown(int fd, uid_t owner, gid_t group) {
    (void)fd;
    (void)owner;
    (void)group;
    return 0;
}

int wasiverse_sed_fchmod(int fd, mode_t mode) {
    (void)fd;
    (void)mode;
    return 0;
}
