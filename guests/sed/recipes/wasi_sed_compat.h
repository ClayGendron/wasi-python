#ifndef WASIVERSE_SED_COMPAT_H
#define WASIVERSE_SED_COMPAT_H

#include <regex.h>
#include <stddef.h>
#include <sys/stat.h>
#include <unistd.h>

#ifndef ALLPERMS
#define ALLPERMS 07777
#endif
#ifndef DEFFILEMODE
#define DEFFILEMODE 0666
#endif

#ifndef REG_STARTEND
#define REG_STARTEND 0x4000
#endif

#ifndef REG_ENHANCED
#define REG_ENHANCED 0
#endif

#ifndef _POSIX2_LINE_MAX
#define _POSIX2_LINE_MAX 2048
#endif

#ifndef TIOCGWINSZ
#define TIOCGWINSZ 0x5413
struct winsize {
    unsigned short ws_row;
    unsigned short ws_col;
    unsigned short ws_xpixel;
    unsigned short ws_ypixel;
};
#endif

int wasiverse_sed_regexec(const regex_t *preg, const char *string, size_t nmatch,
                          regmatch_t pmatch[], int eflags);
int wasiverse_sed_fchown(int fd, uid_t owner, gid_t group);
int wasiverse_sed_fchmod(int fd, mode_t mode);

static inline const char *getprogname(void) {
    return "sed";
}

#define regexec wasiverse_sed_regexec
#define fchown wasiverse_sed_fchown
#define fchmod wasiverse_sed_fchmod

#endif
