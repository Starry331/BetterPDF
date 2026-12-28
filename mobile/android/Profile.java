// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.net.Uri;
import android.text.TextUtils;
import android.text.format.DateUtils;
import android.util.AtomicFile;
import android.view.*;
import android.widget.*;
import java.io.*;
import org.json.*;

final class Profile {
  static final int PHOTO = 4;
  private final Main host;
  final FileHistory history;
  private final AtomicFile avatarFile;
  private Bitmap avatar;
  private final SharedPreferences prefs;
  private Dialog dialog;
  private boolean expanded;

  Profile(Main host) {
    this.host = host;
    prefs = host.getSharedPreferences("profile", Context.MODE_PRIVATE);
    history = new FileHistory(host);
    avatarFile = new AtomicFile(new File(host.getNoBackupFilesDir(), "profile.jpg"));
    host.worker.execute(() -> {
      try (InputStream in = avatarFile.openRead()) {
        Bitmap image = BitmapFactory.decodeStream(in);
        host.runOnUiThread(() -> {
          if (host.isDestroyed()) return;
          avatar = image;
          if (homeAvatar != null) homeAvatar.invalidate();
        });
      } catch (IOException ignored) {}
    });
  }

  private String size(JSONObject r,String key) {
    return android.text.format.Formatter.formatFileSize(host,r.optLong(key));
  }
  private void storage(boolean clear){
    host.worker.execute(()->{
      try {
        JSONObject r=Core.call(host,Core.obj("op","storage","clearCache",clear));
        host.runOnUiThread(()->{
          if(dialog==null||!dialog.isShowing())return;
          LinearLayout content=panel(Words.get("本机存储"),true);
          content.addView(host.text(Words.get("预览和识别缓存"),16,host.INK,true));
          TextView clean=host.button(Words.get("清理缓存"),false,()->storage(true));
          clean.setEnabled(r.optLong("cacheBytes")>0);
          content.addView(host.text(size(r,"cacheBytes"),15,host.MUTED,false));
          content.addView(clean);
          content.addView(host.text(Words.get("输入草稿"),16,host.INK,true));
          content.addView(host.text(r.optInt("drafts")+" · "+size(r,"draftBytes"),15,host.MUTED,false));
          content.addView(host.button(Words.get("清除未应用的输入草稿"),false,()->InputRecord.clear(host,()->storage(false))));
          content.addView(host.text(Words.get("自动恢复副本"),16,host.INK,true));
          content.addView(host.text(r.optInt("recoveries")+" · "+size(r,"recoveryBytes"),15,host.MUTED,false));
          content.addView(host.text(Words.get("清理缓存保留原件与草稿。恢复副本请在主页单独管理。"),13,host.MUTED,false));
        });
      } catch(Exception e) {host.runOnUiThread(()->host.toast(Words.get("无法读取本机存储")));}
    });
  }
  private View homeAvatar;

  private View portrait(int size) {
    View view = new View(host) {
      final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
      final RectF box = new RectF();
      @Override protected void onDraw(Canvas c) {
        float r = Math.min(getWidth(),getHeight())/2f;
        if (avatar == null) {
          paint.setColor(host.BLUE);
          c.drawCircle(r,r*.78f,r*.29f,paint);
          box.set(r*.45f,r*1.15f,r*1.55f,r*2.04f);
          c.drawOval(box,paint);
        } else {
          float scale = 2*r/Math.min(avatar.getWidth(),avatar.getHeight());
          float w=avatar.getWidth()*scale/2, h=avatar.getHeight()*scale/2;
          box.set(r-w,r-h,r+w,r+h);
          c.drawBitmap(avatar,null,box,paint);
        }
      }
    };
    view.setLayoutParams(new LinearLayout.LayoutParams(host.dp(size),host.dp(size)));
    view.setBackground(host.shape(host.SOFT,size));
    view.setClipToOutline(true);
    return view;
  }

  View button() {
    homeAvatar = portrait(44);
    homeAvatar.setContentDescription(Words.get("我的"));
    host.click(homeAvatar,this::show);
    return homeAvatar;
  }

  private void choosePhoto() {
    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE).setType("image/*");
    host.startActivityForResult(intent,PHOTO);
  }

  void setPhoto(Uri uri) {
    host.worker.execute(() -> {
      try {
        Bitmap bitmap = null;
        if (uri == null) avatarFile.delete();
        else {
          ImageDecoder.Source source = ImageDecoder.createSource(host.getContentResolver(),uri);
          bitmap = ImageDecoder.decodeBitmap(source,(decoder,info,src) -> {
            int w = info.getSize().getWidth(), h = info.getSize().getHeight();
            if (w<=0 || h<=0 || (long)w*h>120000000L) throw new IllegalArgumentException();
            float scale = Math.min(1f,512f/Math.max(w,h));
            decoder.setTargetSize(Math.max(1,Math.round(w*scale)), Math.max(1,Math.round(h*scale)));
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
          });
          FileOutputStream out = avatarFile.startWrite();
          try {
            if (!bitmap.compress(Bitmap.CompressFormat.JPEG,88,out)) throw new IOException();
            avatarFile.finishWrite(out);
          } catch (Exception e) {
            avatarFile.failWrite(out);
            throw e;
          }
        }
        Bitmap next = bitmap;
        host.runOnUiThread(() -> {
          if (host.isDestroyed()) return;
          avatar=next;
          if (homeAvatar!=null) homeAvatar.invalidate();
          if (dialog!=null && dialog.isShowing()) show();
        });
      } catch (Exception e) {
        host.runOnUiThread(() -> host.toast(Words.get("头像未更改，请选择其他图片")));
      }
    });
  }

  void close() {
    if (dialog!=null) dialog.dismiss();
    dialog=null;
  }

  private LinearLayout panel(String title,boolean back) {
    close();
    dialog = new Dialog(host,android.R.style.Theme_Material_NoActionBar);
    LinearLayout container=host.stack(false);
    container.setBackgroundColor(host.BG);
    container.setOnApplyWindowInsetsListener((v,insets)->{
      v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),
          insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());
      return insets;
    });
    LinearLayout nav=host.stack(true);
    host.pad(nav,16,12);
    if(back){
      nav.addView(host.button(Words.get("‹ 我的"),false,this::show));
      host.gap(nav,12);
      dialog.setOnCancelListener(d->show());
    }
    host.flex(nav,host.text(title,back?19:25,host.INK,true));
    nav.addView(host.button(Words.get("完成"),false,this::close));
    container.addView(nav);
    ScrollView scroll=new ScrollView(host);
    LinearLayout content=host.stack(false);
    host.pad(content,16,8);
    scroll.addView(content);
    container.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
    dialog.setContentView(container);
    dialog.show();
    Window window=dialog.getWindow();
    window.setLayout(-1,-1);
    window.getDecorView().setSystemUiVisibility(host.frame.getSystemUiVisibility());
    window.setStatusBarColor(host.BG);
    window.setNavigationBarColor(host.BG);
    host.enter(content,0);
    return content;
  }

  private LinearLayout card(LinearLayout parent) {
    LinearLayout card=host.stack(false);
    card.setBackground(host.shape(host.WHITE,18));
    parent.addView(card);
    host.gap(parent,16);
    return card;
  }

  private void menu(LinearLayout parent,String name,String icon,int color,Runnable go) {
    host.row(parent,icon,color,name,"",go);
  }

  String[] shortcuts() {
    java.util.Set<String> ids = new java.util.LinkedHashSet<>();
    String defaults = "compress,to_docx,merge,to_xlsx";
    for (String id : (prefs.getString("quickTools","") + "," + defaults).split(",")) {
      if (host.catalog.containsKey(id)) ids.add(id);
      if (ids.size() == 4) break;
    }
    return ids.toArray(new String[0]);
  }

  private void customize() {
    LinearLayout content = panel(Words.get("常用工具"),true);
    content.addView(host.text(Words.get("选择首页的四个快捷入口，重复选择可交换位置。"),14,host.MUTED,false));
    host.gap(content,16);
    LinearLayout slots = card(content);
    String[] selected = shortcuts();
    String[] ids = host.catalog.keySet().toArray(new String[0]);
    String[] names = new String[ids.length];
    for (int n=0;n<ids.length;n++) names[n] = host.catalog.get(ids[n]).optString(1);
    for (int n=0;n<selected.length;n++) {
      final int index = n;
      menu(slots, (n+1)+"   "+host.catalog.get(selected[n]).optString(1), selected[n], host.colors[n],
          () -> host.options(Words.get("选择工具"),names,i -> {
            for (int j=0;j<selected.length;j++)
              if (selected[j].equals(ids[i])) selected[j] = selected[index];
            selected[index] = ids[i];
            prefs.edit().putString("quickTools",TextUtils.join(",",selected)).apply();
            host.home();
            customize();
          }));
    }
    content.addView(host.button(Words.get("恢复默认顺序"),false,() -> {
      prefs.edit().remove("quickTools").apply();
      host.home();
      customize();
    }));
  }

  void show() {
    LinearLayout content=panel(Words.get("我的"),false);
    LinearLayout identity=card(content), header=host.stack(true);
    host.pad(header,16,16);
    header.addView(portrait(72));
    host.gap(header,16);
    LinearLayout title=host.stack(false);
    title.addView(host.text(prefs.getString("name",Words.get("我的工作区")),18,host.INK,true));
    host.gap(title,4);
    title.addView(host.text(Words.get("更换头像"),14,host.MUTED,false));
    host.flex(header,title);
    host.click(header,this::choosePhoto);
    identity.addView(header);
    if (avatar!=null) identity.addView(host.button(Words.get("恢复默认头像"),false,()->setPhoto(null)));
    LinearLayout files=card(content);
    menu(files,Words.get("历史记录"),"text",host.colors[1],()->activity(false));
    menu(files,Words.get("处理记录与保存路径"),"extract",host.colors[2],()->activity(true));
    menu(files,Words.get("恢复自动保存"),"repair",host.colors[3],()->{close();host.recoveryList();});
    LinearLayout options=card(content);
    menu(options,Words.get("设置"),"resize",host.BLUE,this::settings);
    menu(options,Words.get("自定义常用工具"),"merge",host.colors[2],this::customize);
    menu(options,Words.get("个性化"),"images_pdf",host.colors[4],()->{close();host.appearance.picker();});
    menu(options,Words.get("新手教程"),"to_epub",host.colors[0],()->{close();host.appearance.tour();});
    menu(options,Words.get("本机存储与草稿"),"compress",host.BLUE,()->storage(false));
    content.addView(host.button(Words.get("清空全部记录"),false,()->confirm(true,this::show)));
    host.gap(content,12);
    content.addView(host.text(Words.get("头像和记录仅保存在本机。可在设置中关闭记录。"),13,host.MUTED,false));
  }

  private void switchRow(LinearLayout card,String name,boolean checked,
                         java.util.function.Consumer<Boolean> change) {
    Switch button = new Switch(host);
    button.setText(name);
    button.setTextColor(host.INK);
    button.setTextSize(16);
    button.setChecked(checked);
    host.pad(button,16,15);
    button.setOnCheckedChangeListener((v,value)->change.accept(value));
    card.addView(button);
  }

  private void settings() {
    LinearLayout content=panel(Words.get("设置"),true);
    content.addView(host.button("简体中文 / English",false,()->{close();Words.toggle(host);}));
    LinearLayout switches=card(content);
    menu(switches,Words.get("本机昵称"),"text",host.BLUE,() -> host.ask(Words.get("本机昵称"),Words.get("最多 24 个字"),prefs.getString("name",""),false,v -> {
      String name = v.trim();
      if (name.codePointCount(0,name.length())>24) { host.toast(Words.get("昵称最多 24 个字")); return; }
      prefs.edit().putString("name",name.isEmpty()?null:name).apply();
    }));
    if (prefs.contains("name")) menu(switches,Words.get("恢复默认昵称"),"repair",host.MUTED,() -> { prefs.edit().remove("name").apply(); settings(); });
    switchRow(switches,Words.get("记录打开和处理历史"),history.enabled(),history::recording);
    switchRow(switches,Words.get("首页显示最近打开"),history.visible(),value->{history.showRecent(value);host.home();});
    content.addView(host.text(Words.get("关闭记录后，已有记录保留，不再新增文件名和保存位置。自动保存仍会保护未完成的编辑。"),14,host.MUTED,false));
    host.gap(content,28);
    content.addView(host.text("Better PDF   ·   "+host.installedVersion()+"   ·   AGPL-3.0",13,host.MUTED,false));
  }

  private void forget(String uri,boolean all,Runnable done) {
    host.worker.execute(()->{
      history.remove(uri,all);
      host.runOnUiThread(()->{
        if(host.isDestroyed())return;
        if(host.doc==null && !host.tools) host.home();
        if(dialog!=null && dialog.isShowing() && done!=null)done.run();
      });
    });
  }

  private void confirm(boolean all,Runnable done) {
    new AlertDialog.Builder(host).setTitle(all?Words.get("清空全部记录？"):Words.get("清空最近打开？"))
        .setMessage(Words.get("只移除本机记录。原文件、导出文件、自动保存副本和头像都会保留。"))
        .setNegativeButton(Words.get("取消"),null).setPositiveButton(Words.get("清空"),(d,w)->forget(null,all,done)).show();
  }

  private String time(JSONObject row) {
    return DateUtils.formatDateTime(host,row.optLong("time"),
        DateUtils.FORMAT_SHOW_DATE|DateUtils.FORMAT_SHOW_TIME|DateUtils.FORMAT_ABBREV_MONTH);
  }

  void home(LinearLayout content) {
    if(!history.visible())return;
    JSONArray rows=history.recent();
    if(rows.length()==0)return;
    LinearLayout header=host.stack(true);
    host.flex(header,host.text(Words.get("最近打开"),19,host.INK,true));
    header.addView(host.button(Words.get("清空记录"),false,()->confirm(false,null)));
    content.addView(header);
    host.gap(content,10);
    LinearLayout list=card(content);
    recent(list,rows,expanded?12:3);
    if(rows.length()>3) list.addView(host.button(expanded?Words.get("收起"):Words.get("查看全部（")+rows.length()+"）",
        false,()->{expanded=!expanded;host.home();}));
  }

  private void recent(LinearLayout list, JSONArray rows,int limit) {
    for(int i=0;i<Math.min(limit,rows.length());i++) {
      JSONObject row=rows.optJSONObject(i);
      if (row==null)continue;
      String uri=row.optString("uri");
      String name=row.optString("name");
      LinearLayout line=host.stack(true), info=host.stack(false);
      host.pad(info,15,11);
      TextView file=host.text(name,16,host.INK,true);
      file.setSingleLine();
      file.setEllipsize(TextUtils.TruncateAt.MIDDLE);
      info.addView(file);
      info.addView(host.text(time(row),12,host.MUTED,false));
      host.click(info,()->{close();host.reopen(Uri.parse(uri));});
      host.flex(line,info);
      TextView remove=host.button("×",false,()->forget(uri,false,()->activity(false)));
      remove.setContentDescription(Words.get("从最近打开移除 ")+name);
      line.addView(remove,host.dp(48),host.dp(48));
      list.addView(line);
    }
  }

  private void activity(boolean processed) {
    LinearLayout content=panel(Words.get("历史记录"),true);
    LinearLayout tabs=host.stack(true);
    host.flex(tabs,host.button(Words.get("最近打开"),!processed,()->activity(false)));
    host.gap(tabs,8);
    host.flex(tabs,host.button(Words.get("处理记录"),processed,()->activity(true)));
    content.addView(tabs);
    host.gap(content,14);
    JSONArray rows=processed?history.results():history.recent();
    if(rows.length()==0){
      content.addView(host.text(processed?Words.get("暂无处理记录"):Words.get("暂无打开记录"),16,host.MUTED,false));
    }else{
      LinearLayout list=card(content);
      if (!processed) recent(list,rows,12);
      else for(int i=0;i<rows.length();i++){
        JSONObject row=rows.optJSONObject(i);
        if(row==null)continue;
        LinearLayout result=host.stack(false);
        host.pad(result,16,14);
        result.addView(host.text(row.optString("operation")+"   ·   "+time(row),15,host.INK,true));
        result.addView(host.text(row.optString("source"),15,host.INK,false));
        String detail = row.has("location") ? Words.get("已保存 · ")+row.optString("location")
            : row.optString("output")+Words.get("\n已生成 · 未确认保存位置");
        TextView destination=host.text(detail,14,host.MUTED,false);
        destination.setTextIsSelectable(true);
        result.addView(destination);
        list.addView(result);
      }
    }
    host.gap(content,16);
    content.addView(host.button(Words.get("清空全部记录"),false,()->confirm(true,()->activity(processed))));
  }
}
