/* SPDX-License-Identifier: GPL-3.0-only */
/*
 * A C personality proving the ABI language boundary: this file declares a
 * FreeBSD-shaped graft using only the public header. Amalgam reads the
 * descriptor; it does not copy or compile FreeBSD source.
 */
#include "amalgam/dispatch.h"
#include "amalgam/graft.h"

_Static_assert(AM_SVC_COUNT == 13, "service count drifted from the Rust carrier");

static const am_graft_t freebsd_graft = {
    .magic = AM_GRAFT_MAGIC,
    .abi = AM_GRAFT_ABI,
    .lang = AM_GRAFT_LANG_C,
    .license = AM_GRAFT_LICENSE_BSD2,
    .caps_len = 3u,
    .reserved = {0u, 0u, 0u},
    .impl_id = 0x3000u,
    .name = "freebsd",
    .caps = {
        [0] = {
            .cap = AM_CAP_USERSPACE,
            .class = AM_CLASS_STANDARD,
            .flags = AM_GRAFT_FLAG_SMP_SAFE,
            .impl_id = 0x3002u,
        },
        [1] = {
            .cap = AM_CAP_NETWORK,
            .class = AM_CLASS_INTERACTIVE,
            .flags = AM_GRAFT_FLAG_SMP_SAFE,
            .impl_id = 0x3001u,
        },
        [2] = {
            .cap = AM_CAP_VFS,
            .class = AM_CLASS_STANDARD,
            .flags = AM_GRAFT_FLAG_SMP_SAFE,
            .impl_id = 0x3003u,
        },
    },
};

const am_graft_t *am_graft_descriptor(void)
{
    return &freebsd_graft;
}
