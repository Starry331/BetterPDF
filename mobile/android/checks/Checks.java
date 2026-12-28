package org.bpdf.mobile.checks;
import android.app.Instrumentation;
import android.content.Context;
import android.graphics.BitmapFactory;
import android.os.Bundle;
import java.io.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.ZipFile;
import org.json.*;

public class Checks extends Instrumentation {
  Method call;
  File dir;
  JSONObject doc;
  String stage;
  Set<String> tools = new LinkedHashSet<>();
  public void onCreate(Bundle args) {
    super.onCreate(args);
    start();
  }
  void check(boolean ok) {
    if (!ok)
      throw new AssertionError(stage);
  }
  // Deterministic exposure ramp, thin black rule and a red seal. This is a
  // regression check for the local filter, not a physical scanner benchmark.
  void checkIllumination(File source, File result) throws Exception {
    stage="scanner-illumination";
    android.graphics.Bitmap original=android.graphics.Bitmap.createBitmap(800,1000,
        android.graphics.Bitmap.Config.ARGB_8888);
    int[] row=new int[800];
    for(int y=0;y<1000;y++){
      for(int x=0;x<800;x++){
        int value=135+x*110/800;
        if(y>=496 && y<=504 && x>50 && x<750)value=42;
        row[x]=(Math.abs(x-400)<5 && Math.abs(y-300)<5)
            ?android.graphics.Color.rgb(190,30,30):android.graphics.Color.rgb(value,value,value);
      }
      original.setPixels(row,0,800,0,y,800,1);
    }
    try(FileOutputStream file=new FileOutputStream(source)){
      check(original.compress(android.graphics.Bitmap.CompressFormat.JPEG,97,file));
    }
    original.recycle();
    request("scan_page","source",source.getPath(),"dest",result.getPath(),"auto",false,"filter",1);
    android.graphics.Bitmap processed=BitmapFactory.decodeFile(result.getPath());
    android.graphics.Bitmap input=BitmapFactory.decodeFile(source.getPath());
    int before=lum(input,720,420)-lum(input,80,420);
    int after=Math.abs(lum(processed,720,420)-lum(processed,80,420));
    int ink=lum(processed,80,420)-lum(processed,80,500);
    int seal=processed.getPixel(400,300);
    int red=android.graphics.Color.red(seal)-android.graphics.Color.green(seal);
    Bundle b=new Bundle();
    b.putString("illumination","before="+before+" after="+after+" contrast="+ink+" red="+red);
    sendStatus(1,b);
    check(before>70 && after<10 && ink>160 && red>120);
    input.recycle();processed.recycle();
  }
  int lum(android.graphics.Bitmap b,int x,int y){
    return android.graphics.Color.green(b.getPixel(x,y));
  }
  JSONObject request(String op, Object... params) throws Exception {
    JSONObject o = new JSONObject().put("op", op);
    if (doc != null)
      for (String key : new String[] {"documentId", "revision"}) o.put(key, doc.opt(key));
    for (int i = 0; i < params.length; i += 2) o.put((String) params[i], params[i + 1]);
    return (JSONObject) call.invoke(null, getTargetContext(), o);
  }
  void open(String name, boolean convert) throws Exception {
    doc = request("open", "path", new File(dir, name).getPath(), "convert", convert);
  }
  void pass(String id) {
    check(tools.add(id));
    Bundle b = new Bundle();
    b.putString("PASS", id);
    sendStatus(1, b);
  }
  File output(JSONObject r) throws Exception {
    File f = new File(r.getString("path"));
    check(f.length() > 0 && f.length() == r.getLong("bytes"));
    return f;
  }
  void pdf(File f, int pages, String password) throws Exception {
    JSONObject opened = request("open", "path", f.getPath(), "password", password);
    check(opened.getInt("pages") == pages);
    doc = opened;
    check(BitmapFactory.decodeFile(request("render").getString("path")) != null);
  }
  // Return synthetic outputs over instrumentation, without relaxing app storage permissions.
  void evidence(File result, String name) throws Exception {
    check(result.length() < 2 * 1024 * 1024);
    String encoded = Base64.getEncoder().encodeToString(Files.readAllBytes(result.toPath()));
    for (int i = 0; i < encoded.length(); i += 2400) {
      Bundle b = new Bundle();
      b.putString("sample", name + "," + encoded.substring(i, Math.min(i + 2400, encoded.length())));
      sendStatus(1, b);
    }
  }
  void verify() throws Exception {
    stage = "startup";
    call = getTargetContext()
               .getClassLoader()
               .loadClass("org.bpdf.mobile.Core")
               .getMethod("call", Context.class, JSONObject.class);
    dir = new File(getTargetContext().getCacheDir(), "fixtures");
    dir.mkdirs();
    for (String name : getContext().getAssets().list("")) {
      if (!name.contains("."))
        continue;
      try (InputStream in = getContext().getAssets().open(name)) {
        Files.copy(in, new File(dir, name).toPath(), StandardCopyOption.REPLACE_EXISTING);
      }
    }
    stage = "new document";
    for (String ext : new String[] {"docx", "xlsx"}) {
      doc = request("create", "format", ext);
      doc = request("edit", "id", 0, "text", "新建文档验证", "kind", "text");
      File saved=new File(dir,"created."+ext);
      java.nio.file.Files.copy(output(request("save")).toPath(),saved.toPath(),java.nio.file.StandardCopyOption.REPLACE_EXISTING);
      evidence(saved, "created." + ext);
      String key=doc.getString("documentId")+"."+ext;
      request("suspend");
      doc=request("recover","key",key);
      check(request("list", "query", "新建文档验证").getInt("total")==1);
      request("close");
      check(!request("recoveries").toString().contains(key));
      doc = request("open","path",saved.getPath());
      check(request("list", "query", "新建文档验证").getInt("total") == 1);
      request("close");
    }
    for (String ext : new String[] {"png", "jpg"}) {
      stage = "standalone " + ext + " OCR";
      open("sample." + ext, false);
      String language = ext.equals("png") ? "eng" : "auto";
      File imageResult = output(request("export", "kind", "ocr", "language", language));
      evidence(imageResult, ext + "-ocr.pdf");
      pdf(imageResult, 1, "");
      check(request("find", "query", "Notebook").getInt("page") == 0);
    }
    for (String script : new String[] {"Hans", "Hant"}) {
      stage = script + " OCR";
      open(script + ".pdf", false);
      boolean simplified = script.equals("Hans");
      String model = simplified ? "chi_sim+eng" : "chi_tra+eng";
      evidence(output(request("export", "kind", "to_docx", "language", model)), script + ".docx");
      if (!simplified)
        evidence(output(request("export", "kind", "ocr", "language", "auto")), "auto-ocr.pdf");
      File searchable = output(request("export", "kind", "ocr", "language", model));
      evidence(searchable, script + "-ocr.pdf");
      pdf(searchable, 1, "");
      String term = simplified ? "识别测试" : "識別測試";
      check(request("find", "query", term, "fuzzy", true).getInt("page") == 0);
    }
    stage="PDF autosave";
    open("sample.pdf",false);
    doc=request("note","text","Recovery note");
    String savedKey=doc.getString("documentId")+".pdf";
    request("suspend");
    doc=request("recover","key",savedKey);
    evidence(output(request("save")),"recovered.pdf");
    request("close");
    for (String preset : new String[]{"odd","even","reverse","duplex"}){
      stage=preset;
      open("sample.pdf",false);
      int pages=doc.getInt("pages");
      File output=output(request("export","kind",preset));
      evidence(output,preset+".pdf");
      pdf(output,preset.equals("odd")?(pages+1)/2:preset.equals("even")?pages/2:pages,"");
    }
    for (String id : new String[] {"rotate", "extract", "delete", "repair", "flatten", "gray", "raster",
             "blank_page", "page_numbers", "crop", "resize", "reorder", "watermark", "protect", "pdfa", "ocr"}) {
      stage = id;
      open(id.equals("ocr") ? "scanned.pdf" : "sample.pdf", false);
      int n = doc.getInt("pages");
      File f = output(request("export", "kind", id, "order", new JSONArray("[2,3,1]"), "size", "A5",
          "text", "资料", "password", "Test123"));
      if (id.equals("pdfa") || id.equals("ocr"))
        evidence(f, id + ".pdf");
      pdf(f,
          id.equals("extract")      ? 1
              : id.equals("blank_page") ? n + 1
              : id.equals("delete") ? n - 1
                                    : n,
          id.equals("protect") ? "Test123" : "");
      if (id.equals("ocr"))
        check(!request("text").getString("text").trim().isEmpty());
      if (id.equals("flatten"))
        check(request("fields").getJSONArray("fields").length() == 0);
      pass(id);
      if (id.equals("protect")) {
        stage = "unlock";
        pdf(output(request("export", "kind", "unlock")), n, "");
        pass(stage);
      }
      if (id.equals("watermark")) {
        stage = "remove_watermark";
        JSONArray marks = request("marks").getJSONArray("pages");
        check(marks.length() > 0);
        pdf(output(request("export", "kind", stage, "confirmed", marks)), n, "");
        check(request("marks").getJSONArray("pages").length() == 0);
        pass(stage);
      }
    }
    stage = "merge";
    open("sample.pdf", false);
    pdf(output(request("merge", "path", new File(dir, "sample.pdf").getPath())), 6, "");
    pass(stage);
    stage = "split";
    open("sample.pdf", false);
    try (ZipFile z = new ZipFile(output(request("export", "kind", "split")))) {
      check(z.size() == 3);
    }
    pass(stage);
    for (String k : new String[] {"compress", "light", "balanced", "strong", "tiny"}) {
      stage = k;
      open("scan.pdf", false);
      JSONObject r = request("export", "kind", k);
      check(r.getLong("before") >= r.getLong("bytes"));
      pdf(output(r), doc.getInt("pages"), "");
    }
    stage="target-size";
    open("scan.pdf",false);
    for(long target:new long[]{1L,20000000L}){
      JSONObject r=request("export","kind","balanced","targetBytes",target);
      check(r.getBoolean("met")==(r.getLong("bytes")<=target));
      check(r.getLong("bytes")<=r.getLong("before"));
      check(new File(r.getString("originalImage")).isFile());
      check(new File(r.getString("resultImage")).isFile());
    }
    pass("compress");
    stage="photo-scan";
    request("close");
    doc=null;
    File paper=new File(dir,"scanner");
    if(!paper.isDirectory())check(paper.mkdir());
    File source=new File(paper,"source.jpg"),dest=new File(paper,"final.jpg");
    Files.copy(new File(dir,"sample.jpg").toPath(),source.toPath(),StandardCopyOption.REPLACE_EXISTING);
    for(int filter=0;filter<5;filter++){
      JSONObject scan=request("scan_page","source",source.getPath(),"dest",dest.getPath(),
          "filter",filter,"auto",true,"turns",filter%4);
      check(!scan.getBoolean("cropped"));
      BitmapFactory.Options bounds=new BitmapFactory.Options();
      bounds.inJustDecodeBounds=true;
      BitmapFactory.decodeFile(dest.getPath(),bounds);
      check(bounds.outWidth>0 && bounds.outHeight>0);
      check((bounds.outWidth>bounds.outHeight)==(filter%2==1));
    }
    doc=request("scan_finish","files",new JSONArray().put(dest.getPath()).put(dest.getPath()));
    check(doc.getInt("pages")==2);
    checkIllumination(source,dest);
    stage="batch";
    check(request("page_grid").getJSONArray("images").length()==2);
    JSONArray selection=new JSONArray().put(2);
    try(ZipFile images=new ZipFile(output(request("export","kind","batch_images","order",selection)))){
      check(images.size()==1);
    }
    pdf(output(request("export","kind","batch_rotate","order",selection)),2,"");
    pdf(output(request("export","kind","batch_extract","order",selection)),1,"");

    for (String ext : new String[] {"docx", "xlsx", "pptx", "txt", "md", "epub"}) {
      stage = "to_" + ext;
      open("scanned.pdf", false);
      JSONObject conversion=request("export","kind",stage);
      if(ext.equals("docx")||ext.equals("xlsx")){
        JSONArray report=conversion.getJSONArray("review");
        check(report.length()>0 && !report.getJSONObject(0).getString("output").isEmpty());
      }
      File f = output(conversion);
      evidence(f, "scan." + ext);
      if (ext.equals("txt") || ext.equals("md"))
        check(new String(Files.readAllBytes(f.toPath())).trim().length() > 0);
      else
        try (ZipFile z = new ZipFile(f)) {
          check(z.size() > 2);
        }
      if (ext.equals("docx") || ext.equals("xlsx") || ext.equals("pptx")) {
        doc = request("open", "path", f.getPath());
        check(doc.getInt("total") > 0);
      }
      pass(stage);
    }
    String[] ids = {"word_pdf", "ppt_pdf", "excel_pdf", "images_pdf", "epub_pdf", "caj_pdf", "file_pdf",
        "file_images", "png"};
    String[] extensions = {"docx", "pptx", "xlsx", "png", "epub", "caj", "txt", "txt", "pdf"};
    for (int i = 0; i < ids.length; i++) {
      stage = ids[i];
      open("sample." + extensions[i], true);
      check(doc.getInt("pages") > 0);
      if (i >= 7)
        check(BitmapFactory.decodeFile(output(request("png")).getPath()) != null);
      else
        pdf(output(request("save")), doc.getInt("pages"), "");
      pass(stage);
    }
    stage = "text";
    open("sample.pdf", false);
    check(request("find", "query", "Notebook").getInt("page") == 0);
    check(request("find", "query", "Noteb0ok").isNull("page"));
    check(request("find", "query", "Noteb0ok", "fuzzy", true).getInt("page") == 0);
    pass(stage);
    stage = "highlight";
    byte[] before = Files.readAllBytes(new File(request("render").getString("path")).toPath());
    doc = request("highlight", "query", "Notebook");
    byte[] after = Files.readAllBytes(new File(request("render").getString("path")).toPath());
    check(!Arrays.equals(before, after));
    doc = request("undo");
    check(Arrays.equals(
        before, Files.readAllBytes(new File(request("render").getString("path")).toPath())));
    doc = request("redo");
    pdf(output(request("save")), 3, "");
    check(Arrays.equals(
        after, Files.readAllBytes(new File(request("render").getString("path")).toPath())));
    try {
      request("highlight", "query", "Notebook");
      throw new AssertionError("duplicate");
    } catch (InvocationTargetException rejected) {
      check(rejected.getCause().getMessage().contains("已有高亮"));
    }
    stage = "fields";
    doc = request("widget", "widget", 0, "value", "Ada");
    pdf(output(request("save")), 3, "");
    check(request("fields").getJSONArray("fields").getJSONObject(0).getString("value").equals("Ada"));
    pass(stage);
    stage = "note";
    doc = request("note", "text", "批注");
    pdf(output(request("save")), 3, "");
    pass(stage);
    stage = "clear_reviews";
    pdf(output(request("export", "kind", stage)), 3, "");
    check(request("fields").getJSONArray("fields").getJSONObject(0).getString("value").equals("Ada"));
    pass(stage);
    for (String ext : new String[] {"docx", "pptx", "xlsx"}) {
      stage = "edit-" + ext;
      open("sample." + ext, false);
      JSONObject row = doc.getJSONArray("items").getJSONObject(0);
      doc = request(
          "edit", "id", row.getInt("id"), "kind", "text", "text", "校对完成", "style", new JSONObject());
      check(request("list", "query", "校对完成").getInt("total") == 1);
      doc = request("undo");
      check(request("list", "query", "校对完成").getInt("total") == 0);
      doc = request("redo");
      doc = request("open", "path", output(request("save")).getPath());
      check(request("list", "query", "校对完成").getInt("total") == 1);
    }
    stage = "new formula";
    open("sample.xlsx", false);
    String sheet = doc.getJSONArray("parts").getString(0);
    doc = request("edit", "id", 100000, "text", "=SUM(B4:B5)", "kind", "formula", "style",
        new JSONObject().put("part", sheet).put("address", "F11"));
    doc = request("open", "path", output(request("save")).getPath());
    JSONObject inserted =
        request("list", "part", sheet, "query", "F11").getJSONArray("items").getJSONObject(0);
    check(inserted.getString("text").equals("=SUM(B4:B5)"));
    stage = "formatted Word paragraph";
    open("sample.docx", false);
    doc = request("edit", "id", 0, "text", "新段落", "kind", "paragraph_after", "style",
        new JSONObject().put("bold", true).put("size", 18));
    doc = request("open", "path", output(request("save")).getPath());
    check(request("list", "query", "新段落").getInt("total") == 1);
    stage = "Word paragraph and list";
    doc = request("edit", "id", 0, "text", "", "kind", "paragraph_align", "style",
        new JSONObject().put("alignment", "center"));
    doc = request("edit", "id", 0, "text", "", "kind", "paragraph_list", "style",
        new JSONObject().put("list", "bullet"));
    doc = request("open", "path", output(request("save")).getPath());
    check(request("list", "query", "新段落").getInt("total") == 1);
    stage = "sheet range and formatting";
    open("sample.xlsx", false);
    JSONArray cells = request("list", "part", sheet, "query", "@A4:A4").getJSONArray("items");
    check(cells.length() == 1 && "A4".equals(cells.getJSONObject(0).getString("label")));
    doc = request("edit", "id", cells.getJSONObject(0).getInt("id"), "text", "42", "kind", "number",
        "style", new JSONObject().put("fill", "#FFF2CC").put("numberFormat", "decimal"));
    doc = request("open", "path", output(request("save")).getPath());
    check("42".equals(request("list", "part", sheet, "query", "@A4")
                            .getJSONArray("items")
                            .getJSONObject(0)
                            .getString("text")));
    stage = "page text";
    open("sample.pdf", false);
    JSONArray lines = request("objects").getJSONArray("items");
    int line = -1;
    for (int i = 0; i < lines.length(); i++)
      if ("Original editable sentence.".equals(lines.getJSONObject(i).optString("text")))
        line = lines.getJSONObject(i).getInt("id");
    check(line >= 0);
    doc = request("editObject", "id", line, "kind", "text", "text", "移动编辑 2026", "size", 12);
    doc = request("open", "path", output(request("save")).getPath());
    String changed = request("text").getString("text");
    check(changed.contains("移动编辑 2026") && !changed.contains("Original editable"));
    check(request("text", "page", 1).getString("text").contains("Original editable"));
    stage = "image edit";
    open("scanned.pdf", false);
    JSONObject image = request("objects").getJSONArray("items").getJSONObject(0);
    check("image".equals(image.getString("kind")));
    doc = request("editObject", "id", image.getInt("id"), "kind", "image", "scale", 0.8, "dx", 2, "path",
        new File(dir, "sample.png").getPath());
    doc = request("open", "path", output(request("save")).getPath());
    check(request("objects").getJSONArray("items").length() == 1);
    doc = request("editObject", "id", 0, "kind", "image", "delete", true);
    check(request("objects").getJSONArray("items").length() == 0);
    doc = request("undo");
    check(request("objects").getJSONArray("items").length() == 1);
    stage = "invalid input";
    open("sample.pdf", false);
    for (JSONObject bad : new JSONObject[] {new JSONObject().put("kind", "resize").put("size", "bad"),
             new JSONObject().put("kind", "reorder").put("order", new JSONArray("[1,1,1]")),
             new JSONObject().put("kind", "watermark").put("text", " "),
             new JSONObject().put("kind", "protect").put("password", ""),
             new JSONObject().put("kind", "remove_watermark").put("confirmed", new JSONArray())}) {
      try {
        call.invoke(null, getTargetContext(),
            bad.put("op", "export").put("documentId", doc.getString("documentId")).put("revision", 0));
        throw new AssertionError(bad.optString("kind"));
      } catch (InvocationTargetException expected) {
        check(expected.getCause() instanceof IOException);
      }
    }
    check(request("text").getString("text").contains("Notebook"));
    stage = "cancel";
    open("scan.pdf", false);
    String id = UUID.randomUUID().toString();
    Method cancel = call.getDeclaringClass().getMethod("cancel", String.class);
    java.util.concurrent.FutureTask<Boolean> task = new java.util.concurrent.FutureTask<>(() -> {
      try {
        request("export", "kind", "ocr", "requestId", id);
        return false;
      } catch (InvocationTargetException e) {
        return "CANCELLED".equals(e.getCause().getMessage());
      }
    });
    new Thread(task).start();
    for (int i = 0; i < 400 && !task.isDone(); i++) {
      Thread.sleep(5);
      cancel.invoke(null, id);
    }
    check(task.get(3, java.util.concurrent.TimeUnit.SECONDS));
    check(request("info").getInt("pages") > 0);
    check(tools.size() == 40);
  }
  // Exercise the real category and tool buttons. Only the external Android picker is
  // intercepted, with the same result as pressing Cancel. No test code ships in Main.
  android.view.View find(android.view.View node, String text) {
    if (node instanceof android.widget.TextView
        && text.contentEquals(((android.widget.TextView) node).getText())) {
      while (!node.isClickable() && node.getParent() instanceof android.view.View)
        node = (android.view.View) node.getParent();
      return node.isClickable() ? node : null;
    }
    if (node instanceof android.view.ViewGroup) {
      android.view.ViewGroup group = (android.view.ViewGroup) node;
      for (int i = 0; i < group.getChildCount(); i++) {
        android.view.View hit = find(group.getChildAt(i), text);
        if (hit != null)
          return hit;
      }
    }
    return null;
  }
  void tap(android.app.Activity app, String text) {
    boolean[] ok = {false};
    runOnMainSync(() -> {
      android.view.View v = find(app.getWindow().getDecorView(), text);
      ok[0] = v != null && v.isEnabled() && v.performClick();
    });
    check(ok[0]);
  }
  void menu() throws Exception {
    stage = "menu";
    getTargetContext().getSharedPreferences("appearance",0).edit().putBoolean("finished",true).commit();
    android.app.Activity app =
        startActivitySync(new android.content.Intent()
                              .setClassName(getTargetContext(), "org.bpdf.mobile.Main")
                              .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK));
    android.content.IntentFilter filter =
        new android.content.IntentFilter(android.content.Intent.ACTION_OPEN_DOCUMENT);
    filter.addCategory(android.content.Intent.CATEGORY_OPENABLE);
    filter.addDataType("*/*");
    ActivityMonitor monitor =
        addMonitor(filter, new ActivityResult(android.app.Activity.RESULT_CANCELED, null), true);
    try {
      JSONArray catalog;
      try (InputStream input = getTargetContext().getAssets().open("tools.json")) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] b = new byte[4096];
        int n;
        while ((n = input.read(b)) != -1) out.write(b, 0, n);
        catalog = new JSONArray(out.toString("UTF-8"));
      }
      String[] groups = {"pages", "export", "input", "optimize", "protect", "edit"};
      String[] names = {"整理页面", "从 PDF 转换", "文件转换", "优化文档", "保护与处理", "阅读与编辑"};
      tap(app, "全部工具  ›");
      Set<String> checked = new HashSet<>();
      for (int i = 0; i < groups.length; i++) {
        stage = "menu-" + groups[i];
        tap(app, names[i]);
        for (int k = 0; k < catalog.length(); k++) {
          JSONArray item = catalog.getJSONArray(k);
          if (!item.getString(2).equals(groups[i]))
            continue;
          stage = "select-" + item.getString(0);
          int hits = monitor.getHits();
          tap(app, item.getString(1));
          waitForIdleSync();
          check(monitor.getHits() == hits + 1);
          checked.add(item.getString(0));
        }
        tap(app, "‹ 返回");
      }
      check(checked.equals(tools));
    } finally {
      removeMonitor(monitor);
      runOnMainSync(app::finish);
    }
  }
  public void onStart() {
    Bundle result = new Bundle();
    try {
      verify();
      menu();
      result.putInt("menu", tools.size());
      result.putInt("verified", tools.size());
      finish(-1, result);
    } catch (Throwable t) {
      result.putString("failure", stage + " " + (t.getCause() == null ? t : t.getCause()).toString());
      finish(0, result);
    }
  }
}
