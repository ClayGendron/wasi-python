#ifndef WASIVERSE_SED_SYS_CDEFS_H
#define WASIVERSE_SED_SYS_CDEFS_H

#ifndef __dead2
#define __dead2 __attribute__((__noreturn__))
#endif
#ifndef __unused
#define __unused __attribute__((__unused__))
#endif
#ifndef __FBSDID
#define __FBSDID(s)
#endif
#ifndef __SCCSID
#define __SCCSID(s)
#endif
#ifndef __COPYRIGHT
#define __COPYRIGHT(s)
#endif
#ifndef __unreachable
#define __unreachable() __builtin_unreachable()
#endif

#endif
