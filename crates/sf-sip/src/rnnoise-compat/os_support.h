/*
 * Fehlt im Release-Archiv von RNNoise 0.2 (stammt aus Opus), wird aber
 * von vec.h (ohne SSE) und vec_neon.h (ARM) eingebunden. Nur das, was
 * diese Dateien brauchen.
 */
#ifndef SFSIP_RNNOISE_OS_SUPPORT_H
#define SFSIP_RNNOISE_OS_SUPPORT_H

#include <string.h>

#define OPUS_CLEAR(dst, n) (memset((dst), 0, (n) * sizeof(*(dst))))
#define OPUS_COPY(dst, src, n) (memcpy((dst), (src), (n) * sizeof(*(dst))))
#define OPUS_MOVE(dst, src, n) (memmove((dst), (src), (n) * sizeof(*(dst))))

#endif
