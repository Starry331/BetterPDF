// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import static org.bpdf.mobile.Core.obj;
import android.content.*;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import java.util.UUID;
import org.json.*;

// Metadata only. The system document provider owns each source and destination.
final class FileHistory {
  private static final int READ = Intent.FLAG_GRANT_READ_URI_PERMISSION;
  private final ContentResolver resolver;
  private final SharedPreferences prefs;

  FileHistory(Context context) {
    resolver = context.getContentResolver();
    prefs = context.getSharedPreferences("fileHistory", Context.MODE_PRIVATE);
  }

  boolean enabled() { return prefs.getBoolean("record", true); }
  void recording(boolean value) { prefs.edit().putBoolean("record", value).apply(); }
  boolean visible() { return prefs.getBoolean("visible", true); }
  void showRecent(boolean value) { prefs.edit().putBoolean("visible", value).apply(); }

  private JSONArray read(String key) {
    try { return new JSONArray(prefs.getString(key, "[]")); }
    catch (JSONException e) { return new JSONArray(); }
  }
  JSONArray recent() { return read("recent"); }
  JSONArray results() { return read("results"); }

  private void release(JSONObject row) {
    if (!row.optBoolean("grant")) return;
    try { resolver.releasePersistableUriPermission(Uri.parse(row.optString("uri")), READ); }
    catch (RuntimeException ignored) { /* Already revoked or provider removed. */ }
  }

  synchronized void opened(Uri uri, String name) {
    if (!enabled() || uri == null || !"content".equals(uri.getScheme())) return;
    boolean grant = false;
    try {
      resolver.takePersistableUriPermission(uri, READ);
      grant = true;
    } catch (RuntimeException ignored) { /* A temporary grant may still work. */ }
    JSONArray previous = recent(), next = new JSONArray();
    next.put(JSONObject.NULL);
    for (int i=0; i<previous.length(); i++) {
      JSONObject item = previous.optJSONObject(i);
      if (item == null) continue;
      if (uri.toString().equals(item.optString("uri"))) {
        grant |= item.optBoolean("grant");
      } else if (next.length()<12) next.put(item);
      else release(item);
    }
    try {
      next.put(0,obj("uri",uri.toString(),"name",name,"time",System.currentTimeMillis(),"grant",grant));
    } catch (JSONException impossible) { throw new AssertionError(impossible); }
    prefs.edit().putString("recent", next.toString()).apply();
  }

  synchronized void remove(String uri, boolean all) {
    JSONArray previous = recent(), kept = new JSONArray();
    for (int i=0; i<previous.length(); i++) {
      JSONObject item = previous.optJSONObject(i);
      if (item == null) continue;
      if (uri == null || uri.equals(item.optString("uri"))) release(item);
      else kept.put(item);
    }
    SharedPreferences.Editor edit = prefs.edit();
    if (all) edit.remove("results");
    if (kept.length() == 0) edit.remove("recent");
    else edit.putString("recent", kept.toString());
    edit.apply();
  }

  synchronized String generated(String name, String operation, String output) {
    if (!enabled()) return null;
    String id = UUID.randomUUID().toString();
    JSONArray old = results(), rows = new JSONArray();
    rows.put(obj("id",id, "time",System.currentTimeMillis(), "source",name,
        "operation",operation, "output",output));
    for (int i=0; i<old.length() && rows.length()<50; i++) rows.put(old.opt(i));
    prefs.edit().putString("results",rows.toString()).apply();
    return id;
  }

  // Never turn opaque document IDs into invented filesystem paths.
  private String location(Uri uri) {
    String authority = uri.getAuthority();
    try {
      if ("com.android.externalstorage.documents".equals(authority)) {
        String id = DocumentsContract.getDocumentId(uri);
        if (id.startsWith("primary:")) return "内部存储/" + id.substring(8);
        if (id.contains(":")) return id.replace(':','/');
      }
      try (Cursor c = resolver.query(uri, new String[] {OpenableColumns.DISPLAY_NAME},null,null,null)) {
        if (c != null && c.moveToFirst() && c.getString(0) != null) {
          String file = c.getString(0);
          if ("com.android.providers.downloads.documents".equals(authority)) return "下载/" + file;
          return file + Words.get(" · 系统未提供完整路径");
        }
      }
    } catch (RuntimeException ignored) {}
    return Words.get("系统未提供完整路径");
  }

  void saved(String id, Uri destination) {
    if (id == null || !enabled()) return;
    String location = location(destination);
    synchronized (this) {
      JSONArray rows = results();
      for (int i=0; i<rows.length(); i++) {
        JSONObject row = rows.optJSONObject(i);
        if (row == null || !id.equals(row.optString("id"))) continue;
        try { row.put("location", location); }
        catch (JSONException impossible) { throw new AssertionError(impossible); }
        prefs.edit().putString("results",rows.toString()).apply();
        return;
      }
    }
  }
}
