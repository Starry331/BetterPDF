// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;
import static org.bpdf.mobile.Core.obj;
import android.app.*;
import android.content.*;
import android.graphics.*;
import android.net.Uri;
import android.provider.MediaStore;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import org.json.*;

final class ScanStudio {
  private final Main h;
  private final ArrayList<Page> pages=new ArrayList<>();
  private Uri camera;
  private int index;
  private static final String[] FILTERS={"原色","增强","灰度","票据","黑白"};
  private static final class Page {
    File folder;
    int filter=1, turns=0;
    boolean auto=true;
    JSONArray corners,detected;
    File source(){return new File(folder,"source.jpg");}
    void clear(){
      for(String f:new String[]{"source.jpg","preview.jpg","final.jpg"})new File(folder,f).delete();
      folder.delete();
    }
  }
  ScanStudio(Main h){this.h=h;}
  void close(){
    if(!pages.isEmpty()){
      new AlertDialog.Builder(h).setTitle(Words.get("放弃本次扫描？")).setNegativeButton(Words.get("继续扫描"),null)
        .setPositiveButton(Words.get("放弃"),(d,w)->leave()).show();
    }else leave();
  }
  private void leave(){
    ArrayList<Page> old=new ArrayList<>(pages);
    h.worker.execute(()->old.forEach(Page::clear));
    h.scanner=null;h.home();
  }
  private void capture(){
    camera=Uri.parse("content://org.bpdf.mobile.capture/capture-"+UUID.randomUUID()+".jpg");
    Intent i=new Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT,camera);
    i.setClipData(ClipData.newRawUri(Words.get("扫描"),camera));
    i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION|Intent.FLAG_GRANT_READ_URI_PERMISSION);
    try{h.startActivityForResult(i,5);}catch(ActivityNotFoundException|SecurityException e){
      camera=null;h.toast(Words.get("相机不可用，请导入照片"));
    }
  }
  private void pick(){
    h.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*")
        .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true),6);
  }
  private Page load(Uri uri) throws Exception{
    ImageDecoder.Source src=ImageDecoder.createSource(h.getContentResolver(),uri);
    Bitmap b=ImageDecoder.decodeBitmap(src,(decoder,info,source)->{
      int w=info.getSize().getWidth(),height=info.getSize().getHeight();
      if(w<32 || height<32 || (long)w*height>120000000L)throw new IllegalArgumentException();
      float factor=Math.min(1f,3508f/Math.max(w,height));
      decoder.setTargetSize(Math.round(w*factor),Math.round(height*factor));
      decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
      decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
    });
    Page page=new Page();
    page.folder=new File(h.getCacheDir(),"paper-"+UUID.randomUUID());
    try {
      if(!page.folder.mkdir())throw new IOException(Words.get("无法准备扫描文件"));
      if(b.hasAlpha()){
        Bitmap white=Bitmap.createBitmap(b.getWidth(),b.getHeight(),Bitmap.Config.ARGB_8888);
        Canvas c=new Canvas(white);c.drawColor(Color.WHITE);c.drawBitmap(b,0,0,null);b.recycle();b=white;
      }
      try(OutputStream stream=new FileOutputStream(page.source())){
        if(!b.compress(Bitmap.CompressFormat.JPEG,97,stream))throw new IOException(Words.get("无法读取照片"));
      }
      return page;
    }catch(Exception e){page.clear();throw e;}finally{b.recycle();}
  }
  void result(int code,int result,Intent data){
    Uri shot=camera;camera=null;
    if(shot!=null)h.revokeUriPermission(shot,Intent.FLAG_GRANT_WRITE_URI_PERMISSION|Intent.FLAG_GRANT_READ_URI_PERMISSION);
    List<Uri> uris=new ArrayList<>();
    if(result==Activity.RESULT_OK){
      if(code==5 && shot!=null)uris.add(shot);
      if(code==6 && data!=null){
        ClipData clip=data.getClipData();
        if(clip!=null)for(int i=0;i<clip.getItemCount();i++)uris.add(clip.getItemAt(i).getUri());
        else if(data.getData()!=null)uris.add(data.getData());
      }
    }
    if(uris.isEmpty()||pages.size()+uris.size()>60){
      if(!uris.isEmpty())h.toast(Words.get("最多扫描 60 页"));
      if(shot!=null)try{ScanCapture.path(h,shot).delete();}catch(IOException ignored){}
      return;
    }
    List<Page> added=new ArrayList<>();
    h.execute(()->{
      try{
        for(Uri u:uris){
          if(h.canceled)throw new IOException("CANCELLED");
          if(u==null||!"content".equals(u.getScheme()))throw new IOException(Words.get("无效照片"));
          added.add(load(u));
        }
        return obj();
      }catch(Exception e){added.forEach(Page::clear);throw e;}
      finally{if(shot!=null)ScanCapture.path(h,shot).delete();}
    },r->{index=pages.size();pages.addAll(added);show();});
  }
  private File process(Page page,boolean preview) throws Exception{
    File file=new File(page.folder,preview?"preview.jpg":"final.jpg");
    JSONObject result=h.send(obj("op","scan_page","source",page.source().getPath(),"dest",file.getPath(),
          "filter",page.filter,"turns",page.turns,"auto",page.auto,"corners",page.corners));
    page.detected=result.optBoolean("cropped")?result.optJSONArray("corners"):null;
    return file;
  }
  private void finish(){
    h.execute(()->{
      JSONArray files=new JSONArray();
      for(Page p:pages)files.put(process(p,false).getPath());
      return h.send(obj("op","scan_finish","files",files));
    },r->{
      leave();h.typingSource=r.optString("documentId");h.doc=r;h.title=Words.get("扫描文档.pdf");h.dirty=true;h.page=h.offset=0;
      h.query=h.search=h.part=h.queued="";h.image=null;h.showDocument();h.render(0,()->{});
    });
  }
  private void more(){
    Page p=pages.get(index);
    h.options(Words.get("页面设置"),new String[]{Words.get("自动找边"),Words.get("保留全图"),Words.get("滤镜应用到所有页"),Words.get("向前移动"),Words.get("顺时针旋转 90°"),Words.get("删除本页")},i->{
      if(i<2){p.auto=i==0;p.corners=null;}
      if(i==2)for(Page other:pages)other.filter=p.filter;
      if(i==3&&index>0){Collections.swap(pages,index,index-1);index--;}
      if(i==4)p.turns=(p.turns+1)%4;
      if(i==5){pages.remove(index).clear();index=Math.max(0,index-1);}
      show();
    });
  }
  void show(){
    h.screen();
    LinearLayout top=h.stack(true);
    top.addView(h.button(Words.get("关闭"),false,this::close));
    TextView title=h.text(Words.get("智能扫描"),19,h.INK,true);title.setGravity(Gravity.CENTER);
    h.flex(top,title);
    if(!pages.isEmpty())top.addView(h.button(Words.get("更多"),false,this::more));
    h.root.addView(top);
    if(!pages.isEmpty()){
      Page p=pages.get(index);
      ImageView preview=new ImageView(h);preview.setScaleType(ImageView.ScaleType.FIT_CENTER);
      h.root.addView(preview,new LinearLayout.LayoutParams(-1,0,1));
      TextView hint=h.text("",13,h.MUTED,false);hint.setGravity(Gravity.CENTER);h.root.addView(hint);
      LinearLayout modes=h.stack(true);
      for(int j=0;j<FILTERS.length;j++){
        final int mode=j;
        TextView v=h.button(Words.get(FILTERS[j]),p.filter==j,()->{p.filter=mode;show();});
        h.pad(v,0,9);h.flex(modes,v);
      }
      h.root.addView(modes);h.gap(h.root,10);
      LinearLayout nav=h.stack(true);
      nav.addView(h.button(" ‹ ",false,()->{if(index>0){index--;show();}}));
      TextView counter=h.text((index+1)+" / "+pages.size(),16,h.INK,true);
      counter.setGravity(Gravity.CENTER);h.flex(nav,counter);
      nav.addView(h.button(" › ",false,()->{if(index+1<pages.size()){index++;show();}}));
      h.gap(nav,9);nav.addView(h.button(Words.get("裁边"),false,()->crop(p)));
      h.root.addView(nav);
      Bitmap[] bitmap={null};
      h.execute(()->{bitmap[0]=BitmapFactory.decodeFile(process(p,true).getPath());return obj();},r->{
        preview.setImageBitmap(bitmap[0]);
        hint.setText(p.detected!=null?Words.get("已校正透视"):p.auto?Words.get("未确认纸张边缘，已保留全图"):Words.get("完整画面"));
      },true,true);
    }else{
      TextView info=h.text(Words.get("扫描纸质文件\n\n拍摄或导入多张照片\n自动找边、校正透视，合成一份 PDF"),16,h.MUTED,false);
      info.setGravity(Gravity.CENTER);h.root.addView(info,new LinearLayout.LayoutParams(-1,0,1));
    }
    LinearLayout bottom=h.stack(true);h.gap(h.root,10);h.root.addView(bottom);
    h.flex(bottom,h.button(Words.get("拍摄"),pages.isEmpty(),this::capture));h.gap(bottom,6);
    h.flex(bottom,h.button(Words.get("照片"),false,this::pick));
    if(!pages.isEmpty()){h.gap(bottom,6);h.flex(bottom,h.button(Words.get("生成 PDF"),true,this::finish));}
  }
  private void crop(Page p){
    Bitmap[] source={null};
    h.execute(()->{
      BitmapFactory.Options opts=new BitmapFactory.Options();opts.inSampleSize=2;
      source[0]=BitmapFactory.decodeFile(p.source().getPath(),opts);
      if(source[0]==null)throw new IOException(Words.get("照片不可用"));
      return obj();
    },r->{
      h.screen();
      float[] a={0,0,1,0,1,1,0,1};
      if(p.detected!=null)for(int i=0;i<8;i++)a[i]=(float)p.detected.optDouble(i);
      h.root.addView(h.text(Words.get("拖动四角贴合纸张边缘"),17,h.INK,true));
      View crop=new View(h){
        final RectF box=new RectF();
        int corner=-1;
        final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
        protected void onDraw(Canvas canvas){
          int w=getWidth(),height=getHeight();Bitmap image=source[0];
          float f=Math.min((w-h.dp(48))/(float)image.getWidth(),(height-h.dp(48))/(float)image.getHeight());
          if(f<=0)return;
          box.set(0,0,image.getWidth()*f,image.getHeight()*f);box.offset((w-box.width())/2,(height-box.height())/2);
          canvas.drawBitmap(image,null,box,paint);paint.setColor(h.BLUE);paint.setStrokeWidth(h.dp(3));
          for(int i=0;i<8;i+=2){
            float x=box.left+a[i]*box.width(),y=box.top+a[i+1]*box.height();
            canvas.drawLine(x,y,box.left+a[(i+2)%8]*box.width(),box.top+a[(i+3)%8]*box.height(),paint);
            canvas.drawCircle(x,y,h.dp(10),paint);
          }
        }
        public boolean onTouchEvent(MotionEvent e){
          if(e.getAction()==MotionEvent.ACTION_DOWN){
            double best=h.dp(38);corner=-1;
            for(int i=0;i<8;i+=2){
              double d=Math.hypot(box.left+a[i]*box.width()-e.getX(),box.top+a[i+1]*box.height()-e.getY());
              if(d<best){best=d;corner=i;}
            }
          }
          if(corner>=0){
            a[corner]=Math.max(0,Math.min(1,(e.getX()-box.left)/box.width()));
            a[corner+1]=Math.max(0,Math.min(1,(e.getY()-box.top)/box.height()));invalidate();
          }
          return true;
        }
      };
      h.root.addView(crop,new LinearLayout.LayoutParams(-1,0,1));
      LinearLayout bar=h.stack(true);h.root.addView(bar);
      h.flex(bar,h.button(Words.get("取消"),false,this::show));
      h.flex(bar,h.button(Words.get("应用裁剪"),true,()->{
        JSONArray coords=new JSONArray();for(float x:a)coords.put(Float.valueOf(x));
        p.corners=coords;show();
      }));
    });
  }
}
