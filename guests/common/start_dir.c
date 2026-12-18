/* The working directory a call names, entered by the guest as its first act.
 *
 * WASI preview1 has no current directory. wasi-libc keeps one in the guest's own memory, starts
 * it at "/", and makes every relative name absolute before it calls the host, so the host cannot
 * enter a directory for the guest. The host sets PWD to the directory the call names, and every
 * program built here enters it before its own code runs:
 *
 *   - PWD absent, or not an absolute path: nothing happens and no file call is made.
 *   - PWD is "/": wasi-libc's starting value is put back, with no file call. chdir("/") would
 *     fail when nothing is granted at "/", and an instance from an image may hold the making
 *     call's directory.
 *   - Otherwise: chdir(PWD), whose one stat of the directory is the check. On failure the guest
 *     writes one line to standard error and exits with status 125 before the program runs; it
 *     never falls back to "/", where a relative write or delete would land in a folder the
 *     caller did not name.
 *
 * The step is the function wasiverse_enter_start_dir. Compiled with
 * -DWASIVERSE_START_DIR_CONSTRUCTOR, this file is instead the constructor that calls it before
 * main(), for a command module; a reactor calls the function at its run entry, once, and a
 * session's first turn calls wasiverse_start_dir_status, which returns the failure instead.
 *
 * On WASI 0.2 the host supplies the starting directory and this file goes away. */

#ifdef WASIVERSE_START_DIR_CONSTRUCTOR

void wasiverse_enter_start_dir(void);

__attribute__((constructor)) static void wasiverse_start_dir_constructor(void)
{
    wasiverse_enter_start_dir();
}

#else

#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* wasi-libc's working directory: "/" at start, replaced by chdir with a copy it allocates and
 * frees the one before. Its meaning is that of wasi-libc's chdir.c and getcwd.c. */
extern char *__wasilibc_cwd;

static void write_all(const char *text)
{
    size_t left = strlen(text);
    while (left > 0) {
        ssize_t n = write(2, text, left);
        if (n <= 0)
            return;
        text += n;
        left -= (size_t)n;
    }
}

static void restore_root(void)
{
    if (strcmp(__wasilibc_cwd, "/") == 0)
        return;
    char *root = strdup("/");
    if (root == NULL)
        _Exit(125);
    free(__wasilibc_cwd);
    __wasilibc_cwd = root;
}

void wasiverse_enter_start_dir(void)
{
    const char *pwd = getenv("PWD");
    if (pwd == NULL || pwd[0] != '/')
        return;
    if (pwd[1] == '\0') {
        restore_root();
        return;
    }
    if (chdir(pwd) == 0)
        return;
    const char *reason = strerror(errno);
    write_all("wasiverse: cannot enter working directory ");
    write_all(pwd);
    write_all(": ");
    write_all(reason);
    write_all("\n");
    _Exit(125);
}

/* The same step for a session, taken at its first turn: it returns 0, or 125 after the same one
 * line, and the turn ends the session with that status. A session cannot exit from its first turn
 * as a command exits before main, since the host still runs the session's close. */
int wasiverse_start_dir_status(void)
{
    const char *pwd = getenv("PWD");
    if (pwd == NULL || pwd[0] != '/')
        return 0;
    if (pwd[1] == '\0') {
        if (strcmp(__wasilibc_cwd, "/") != 0) {
            char *root = strdup("/");
            if (root == NULL)
                return 125;
            free(__wasilibc_cwd);
            __wasilibc_cwd = root;
        }
        return 0;
    }
    if (chdir(pwd) == 0)
        return 0;
    const char *reason = strerror(errno);
    write_all("wasiverse: cannot enter working directory ");
    write_all(pwd);
    write_all(": ");
    write_all(reason);
    write_all("\n");
    return 125;
}

#endif
