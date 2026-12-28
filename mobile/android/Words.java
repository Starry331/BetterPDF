// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import android.content.Context;
import java.io.*;
import org.json.JSONObject;

/** Translate interface strings only. Never run substitutions over document text. */
final class Words {
  private static volatile JSONObject translations;
  static void load(Main host) {
    if(!host.getSharedPreferences("profile",Context.MODE_PRIVATE).getBoolean("interfaceEnglish",false)){
      translations=null;return;
    }
    try(InputStream in=host.getAssets().open("en.json");ByteArrayOutputStream bytes=new ByteArrayOutputStream()){
      Core.copy(in,bytes,256*1024);
      translations=new JSONObject(bytes.toString("UTF-8"));
    } catch(Exception e){translations=null;}
  }
  static String get(String label){
    JSONObject db=translations;
    return db==null||label==null?label:db.optString(label,label);
  }
  // The location of a draft must survive a language change.
  static String key(String hint){
    for(String label:new String[]{"编辑内容","单行文字","连续编辑，每段一行","输入批注","高亮本页匹配文字"})
      if(hint.equals(get(label)))return label;
    String prefix=get("单元格 ");
    return hint.startsWith(prefix)?"单元格 "+hint.substring(prefix.length()):hint;
  }
  static void toggle(Main host){
    host.getSharedPreferences("profile",Context.MODE_PRIVATE).edit().putBoolean("interfaceEnglish",translations==null).apply();
    host.recreate();
  }
}
