// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile.checks;

import android.content.Context;
import android.os.Bundle;
import java.io.*;
import java.net.*;
import java.nio.file.*;
import org.json.JSONObject;

// Only in the test APK. The host supplies two ephemeral invitations over a
// loopback control socket. Actual edits go through the app's pinned TLS client.
public class Peer extends Checks {
  private int port;
  public void onCreate(Bundle args) {
    port = Integer.parseInt(args.getString("control"));
    super.onCreate(args);
  }
  public void onStart() {
    Bundle result = new Bundle();
    try (Socket socket = new Socket()) {
      stage = "handshake";
      socket.connect(new InetSocketAddress("127.0.0.1", port), 5000);
      socket.setSoTimeout(30000);
      BufferedReader in = new BufferedReader(new InputStreamReader(socket.getInputStream(),"UTF-8"));
      PrintWriter out = new PrintWriter(socket.getOutputStream(),true);
      call = getTargetContext().getClassLoader().loadClass("org.bpdf.mobile.Core")
        .getMethod("call",Context.class,JSONObject.class);
      stage = "join desktop";
      doc = request("join","code",in.readLine());
      check(doc.getInt("pages")==3);
      stage = "Android annotation";
      doc = request("note","text","来自 Android");
      check(doc.getInt("revision")==1);
      request("leave");
      stage = "Android host";
      dir = new File(getTargetContext().getCacheDir(),"fixtures");
      dir.mkdirs();
      try (InputStream sample = getContext().getAssets().open("sample.pdf")) {
        Files.copy(sample,new File(dir,"sample.pdf").toPath(),StandardCopyOption.REPLACE_EXISTING);
      }
      open("sample.pdf",false);
      out.println(request("host","ip","127.0.0.1").getString("code"));
      stage = "Mac annotation";
      check("confirmed".equals(in.readLine()));
      doc=request("info");
      check(doc.getInt("revision")==1);
      stage="save and close";
      check(output(request("save")).length()>0);
      request("leave");
      request("close");
      result.putString("roles","verified");
      finish(-1,result);
    } catch(Throwable error) {
      result.putString("failedStage",stage);
      finish(0,result);
    }
  }
}
