/* SPDX-License-Identifier: GPL-3.0-only */
#ifndef AMALGAM_GRAFT_H
#define AMALGAM_GRAFT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define AM_GRAFT_MAGIC 0x414D4746u /* "AMGF" */
#define AM_GRAFT_ABI   1u

#define AM_GRAFT_MAX_NAME 16u
#define AM_GRAFT_MAX_CAPS 16u

#define AM_GRAFT_LANG_RUST 0u
#define AM_GRAFT_LANG_C    1u

#define AM_GRAFT_LICENSE_GPL2     0u
#define AM_GRAFT_LICENSE_GPL3     1u
#define AM_GRAFT_LICENSE_APSL2    2u
#define AM_GRAFT_LICENSE_BSD2     3u
#define AM_GRAFT_LICENSE_MIT      4u
#define AM_GRAFT_LICENSE_MPL2     5u
#define AM_GRAFT_LICENSE_APACHE2  6u
#define AM_GRAFT_LICENSE_CUSTOM   7u

#define AM_CAP_SCHEDULER 0u
#define AM_CAP_IPC       1u
#define AM_CAP_MEMORY    2u
#define AM_CAP_VFS       3u
#define AM_CAP_DEVICE    4u
#define AM_CAP_SECURITY  5u
#define AM_CAP_POWER     6u
#define AM_CAP_TIME      7u
#define AM_CAP_NETWORK   8u
#define AM_CAP_USERSPACE 9u
#define AM_CAP_IOKIT     10u
#define AM_CAP_DYLD      11u
#define AM_CAP_DEBUG     12u

#define AM_CLASS_BACKGROUND 0u
#define AM_CLASS_UTILITY    1u
#define AM_CLASS_STANDARD   2u
#define AM_CLASS_INTERACTIVE 3u

#define AM_GRAFT_FLAG_SMP_SAFE   (1u << 0)
#define AM_GRAFT_FLAG_ROOT_DOMAIN (1u << 1)

typedef struct {
    uint8_t  cap;
    uint8_t  class;
    uint16_t flags;
    uint32_t impl_id;
} am_graft_cap_t;

typedef struct {
    uint32_t magic;
    uint16_t abi;
    uint8_t  lang;
    uint8_t  license;
    uint8_t  caps_len;
    uint8_t  reserved[3];
    uint32_t impl_id;
    char     name[AM_GRAFT_MAX_NAME];
    am_graft_cap_t caps[AM_GRAFT_MAX_CAPS];
} am_graft_t;

/* Keep the C and Rust sides from drifting apart. */
_Static_assert(sizeof(am_graft_cap_t) == 8, "am_graft_cap_t layout changed");
_Static_assert(sizeof(am_graft_t) == 160, "am_graft_t layout changed");
_Static_assert(offsetof(am_graft_t, impl_id) == 12, "impl_id offset changed");
_Static_assert(offsetof(am_graft_t, name) == 16, "name offset changed");
_Static_assert(offsetof(am_graft_t, caps) == 32, "caps offset changed");

#ifdef __cplusplus
}
#endif

#endif /* AMALGAM_GRAFT_H */
