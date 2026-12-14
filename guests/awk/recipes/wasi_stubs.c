#include <errno.h>
#include <stdio.h>

int system(const char *cmd) {
    (void)cmd;
    fputs("awk: system() is not available in the sandbox\n", stderr);
    errno = ENOSYS;
    return -1;
}

FILE *popen(const char *cmd, const char *mode) {
    (void)cmd;
    (void)mode;
    fputs("awk: popen()/command pipes are not available in the sandbox\n", stderr);
    errno = ENOSYS;
    return NULL;
}

int pclose(FILE *fp) {
    (void)fp;
    errno = ENOSYS;
    return -1;
}
