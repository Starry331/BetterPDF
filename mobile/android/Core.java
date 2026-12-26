// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;
import android.content.Context;
import android.system.Os;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.json.*;

public final class Core {
  private static native byte[] dispatch(byte[] input, boolean cancel);
  static {
    System.loadLibrary("betterpdf");
  }
  private static boolean ready;
  public static synchronized void init(Context c) throws Exception {
    if (ready)
      return;
    File dir = new File(c.getCacheDir(), "workspace");
    if (!dir.isDirectory() && !dir.mkdir())
      throw new IOException("无法创建工作目录");
    // An earlier process may have been killed without releasing its private scratch files.
    for (File f : Objects.requireNonNull(dir.listFiles())) clear(f);
    Os.setenv("TMPDIR", dir.getPath(), true);
    Os.setenv("TESSDATA_PREFIX", new File(c.getFilesDir(), "ocr").getPath(), true);
    ready = true;
  }
  private static void clear(File f) {
    if (!java.nio.file.Files.isSymbolicLink(f.toPath()) && f.isDirectory()) {
      File[] files = f.listFiles();
      if (files != null)
        for (File entry : files) clear(entry);
    }
    f.delete();
  }
  static void models(Context c) throws Exception {
    File dir = new File(c.getFilesDir(), "ocr");
    dir.mkdirs();
    for (String name : c.getAssets().list("tessdata")) {
      File target = new File(dir, name);
      if (target.exists())
        continue;
      File tmp = File.createTempFile("ocr", ".tmp", dir);
      try (InputStream in = c.getAssets().open("tessdata/" + name);
          OutputStream out = new FileOutputStream(tmp)) {
        copy(in, out, 16000000);
      }
      Os.rename(tmp.getPath(), target.getPath());
    }
  }
  static void copy(InputStream in, OutputStream out, long limit) throws IOException {
    copy(in, out, limit, () -> false);
  }
  static void copy(InputStream in, OutputStream out, long limit,
      java.util.function.BooleanSupplier canceled) throws IOException {
    byte[] buf = new byte[65536];
    int n;
    while ((n = in.read(buf)) != -1) {
      if (canceled.getAsBoolean())
        throw new IOException("CANCELLED");
      if (Thread.currentThread().isInterrupted())
        throw new InterruptedIOException();
      if ((limit -= n) < 0)
        throw new IOException("文件超出处理上限");
      out.write(buf, 0, n);
    }
  }
  static JSONObject obj(Object... fields) {
    JSONObject o = new JSONObject();
    try {
      for (int i = 0; i < fields.length; i += 2) o.put((String) fields[i], fields[i + 1]);
    } catch (JSONException e) {
      throw new IllegalArgumentException(e);
    }
    return o;
  }
  public static JSONObject call(Context c, JSONObject args) throws Exception {
    init(c);
    args.put("recoveryRoot", new File(c.getNoBackupFilesDir(),"recovery").getPath());
    if (!args.has("requestId"))
      args.put("requestId", UUID.randomUUID().toString());
    if (args.optString("kind").matches("ocr|to_.*"))
      models(c);
    byte[] result = dispatch(args.toString().getBytes(StandardCharsets.UTF_8), false);
    if (result == null)
      throw new IOException("内容过长，请缩小操作范围");
    JSONObject response = new JSONObject(new String(result, StandardCharsets.UTF_8));
    if (response.has("error"))
      throw new IOException(response.getString("error"));
    return response;
  }
  public static void cancel(String id) {
    dispatch(id.getBytes(StandardCharsets.UTF_8), true);
  }
}
