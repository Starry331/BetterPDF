// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.graphics.*;
import android.os.Handler;
import android.os.Looper;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

final class Appearance {
  private final Main host;
  private final SharedPreferences prefs;
  private final Map<String,JSONObject> palettes = new LinkedHashMap<>();
  private final ExecutorService decoder = Executors.newSingleThreadExecutor();
  private final Handler main = new Handler(Looper.getMainLooper());
  private final ImageView background;
  private int generation;
  private String scene="", applied="";
  private boolean dark;
  private Bitmap art;
  private final String[] accents = {Words.get("跟随主题"),Words.get("蓝色"),Words.get("青绿"),Words.get("紫罗兰"),Words.get("玫瑰")};
  private final String[] lighting = {Words.get("随当地时间"),Words.get("日景"),Words.get("夜景")};

  Appearance(Main activity) {
    host=activity;
    prefs=activity.getSharedPreferences("appearance",Context.MODE_PRIVATE);
    background=new ImageView(host);
    background.setScaleType(ImageView.ScaleType.CENTER_CROP);
    background.setAlpha(.23f);
    host.frame.addView(background,0,new FrameLayout.LayoutParams(-1,-1));
    try(InputStream input=host.getAssets().open("themes.json");ByteArrayOutputStream bytes=new ByteArrayOutputStream()){
      Core.copy(input,bytes,32768);
      JSONArray list=new JSONArray(bytes.toString("UTF-8"));
      for(int i=0;i<list.length();i++){
        JSONObject entry=list.getJSONObject(i);
        palettes.put(entry.getString("id"),entry);
      }
    }catch(Exception e){ host.toast(Words.get("无法载入主题，已使用默认配色")); }
    refresh();
  }

  private int choice(String key,String[] values){
    return Math.min(values.length-1,Math.max(0,prefs.getInt(key,0)));
  }
  private boolean night(){
    int h=Calendar.getInstance().get(Calendar.HOUR_OF_DAY);
    int mode=choice("lighting",lighting);
    return mode==2 || (mode==0 && (h<6 || h>=18));
  }
  private static int parse(JSONObject p,String key){return Color.parseColor("#"+p.optString(key));}

  void refresh(){
    if(palettes.isEmpty())return;
    boolean systemDark=(host.getResources().getConfiguration().uiMode&Configuration.UI_MODE_NIGHT_MASK)==Configuration.UI_MODE_NIGHT_YES;
    String id=prefs.getString("id","system");
    JSONObject p=palettes.get(id);
    if(p==null)p=palettes.get(systemDark?"dark":"light");
    if(p==null)return;
    boolean night=night();
    int tone=choice("tone",accents);
    String key=p.optString("id")+night+tone;
    if(applied.equals(key))return;
    applied=key;
    dark=p.optBoolean("dark") || (p.optBoolean("scene") && night);
    JSONObject colors=dark&&!p.optBoolean("dark") ? palettes.get("dark"):p;
    host.BG=parse(colors,"bg");host.WHITE=parse(colors,"surface");host.INK=parse(colors,"ink");
    host.MUTED=dark?0xffc1ccd9:0xff49566b;
    host.SOFT=dark?0xff33445e:0xffe6edff;
    int[] tones=dark ? new int[]{0,0xff95b9ff,0xff69dfc9,0xffc8acff,0xffffacd0}
                     : new int[]{0,0xff255ac9,0xff00675b,0xff6741bc,0xffaa315e};
    host.BLUE=tone==0?parse(colors,"accent"):tones[tone];
    host.colors=dark ? new int[]{0xffc7adff,0xff98baff,0xff81dfc8,0xffffc483,0xffffaed4,0xff89ddff}
                     : new int[]{0xff6554d8,0xff285dc6,0xff047961,0xffaa520a,0xffb24171,0xff186c97};
    host.setTheme(dark?android.R.style.Theme_Material_NoActionBar:android.R.style.Theme_Material_Light_NoActionBar);
    host.frame.setSystemUiVisibility(dark?0:View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    host.getWindow().setStatusBarColor(host.BG);
    host.getWindow().setNavigationBarColor(host.BG);
    host.frame.setBackgroundColor(host.BG);
    String photo=p.optBoolean("scene")?p.optString("id")+(night?"-night":"-day"):"";
    if(!scene.equals(photo)){
      scene=photo;art=null;
      int ticket=++generation;
      background.setImageDrawable(null);
      if(!photo.isEmpty())decode(photo,1,bitmap->{
        if(ticket!=generation)return;
        art=bitmap;background.setImageBitmap(bitmap);
        if(host.heroView!=null)paintHero(host.heroView);
      });
    }
    if(host.doc==null&&!host.tools&&host.body!=null)host.home();
  }
  private final Runnable checkTime = new Runnable(){
    @Override public void run(){
      if(host.doc==null&&!host.tools)refresh();
      main.postDelayed(this,60000);
    }
  };
  void resume(){main.removeCallbacks(checkTime);checkTime.run();}
  void pause(){main.removeCallbacks(checkTime);}
  void close(){generation++;decoder.shutdownNow();main.removeCallbacksAndMessages(null);}
  private void decode(String photo,int sample,java.util.function.Consumer<Bitmap> receive){
    decoder.execute(()->{
      try(InputStream in=host.getAssets().open("themes/"+photo+".jpg")){
        BitmapFactory.Options opts=new BitmapFactory.Options();opts.inSampleSize=sample;
        Bitmap bitmap=BitmapFactory.decodeStream(in,null,opts);
        if(bitmap!=null)main.post(()->{if(!host.isDestroyed()&&!host.isFinishing())receive.accept(bitmap);});
      }catch(IOException ignored){/* Solid theme remains usable. */}
    });
  }
  void paintHero(View v){
    Bitmap image=art;
    Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
    v.setBackground(new android.graphics.drawable.Drawable(){
      @Override public void draw(Canvas c){
        RectF r=new RectF(getBounds());
        if(r.isEmpty())return;
        if(image!=null){
          BitmapShader shader=new BitmapShader(image,Shader.TileMode.CLAMP,Shader.TileMode.CLAMP);
          float scale=Math.max(r.width()/image.getWidth(),r.height()/image.getHeight());
          Matrix m=new Matrix();m.setScale(scale,scale);
          m.postTranslate((r.width()-scale*image.getWidth())/2,(r.height()-scale*image.getHeight())/2);
          shader.setLocalMatrix(m);paint.setShader(shader);
          c.drawRoundRect(r,host.dp(24),host.dp(24),paint);
        }
        int start=image==null?host.BLUE:0xca0a192f;
        int end=image==null?(dark?0xff35476a:0xff4c70f1):0x23071424;
        if(dark&&image==null)start=0xff243959;
        paint.setShader(new LinearGradient(0,0,r.width(),r.height(),start,end,Shader.TileMode.CLAMP));
        c.drawRoundRect(r,host.dp(24),host.dp(24),paint);
      }
      public void setAlpha(int a){paint.setAlpha(a);}
      public void setColorFilter(ColorFilter f){paint.setColorFilter(f);}
      public int getOpacity(){return PixelFormat.TRANSLUCENT;}
    });
  }
  private void choose(String setting,String[] values){
    new AlertDialog.Builder(host).setTitle(setting.equals("tone")?Words.get("强调色"):Words.get("风景光线"))
      .setSingleChoiceItems(values,choice(setting,values),(d,i)->{
        d.dismiss();prefs.edit().putInt(setting,i).apply();refresh();picker();
      }).setNegativeButton(Words.get("取消"),null).show();
  }
  void picker(){
    ScrollView scroll=new ScrollView(host);
    LinearLayout stack=host.stack(false);
    host.pad(stack,16,10);scroll.addView(stack);
    String selected=prefs.getString("id","system");
    AlertDialog dialog=new AlertDialog.Builder(host).setTitle(Words.get("个性化主题")).setView(scroll)
        .setPositiveButton(Words.get("完成"),null).create();
    stack.addView(host.button((selected.equals("system")?"✓  ":"")+Words.get("跟随系统"),false,()->{dialog.dismiss();select("system");}));
    LinearLayout row=null;int i=0;
    for(JSONObject p:palettes.values()){
      if(i++%2==0){row=host.stack(true);stack.addView(row);}else host.gap(row,10);
      String id=p.optString("id");
      LinearLayout card=host.stack(false);card.setGravity(Gravity.CENTER);
      host.pad(card,0,8);
      if(p.optBoolean("scene")){
        ImageView v=new ImageView(host);v.setScaleType(ImageView.ScaleType.CENTER_CROP);
        v.setBackground(host.shape(parse(p,"bg"),12));v.setClipToOutline(true);
        card.addView(v,-1,host.dp(72));
        decode(id+(night()?"-night":"-day"),8,bitmap->{if(dialog.isShowing())v.setImageBitmap(bitmap);});
      }else{
        TextView sample=host.text("Aa",20,parse(p,"ink"),true);
        sample.setGravity(Gravity.CENTER);sample.setBackground(host.shape(parse(p,"bg"),12));
        card.addView(sample,-1,host.dp(72));
      }
      host.gap(card,4);
      card.addView(host.text((selected.equals(id)?"✓  ":"")+Words.get(p.optString("zh")),14,host.INK,true));
      host.click(card,()->{dialog.dismiss();select(id);});
      host.flex(row,card);
    }
    stack.addView(host.button(Words.get("风景光线 · ")+lighting[choice("lighting",lighting)],false,()->{dialog.dismiss();choose("lighting",lighting);}));
    stack.addView(host.button(Words.get("强调色 · ")+accents[choice("tone",accents)],false,()->{dialog.dismiss();choose("tone",accents);}));
    dialog.show();
  }
  private void select(String id){prefs.edit().putString("id",id).apply();refresh();}
  void welcome(){if(!prefs.getBoolean("finished",false))tour();}
  void tour(){
    String[] titles={Words.get("打开第一份文档"),Words.get("搜索你要做的事"),Words.get("保留原件，导出副本")};
    String[] hints={Words.get("点「打开文档」选择 PDF、Word、Excel 或 PPT。双指可缩放 PDF，左右滑动翻页。"),
      Words.get("在首页搜索「去水印」「减小体积」或「扫描件」。选择工具和文件，确认操作范围。"),
      Words.get("完成后点「导出副本」并选择保存位置。首页可更换主题，随时重看教程。")};
    String[] icons={"file_pdf","text","extract"};
    LinearLayout content=host.stack(false);host.pad(content,24,20);
    ScrollView page=new ScrollView(host);page.addView(content);
    AlertDialog d=new AlertDialog.Builder(host).setView(page).setCancelable(false)
        .setNegativeButton(Words.get("跳过"),null).setNeutralButton(Words.get("上一步"),null).setPositiveButton(Words.get("下一步"),null).create();
    d.show();
    Runnable finish=()->{prefs.edit().putBoolean("finished",true).apply();d.dismiss();};
    int[] step={0};
    Runnable draw=()->{
      int i=step[0];content.removeAllViews();page.scrollTo(0,0);
      content.addView(host.text("Better PDF     "+(i+1)+" / 3",14,host.MUTED,true));host.gap(content,20);
      content.addView(host.button("简体中文 / English",false,()->{d.dismiss();Words.toggle(host);}));
      content.addView(host.mark(icons[i],host.BLUE),host.dp(60),host.dp(60));host.gap(content,18);
      content.addView(host.text(titles[i],21,host.INK,true));host.gap(content,12);
      content.addView(host.text(hints[i],16,host.MUTED,false));
      d.getButton(-1).setText(i==2?Words.get("开始使用"):Words.get("下一步"));
      d.getButton(-3).setVisibility(i>0?View.VISIBLE:View.GONE);
      host.enter(content,0);
    };
    d.getButton(-1).setOnClickListener(v->{if(step[0]==2)finish.run();else{step[0]++;draw.run();}});
    d.getButton(-2).setOnClickListener(v->finish.run());
    d.getButton(-3).setOnClickListener(v->{if(step[0]>0)step[0]--;draw.run();});draw.run();
  }
}
