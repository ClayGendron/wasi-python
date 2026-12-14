/* Canonical Host Door bridge for Perl 5.42 on wasm32-wasip1.
 *
 * Imports `wasiverse_host::call` and exports `host_alloc(i32) -> i32`, exposing
 * `Host::Door::call($bytes)` to Perl code via a `--wrap=perl_parse` hook so both
 * command (`perl.wasm`) and reactor (`perl-reactor.wasm`) builds carry it with
 * zero upstream Perl source patches.
 */
#include "EXTERN.h"
#include "perl.h"
#include "XSUB.h"

#include <stdint.h>
#include <stdlib.h>

__attribute__((import_module("wasiverse_host"), import_name("call")))
extern int32_t wasiverse_host_call(const uint8_t *req_ptr, uint32_t req_len,
                                   uint32_t *resp_ptr_out, uint32_t *resp_len_out);

__attribute__((export_name("host_alloc")))
void *host_alloc(uint32_t len) {
    return malloc(len ? (size_t)len : 1u);
}

static XS(XS_Host__Door_call) {
    dXSARGS;
    if (items != 1) {
        croak("Usage: Host::Door::call($bytes)");
    }
    STRLEN req_len = 0;
    const char *req_ptr = SvPVbyte(ST(0), req_len);
    uint32_t resp_ptr = 0;
    uint32_t resp_len = 0;
    int32_t rc = wasiverse_host_call((const uint8_t *)req_ptr, (uint32_t)req_len,
                                     &resp_ptr, &resp_len);
    if (rc == 0) {
        SV *out = newSVpvn((const char *)(uintptr_t)resp_ptr, (STRLEN)resp_len);
        if (resp_ptr != 0) {
            free((void *)(uintptr_t)resp_ptr);
        }
        ST(0) = sv_2mortal(out);
        XSRETURN(1);
    }
    if (rc == -1) {
        croak("Host::Door::call: no host door configured in the sandbox");
    }
    if (rc == -2) {
        croak("Host::Door::call: host door rejected or failed the request");
    }
    croak("Host::Door::call: unexpected host door status %d", (int)rc);
}

static XSINIT_t saved_xsinit = NULL;

static void wasiverse_xsinit_trampoline(pTHX) {
    if (saved_xsinit != NULL) {
        saved_xsinit(aTHX);
    }
    newXS("Host::Door::call", XS_Host__Door_call, "wasiverse-host-door.c");
}

extern int __real_perl_parse(PerlInterpreter *my_perl, XSINIT_t xsinit, int argc, char **argv,
                             char **env);

int __wrap_perl_parse(PerlInterpreter *my_perl, XSINIT_t xsinit, int argc, char **argv,
                      char **env) {
    saved_xsinit = xsinit;
    return __real_perl_parse(my_perl, wasiverse_xsinit_trampoline, argc, argv, env);
}
