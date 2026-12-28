// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import android.os.*;
import android.print.*;
import java.io.*;
import java.util.UUID;
import org.json.*;
import static org.bpdf.mobile.Core.obj;

/** Keep the checked PDF intact for full jobs. Page subsets are written as PDF objects. */
final class SystemPrint extends PrintDocumentAdapter {
  private final Main host;
  private final String title, job;
  private final int count;
  private final File source;

  private SystemPrint(Main host, JSONObject data, String name) {
    this.host=host;
    title=name;
    job=data.optString("printId");
    count=data.optInt("pages");
    source=new File(data.optString("path"));
  }

  static void start(Main host, JSONObject result, String title) {
    SystemPrint adapter = new SystemPrint(host,result,title);
    try {
      PrintManager manager=host.getSystemService(PrintManager.class);
      if(manager==null || adapter.count<=0)throw new IllegalStateException();
      manager.print(title,adapter,null);
    } catch(RuntimeException e) {
      adapter.onFinish();
      host.toast(Words.get("无法打印此文件，请检查打印服务或先解锁文件"));
    }
  }

  @Override public void onLayout(PrintAttributes oldAttrs, PrintAttributes attrs,
      CancellationSignal stop, LayoutResultCallback done, Bundle extras) {
    if(stop.isCanceled()){done.onLayoutCancelled();return;}
    done.onLayoutFinished(new PrintDocumentInfo.Builder(title+".pdf")
      .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(count).build(),false);
  }

  @Override public void onWrite(PageRange[] ranges, ParcelFileDescriptor destination,
      CancellationSignal stop, WriteResultCallback done) {
    String id=UUID.randomUUID().toString();
    stop.setOnCancelListener(()->Core.cancel(id));
    host.worker.execute(()->{
      Exception error=null;
      java.util.ArrayList<PageRange> written=new java.util.ArrayList<>();
      try(OutputStream out=new ParcelFileDescriptor.AutoCloseOutputStream(destination)) {
        stop.throwIfCanceled();
        java.util.BitSet bits=new java.util.BitSet(count);
        for(PageRange r:ranges)if(r.getStart()<count)
          bits.set(r.getStart(),Math.min(count-1,r.getEnd())+1);
        if(bits.isEmpty())throw new IOException();
        JSONArray order=new JSONArray();
        for(int from=bits.nextSetBit(0);from>=0;from=bits.nextSetBit(bits.nextClearBit(from))){
          int end=bits.nextClearBit(from);
          written.add(new PageRange(from,end-1));
          for(int i=from;i<end;i++)order.put(i+1);
        }
        File input=source;
        if(order.length()!=count){
          JSONObject data=Core.call(host,obj("op","printRange","printId",job,"requestId",id,"order",order));
          input=new File(data.getString("path"));
        }
        try(InputStream in=new FileInputStream(input)){
          byte[] buffer=new byte[65536];
          for(int n;(n=in.read(buffer))!=-1;){stop.throwIfCanceled();out.write(buffer,0,n);}
        }
      }catch(Exception e){error=e;}
      stop.setOnCancelListener(null);
      if(stop.isCanceled())done.onWriteCancelled();
      else if(error!=null)done.onWriteFailed(null);
      else done.onWriteFinished(written.toArray(new PageRange[0]));
    });
  }
  @Override public void onFinish(){
    if(!host.worker.isShutdown())host.worker.execute(()->{
      try{Core.call(host,obj("op","finishPrint","printId",job));}catch(Exception ignored){}
    });
  }
}
