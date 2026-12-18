// iOS SDKs without sys/random.h. MuPDF 1.28.6 requests 44 bytes here.
#pragma once
#include <stdlib.h>
static inline int bpdf_getentropy(void *bytes, size_t count) {
    arc4random_buf(bytes, count);
    return 0;
}
#define getentropy bpdf_getentropy
