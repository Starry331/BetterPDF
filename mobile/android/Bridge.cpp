// SPDX-License-Identifier: AGPL-3.0-only
#include <jni.h>

#include <cstdlib>
#include <cstring>
#include <vector>
extern "C" {
#include "../ios/Bridge.h"
}
// JSON uses standard UTF-8, including non-BMP characters. Do not use modified JNI UTF-8.
extern "C" JNIEXPORT jbyteArray JNICALL Java_org_bpdf_mobile_Core_dispatch(JNIEnv* env, jclass,
                                                                           jbyteArray input,
                                                                           jboolean cancel) {
  jsize count = env->GetArrayLength(input);
  if (count > 262144) return nullptr;
  std::vector<jbyte> bytes(count + 1);
  env->GetByteArrayRegion(input, 0, count, bytes.data());
  if (env->ExceptionCheck()) return nullptr;
  auto* json = reinterpret_cast<const char*>(bytes.data());
  if (cancel) {
    bpdf_cancel(json);
    return nullptr;
  }
  char* out = bpdf_request(json);
  if (!out) return nullptr;
  auto n = strlen(out);
  auto result = n <= 16 * 1024 * 1024 ? env->NewByteArray(n) : nullptr;
  if (result) env->SetByteArrayRegion(result, 0, n, reinterpret_cast<jbyte*>(out));
  bpdf_free(out);
  return result;
}
