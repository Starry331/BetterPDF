// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;
import static org.bpdf.mobile.Core.obj;
import android.app.AlertDialog;
import android.text.*;
import android.widget.*;
import java.util.concurrent.*;
import org.json.*;

// Disk writes never block the UI or queue behind a conversion.
final class InputRecord {
  private static final ExecutorService io=Executors.newSingleThreadExecutor();
  private final Main h;
  private final String source,location,original,session;
  private final long revision;
  private final TextView status;
  private final EditText input;
  private int version;
  private String token;
  private Runnable pending;
  private boolean ready;

  InputRecord(Main h,String location,String original,EditText input,TextView status){
    this.h=h;this.location=location;this.original=original;this.input=input;this.status=status;
    source=h.typingSource;session=h.doc.optString("documentId");revision=h.doc.optLong("revision");
    if(source.isEmpty() || h.doc.optBoolean("guest") || h.doc.optBoolean("hosting") ||
        location.startsWith("高亮")){status.setText("本次输入不暂存");return;}
    input.setEnabled(false);
    io.execute(()->{
      try{
        JSONObject prior=send("load",null);
        h.runOnUiThread(()->{
          if(!input.isAttachedToWindow() || h.isFinishing())return;
          if(prior.has("text")&&!prior.optString("text").equals(input.getText().toString())){
            new AlertDialog.Builder(h).setTitle(prior.optBoolean("changed")?"原文或修订有变化，请核对":"上次未应用的输入")
                .setMessage("原文  "+original+"\n草稿  "+prior.optString("text"))
                .setPositiveButton("恢复到输入框",(d,w)->{input.setText(prior.optString("text"));resume();})
                .setNegativeButton("放弃草稿",(d,w)->{resume();save(null);})
                .setNeutralButton("稍后",(d,w)->h.dismissDock()).setCancelable(false).show();
          }else resume();
        });
      }catch(Exception e){h.runOnUiThread(()->{resume();status.setText("无法读取草稿");});}
    });
  }
  private void resume(){
    ready=true;input.setEnabled(true);input.setSelection(input.length());input.requestFocus();
    input.post(()->h.getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(input,0));
    input.addTextChangedListener(new TextWatcher(){
      public void beforeTextChanged(CharSequence s,int a,int b,int c){}
      public void onTextChanged(CharSequence s,int a,int b,int c){}
      public void afterTextChanged(Editable s){
        if(pending!=null)input.removeCallbacks(pending);
        status.setText("输入中…");
        pending=()->{String text=input.getText().toString();save(original.equals(text)?null:text);};
        input.postDelayed(pending,250);
      }
    });
  }
  private JSONObject send(String action,String text)throws Exception{
    JSONObject request=obj("op","typing","source",source,"session",session,"location",location,"original",original,
        "revision",revision,"action",action,"token",token,"text",text);
    JSONObject r=Core.call(h,request);
    token=r.has("token")?r.optString("token"):null;
    return r;
  }
  void flush(){if(pending!=null)pending.run();}
  void save(String text){
    if(!ready)return;
    if(pending!=null){input.removeCallbacks(pending);pending=null;}
    int n=++version;
    io.execute(()->{
      try{
        send(text==null?"drop":"save",text);
        h.runOnUiThread(()->{if(n==version)status.setText(text==null?"":"草稿已保存到本机");});
      }catch(Exception e){
        h.runOnUiThread(()->{if(n==version){status.setText("草稿写入失败，请勿关闭");h.toast("草稿写入失败");}});
      }
    });
  }
  static void clear(Main h){
    new AlertDialog.Builder(h).setTitle("删除所有输入草稿？").setMessage("历史和已应用的修改将保留。")
      .setNegativeButton("取消",null).setPositiveButton("删除",(d,w)->io.execute(()->{
        try{Core.call(h,obj("op","typing","action","clear"));h.runOnUiThread(()->h.toast("输入草稿已清除"));}
        catch(Exception e){h.runOnUiThread(()->h.toast("清除失败"));}
      })).show();
  }
}
