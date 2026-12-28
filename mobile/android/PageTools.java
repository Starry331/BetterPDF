// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import static org.bpdf.mobile.Core.obj;
import android.app.AlertDialog;
import android.graphics.*;
import android.text.InputType;
import android.util.Base64;
import android.view.*;
import android.widget.*;
import java.util.*;
import org.json.*;

final class PageTools {
  final Main h;
  final int count;
  final LinkedHashSet<Integer> selected = new LinkedHashSet<>();
  PageTools(Main host) {
    h = host;
    count = h.doc.optInt("pages");
    selected.add(h.page + 1);
  }
  void open(int start) {
    JSONObject q = obj("op","page_grid","documentId",h.doc.optString("documentId"),
        "revision",h.doc.optLong("revision"),"page",start);
    h.execute(() -> h.send(q), r -> grid(start, r.optJSONArray("images")));
  }

  void grid(int start, JSONArray images) {
    LinearLayout body=h.stack(false);
    h.pad(body,14,10);
    ScrollView scroll=new ScrollView(h);
    scroll.addView(body);
    AlertDialog dialog=new AlertDialog.Builder(h).setTitle(Words.get("选择页面")).setView(scroll)
        .setNegativeButton(Words.get("取消"),null).setPositiveButton(Words.get("处理"),null).create();
    Map<Integer,TextView> cells=new LinkedHashMap<>();
    Runnable update=()->{
      for (TextView v:cells.values()) {v.setText(Words.get("第 ")+v.getTag()+Words.get(" 页"));v.setBackgroundColor(h.BG);}
      int i=0;
      for (int n:selected) {
        ++i;
        TextView v=cells.get(n);
        if(v!=null){v.setText(Words.get("第 ")+n+Words.get(" 页  ✓")+i);v.setBackgroundColor(h.SOFT);}
      }
      Button go=dialog.getButton(AlertDialog.BUTTON_POSITIVE);
      go.setText(Words.get("处理 ")+selected.size()+Words.get(" 页"));go.setEnabled(!selected.isEmpty());
    };
    LinearLayout bar=h.stack(true);
    if(start>0)bar.addView(h.button(Words.get("上一组"),false,()->{dialog.dismiss();open(start-12);}));
    h.flex(bar,h.text("  "+(start+1)+"–"+Math.min(count,start+12)+" / "+count,13,h.MUTED,false));
    if(start+12<count)bar.addView(h.button(Words.get("下一组"),false,()->{dialog.dismiss();open(start+12);}));
    body.addView(bar);
    LinearLayout row=null;
    for (int i=0;i<12 && i+start<count;++i) {
      int n=start+i+1;
      if(i%3==0){row=h.stack(true);h.gap(body,6);body.addView(row);}
      TextView cell=h.text("",12,h.INK,true);
      cell.setTag(n);
      cell.setGravity(Gravity.CENTER);
      byte[] bytes=Base64.decode(images.optString(i),Base64.DEFAULT);
      Bitmap bitmap=BitmapFactory.decodeByteArray(bytes,0,bytes.length);
      if(bitmap!=null){
        android.graphics.drawable.BitmapDrawable thumb=new android.graphics.drawable.BitmapDrawable(h.getResources(),bitmap);
        float f=Math.min(h.dp(72)/ (float)bitmap.getWidth(),h.dp(88)/(float)bitmap.getHeight());
        thumb.setBounds(0,0,(int)(bitmap.getWidth()*f),(int)(bitmap.getHeight()*f));
        cell.setCompoundDrawables(null,thumb,null,null);
      }
      cell.setMinHeight(h.dp(105));
      cell.setOnClickListener(v->{if(!selected.remove(n))selected.add(n);update.run();});
      cells.put(n,cell);
      h.flex(row,cell);h.gap(row,3);
    }
    LinearLayout actions=h.stack(true);h.gap(body,10);
    h.flex(actions,h.button(Words.get("全选"),false,()->{for(int i=1;i<=count;i++)selected.add(i);update.run();}));
    h.flex(actions,h.button(Words.get("清空"),false,()->{selected.clear();update.run();}));
    body.addView(actions);
    body.addView(h.text(Words.get("按选择顺序提取或导出，保留原件"),13,h.MUTED,false));
    dialog.show();update.run();
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
      String[] labels={Words.get("提取为 PDF"),Words.get("导出图片 ZIP"),Words.get("顺时针旋转 90°"),Words.get("删除所选页面")};
      h.options(Words.get("处理 ")+selected.size()+Words.get(" 页"),Arrays.copyOf(labels,selected.size()==count?3:4),i->{
        dialog.dismiss();
        h.export(new String[]{"batch_extract","batch_images","batch_rotate","batch_delete"}[i],
            "order",new JSONArray(selected));
      });
    });
  }

  void review(JSONArray items) {
    String[] choices=new String[items.length()];
    for(int i=0;i<choices.length;i++){
      JSONObject row=items.optJSONObject(i);
      choices[i]=Words.get("第 ")+row.optInt("page")+Words.get(" 页 · ")+row.optString("reason");
    }
    h.options(Words.get("核对问题页"),choices,i->{
      JSONObject item=items.optJSONObject(i);
      JSONObject q=obj("op","render","documentId",h.doc.optString("documentId"),
          "revision",h.doc.optLong("revision"),"page",item.optInt("page")-1);
      h.execute(()->item.optBoolean("office")?obj("path",item.optString("preview")):h.send(q),r->{
        ScrollView scroll=new ScrollView(h);
        LinearLayout content=h.stack(false);
        scroll.addView(content);h.pad(content,18,12);
        ImageView page=new ImageView(h);page.setAdjustViewBounds(true);
        if(!r.optString("path").isEmpty())page.setImageBitmap(BitmapFactory.decodeFile(r.optString("path")));
        content.addView(page,-1,-2);
        for(String field:new String[]{"source","output"}){
          content.addView(h.text(field.equals("source")?Words.get("原页提取内容"):Words.get("导出文件回读"),15,h.INK,true));
          String text=item.optString(field);
          content.addView(h.text(text.isEmpty()?Words.get("没有对应文字"):text,14,h.MUTED,false));
        }
        content.addView(h.text(Words.get("最多显示 1,000 字，请在 Office 中核对最终排版。"),12,h.MUTED,false));
        new AlertDialog.Builder(h).setTitle(choices[i]).setView(scroll).setPositiveButton(Words.get("完成"),null)
            .setNeutralButton(Words.get("其他问题页"),(d,w)->review(items)).show();
      });
    });
  }

  void compression(){
    LinearLayout form=h.stack(false);h.pad(form,20,6);
    EditText target=h.field(Words.get("文件上限（MB，可留空）"),"");
    target.setInputType(InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_FLAG_DECIMAL);
    form.addView(target);
    LinearLayout sizes=h.stack(true);
    for(String n:new String[]{"","2","5","10"})
      h.flex(sizes,h.button(n.isEmpty()?Words.get("不限"):n,false,()->target.setText(n)));
    form.addView(sizes);
    form.addView(h.text(Words.get("设置上限后，从无损尝试到所选档位，未达到时会提示。"),13,h.MUTED,false));
    AlertDialog dialog=new AlertDialog.Builder(h).setTitle(Words.get("输出大小 · 原件 ")+h.size(h.doc.optLong("bytes")))
        .setView(form).setNegativeButton(Words.get("取消"),null).create();
    int index=0;
    for(String label:new String[]{Words.get("无损"),Words.get("大"),Words.get("中"),Words.get("小"),Words.get("极小")}){
      String kind=new String[]{"compress","light","balanced","strong","tiny"}[index++];
      h.gap(form,4);
      form.addView(h.button(label,false,()->{
        String value=target.getText().toString().trim().replace(',','.');
        double mb=0;
        if(!value.isEmpty()){
          try { mb=Double.parseDouble(value); } catch(NumberFormatException ignored) {}
          if(!(mb>=0.01 && mb<=2048)){target.setError(Words.get("请输入 0.01–2048 MB"));return;}
        }
        dialog.dismiss();h.export(kind,"targetBytes",(long)(mb*1000000));
      }));
    }
    ScrollView scroll=new ScrollView(h);scroll.addView(form);dialog.setView(scroll);dialog.show();
  }

  // Draw into a fixed viewport. Nesting vertical and horizontal scroll views
  // causes one axis to lose its range during remeasurement on some devices.
  private final class CompareCanvas extends View {
    final Paint paint=new Paint(Paint.FILTER_BITMAP_FLAG);
    final Bitmap[] pages;
    final RectF dest=new RectF();
    float factor=1, x, y, px, py;
    int index=1;
    CompareCanvas(Bitmap[] images){super(h);pages=images;setContentDescription(Words.get("拖动画面对比同一位置"));}
    void zoom(float next){
      float ratio=next/factor;
      x=(x+getWidth()/2f)*ratio-getWidth()/2f;
      y=(y+getHeight()/2f)*ratio-getHeight()/2f;
      factor=next;invalidate();
    }
    @Override public boolean onTouchEvent(MotionEvent e){
      if(e.getActionMasked()==MotionEvent.ACTION_DOWN)getParent().requestDisallowInterceptTouchEvent(true);
      if(e.getActionMasked()==MotionEvent.ACTION_MOVE){
        x+=px-e.getX();y+=py-e.getY();invalidate();
      }
      px=e.getX();py=e.getY();return true;
    }
    @Override protected void onDraw(Canvas c){
      float w=getWidth()*factor, height=w*pages[0].getHeight()/pages[0].getWidth();
      x=Math.max(0,Math.min(x,w-getWidth()));
      y=Math.max(0,Math.min(y,height-getHeight()));
      dest.set(-x,-y,w-x,height-y);
      c.drawBitmap(pages[index],null,dest,paint);
    }
  }
  View comparison(JSONObject r) {
    LinearLayout form=h.stack(false);h.pad(form,16,4);
    BitmapFactory.Options opts=new BitmapFactory.Options();
    String src=r.optString("originalImage");
    opts.inJustDecodeBounds=true;BitmapFactory.decodeFile(src,opts);
    if(opts.outWidth<1||opts.outHeight<1)return null;
    opts.inJustDecodeBounds=false;opts.inSampleSize=1;
    while((long)opts.outWidth*opts.outHeight/opts.inSampleSize/opts.inSampleSize>3500000)
      opts.inSampleSize*=2;
    Bitmap[] pages={BitmapFactory.decodeFile(src,opts),BitmapFactory.decodeFile(r.optString("resultImage"),opts)};
    if(pages[0]==null||pages[1]==null)return null;
    CompareCanvas image=new CompareCanvas(pages);
    LinearLayout bar=h.stack(true);
    SeekBar zoom=new SeekBar(h);zoom.setMax(400);zoom.setContentDescription(Words.get("放大对比"));
    zoom.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
      public void onProgressChanged(SeekBar s,int p,boolean u){image.zoom(1+p/100f);}
      public void onStartTrackingTouch(SeekBar s){}
      public void onStopTrackingTouch(SeekBar s){}
    });
    TextView toggle=h.button(Words.get("压缩后 · 切换原件"),false,()->{});
    toggle.setOnClickListener(v->{
      image.index=1-image.index;image.invalidate();
      toggle.setText(image.index==0?Words.get("原件 · 切换压缩后"):Words.get("压缩后 · 切换原件"));
    });
    h.flex(bar,toggle);h.flex(bar,zoom);form.addView(bar);form.addView(image,-1,h.dp(210));
    return form;
  }
}
