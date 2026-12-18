/* SPDX-License-Identifier: BSD-3-Clause */
#ifndef AMALGAM_DISPATCH_H
#define AMALGAM_DISPATCH_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Service ids: index = capability id from graft.h. */
#define AM_SVC_SCHEDULER  0u
#define AM_SVC_IPC        1u
#define AM_SVC_MEMORY     2u
#define AM_SVC_VFS        3u
#define AM_SVC_DEVICE     4u
#define AM_SVC_SECURITY   5u
#define AM_SVC_POWER      6u
#define AM_SVC_TIME       7u
#define AM_SVC_NETWORK    8u
#define AM_SVC_USERSPACE  9u
#define AM_SVC_IOKIT      10u
#define AM_SVC_DYLD       11u
#define AM_SVC_DEBUG      12u
#define AM_SVC_COUNT      13u

/* Uniform call shape implemented by every backend. */
typedef uint32_t (*am_service_call)(uint8_t op, uint32_t arg);

/* Ops are service-local; the same number means different things per service. */
#define AM_OP_SUBMIT     0u /* scheduler: arg = id << 2 | class */
#define AM_OP_TICK       1u
#define AM_OP_PENDING    2u

#define AM_OP_SEND       0u /* IPC / network */
#define AM_OP_RECV       1u
#define AM_OP_SEND_PKT   0u
#define AM_OP_RECV_PKT   1u

#define AM_OP_ALLOC      0u /* memory */
#define AM_OP_FREE       1u

#define AM_OP_WRITE      0u /* VFS */
#define AM_OP_READ       1u
#define AM_OP_LEN        2u

#define AM_OP_SET        0u /* power */
#define AM_OP_GET        1u

#define AM_OP_ADVANCE    0u /* time */
#define AM_OP_NOW        1u

#define AM_OP_CHECK      0u /* security */
#define AM_OP_SPAWN      0u /* userspace */
#define AM_OP_COUNT      1u
#define AM_OP_PROBE      0u /* IOKit */
#define AM_OP_DEVICES    1u
#define AM_OP_LOAD       0u /* dyld */
#define AM_OP_LOG        0u /* debug */
#define AM_OP_READ_PORT  0u /* device */

#ifdef __cplusplus
}
#endif

#endif /* AMALGAM_DISPATCH_H */
