// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import android.content.*;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.*;

// The system camera receives a temporary grant for a single randomized JPEG.
public final class ScanCapture extends ContentProvider {
  static File path(Context context,Uri uri) throws FileNotFoundException {
    String name=uri.getPath();
    if(name==null || !name.matches("/capture-[a-f0-9-]{36}\\.jpg"))
      throw new FileNotFoundException();
    return new File(context.getCacheDir(),name.substring(1));
  }
  @Override public boolean onCreate(){return true;}
  @Override public String getType(Uri uri){return "image/jpeg";}
  @Override public ParcelFileDescriptor openFile(Uri uri,String mode) throws FileNotFoundException {
    return ParcelFileDescriptor.open(path(getContext(),uri),ParcelFileDescriptor.parseMode(mode));
  }
  @Override public Cursor query(Uri u,String[] p,String s,String[] a,String sort){return null;}
  @Override public Uri insert(Uri u,ContentValues v){throw new UnsupportedOperationException();}
  @Override public int update(Uri u,ContentValues v,String s,String[] a){return 0;}
  @Override public int delete(Uri u,String s,String[] a){return 0;}
}
