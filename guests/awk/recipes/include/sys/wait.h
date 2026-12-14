#ifndef WASIVERSE_AWK_SYS_WAIT_H
#define WASIVERSE_AWK_SYS_WAIT_H

#define WIFEXITED(s) (((s) & 0x7f) == 0)
#define WEXITSTATUS(s) (((s) >> 8) & 0xff)
#define WIFSIGNALED(s) (((signed char)(((s) & 0x7f) + 1) >> 1) > 0)
#define WTERMSIG(s) ((s) & 0x7f)

#endif
