// SPDX-License-Identifier: AGPL-3.0-only
package org.bpdf.mobile;

import static org.bpdf.mobile.Core.obj;

import android.app.*;
import android.content.*;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public class Main extends Activity {
  Appearance appearance;
  Profile profile;
  ScanStudio scanner;
  private View inputDock;
  String typingSource="";
  private InputRecord typing,submitted;
  private JSONObject advance;
  private LinearLayout editStrip, readerControls;
  private boolean editingPage;
  Uri pendingSource;
  String resultId;
  View heroView;
  final Map<String,String> toolIndex=new HashMap<>();
  final Map<String,Integer> iconIDs=new HashMap<>();
  int BLUE = 0xff315ce3, INK = 0xff17233c, MUTED = 0xff62708a, BG = 0xfff3f5fa,
                   WHITE = Color.WHITE, SOFT = 0xffe8edff;
  static final String[] groups = {"pages", "export", "input", "optimize", "protect", "edit"};
  static final String[] names = {
      "整理页面", "从 PDF 转换", "文件转换", "优化文档", "保护与处理", "阅读与编辑"};
  static final String[] badges = groups;
  int[] colors = {0xff6554d8, BLUE, 0xff047961, 0xffbb5b09, 0xffb24171, 0xff186c97};
  final Map<String, JSONArray> catalog = new LinkedHashMap<>();
  final ExecutorService worker = Executors.newSingleThreadExecutor();
  LinearLayout root, body;
  FrameLayout frame;
  JSONObject doc;
  volatile String active = "";
  boolean fuzzySearch;
  String group = "", queued = "", title = "", query = "", part = "", invite = "", search = "";
  boolean dirty = false, merging = false, tools = false, savingOriginalFormat = false;
  volatile boolean canceled = false;
  boolean allowCancel;
  int page = 0, offset = 0;
  File output, pending;
  String pendingName;
  Bitmap image;
  private ImageView readerPaper;
  private TextView readerCounter;
  private String readerId;
  private static final android.view.animation.Interpolator ARRIVE =
      new android.view.animation.PathInterpolator(.18f, .78f, .22f, 1f);

  void enter(View view, int direction) {
    view.animate().cancel();
    view.setAlpha(1);
    view.setTranslationX(0);
    view.setTranslationY(0);
    if (!android.animation.ValueAnimator.areAnimatorsEnabled()) return;
    view.setAlpha(direction == 0 ? .76f : .84f);
    if (direction == 0) view.setTranslationY(dp(5));
    else view.setTranslationX(direction * dp(9));
    view.animate().alpha(1).translationX(0).translationY(0)
        .setInterpolator(ARRIVE).setDuration(direction == 0 ? 148 : 132).start();
  }
  int dp(float n) {
    return Math.round(n * getResources().getDisplayMetrics().density);
  }
  GradientDrawable shape(int color, int rad) {
    GradientDrawable d = new GradientDrawable();
    d.setColor(color);
    d.setCornerRadius(dp(rad));
    return d;
  }
  void pad(View v, int x, int y) {
    v.setPadding(dp(x), dp(y), dp(x), dp(y));
  }
  LinearLayout stack(boolean row) {
    LinearLayout l = new LinearLayout(this);
    l.setOrientation(row ? 0 : 1);
    l.setGravity(Gravity.CENTER_VERTICAL);
    return l;
  }
  void flex(LinearLayout l, View v) {
    l.addView(v, new LinearLayout.LayoutParams(0, -2, 1));
  }
  void gap(LinearLayout l, int n) {
    l.addView(new Space(this), dp(n), dp(n));
  }
  TextView text(String s, int size, int color, boolean bold) {
    TextView v = new TextView(this);
    v.setText(s);
    v.setTextSize(size);
    v.setTextColor(color);
    if (bold)
      v.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
    return v;
  }
  void click(View v, Runnable r) {
    v.setFocusable(true);
    v.setOnClickListener(w -> r.run());
    android.util.TypedValue t = new android.util.TypedValue();
    getTheme().resolveAttribute(android.R.attr.selectableItemBackground, t, true);
    v.setForeground(getDrawable(t.resourceId));
  }
  TextView button(String s, boolean primary, Runnable r) {
    TextView t = text(s, 15, primary ? WHITE : BLUE, true);
    t.setGravity(Gravity.CENTER);
    t.setMinHeight(dp(48));
    pad(t, 10, 8);
    t.setBackground(shape(primary ? BLUE : WHITE, 15));
    click(t, r);
    return t;
  }
  View mark(String s, int c) {
    Integer icon=iconIDs.get(s);
    if(icon!=null && icon!=0){
      ImageView view=new ImageView(this);
      view.setImageResource(icon);
      view.setColorFilter(c);
      view.setBackground(shape((c & 0xffffff)|0x18000000,13));
      pad(view,9,9);
      view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
      return view;
    }
    if (s.equals("W") || s.equals("X")) {
      TextView t = text(s, 20, c, true);
      t.setGravity(Gravity.CENTER);
      t.setBackground(shape((c & 0xffffff) | 0x14000000, 12));
      return t;
    }
    View v = new View(this) {
      final Paint pen = new Paint(Paint.ANTI_ALIAS_FLAG);
      protected void onDraw(Canvas canvas) {
        canvas.scale(getWidth() / 40f, getHeight() / 40f);
        pen.setStyle(Paint.Style.STROKE);
        pen.setStrokeWidth(1.8f);
        pen.setStrokeCap(Paint.Cap.ROUND);
        pen.setStrokeJoin(Paint.Join.ROUND);
        pen.setColor(c);
        switch (s) {
          case "pages":
          case "merge":
            canvas.drawRoundRect(14, 10, 28, 26, 2, 2, pen);
            canvas.drawLines(new float[] {10, 14, 10, 29, 10, 29, 24, 29}, pen);
            canvas.drawLine(18, 18, 24, 18, pen);
            if (s.equals("merge"))
              canvas.drawLine(21, 15, 21, 21, pen);
            else
              canvas.drawLine(18, 22, 22, 22, pen);
            break;
          case "compress":
          case "optimize":
            for (int r = 0; r < 4; r++) {
              canvas.drawLines(new float[] {11, 16, 16, 16, 16, 16, 16, 11, 11, 11, 16, 16}, pen);
              canvas.rotate(90, 20, 20);
            }
            break;
          case "input":
          case "export":
            canvas.drawLines(new float[] {11, 20, 11, 28, 11, 28, 29, 28, 29, 28, 29, 20}, pen);
            if (s.equals("input"))
              canvas.rotate(180, 20, 17);
            canvas.drawLines(new float[] {20, 11, 20, 23, 20, 11, 15, 16, 20, 11, 25, 16}, pen);
            break;
          case "protect":
            canvas.drawRoundRect(12, 17, 28, 29, 3, 3, pen);
            canvas.drawArc(15, 10, 25, 24, 180, 180, false, pen);
            canvas.drawLine(20, 22, 20, 24, pen);
            break;
          default:
            canvas.rotate(40, 20, 20);
            canvas.drawRoundRect(17, 9, 23, 26, 1, 1, pen);
            canvas.drawLines(new float[] {17, 26, 20, 30, 20, 30, 23, 26, 17, 14, 23, 14}, pen);
        }
      }
    };
    v.setBackground(shape((c & 0xffffff) | 0x14000000, 12));
    return v;
  }
  void row(LinearLayout parent, String icon, int c, String name, String sub, Runnable action) {
    LinearLayout l = stack(true);
    pad(l, 14, 12);
    l.addView(mark(icon, c), dp(42), dp(42));
    gap(l, 13);
    LinearLayout labels = stack(false);
    labels.addView(text(name, 16, INK, true));
    if (!sub.isEmpty()) {
      gap(labels, 3);
      labels.addView(text(sub, 12, MUTED, false));
    }
    flex(l, labels);
    gap(l, 6);
    l.addView(text("›", 23, MUTED, false));
    click(l, action);
    parent.addView(l);
  }
  EditText field(String hint, String value) {
    EditText v = new EditText(this);
    v.setHint(hint);
    v.setTextColor(INK);v.setHintTextColor(MUTED);
    v.setText(value);
    v.setSingleLine();
    v.setTextSize(16);
    v.setBackground(shape(WHITE, 14));
    pad(v, 14, 12);
    v.setMinHeight(dp(49));
    return v;
  }
  void toast(String s) {
    s=Words.get(s);
    Toast.makeText(this, s, Toast.LENGTH_LONG).show();
  }
  void screen() {
    readerPaper = null;
    editStrip = null;
    readerControls = null;
    editingPage = false;
    readerCounter = null;
    readerId = null;
    root.removeAllViews();
    heroView=null;
    root.setBackgroundColor(doc==null && !tools ? BG : Color.TRANSPARENT);
    pad(root, 16, 10);
    enter(root, 0);
  }
  void scroll() {
    ScrollView sv = new ScrollView(this);
    sv.setVerticalScrollBarEnabled(false);
    body = stack(false);
    sv.addView(body);
    root.addView(sv, new LinearLayout.LayoutParams(-1, 0, 1));
  }
  void bar(String name, String right, Runnable fn) {
    LinearLayout l = stack(true);
    l.addView(button(Words.get("‹ 返回"), false, this::back));
    gap(l, 10);
    TextView t = text(name, 17, INK, true);
    t.setSingleLine();
    t.setEllipsize(TextUtils.TruncateAt.MIDDLE);
    t.setGravity(Gravity.CENTER);
    flex(l, t);
    gap(l, 10);
    if(doc!=null && Words.get("导出").equals(right)){
      TextView more=button("•••",false,()->options(Words.get("更多"),
        new String[]{Words.get("打印"),Words.get("预览和识别缓存")},i->{
          if(i==0)op("print",r->SystemPrint.start(this,r,title));
          else op("storage",r->new AlertDialog.Builder(this)
            .setTitle(Words.get("预览和识别缓存"))
            .setMessage(android.text.format.Formatter.formatFileSize(this,r.optLong("cacheBytes")))
            .setNegativeButton(Words.get("取消"),null)
            .setPositiveButton(Words.get("清理缓存"),(d,w)->op("storage",cleared->
              toast(android.text.format.Formatter.formatFileSize(this,cleared.optLong("cacheBytes"))),"clearCache",true)).show());
        }));
      more.setContentDescription(Words.get("更多"));
      l.addView(more);
    }
    l.addView(button(right, false, fn));
    root.addView(l);
    gap(root, 12);
  }
  // Share the serial worker with foreground actions, but never display a
  // progress overlay or close an editor for an automatic refresh.
  private int syncFailures;
  private long rapidUntil;
  private long syncRevision = -1;
  private boolean polling;
  private final Runnable refresh = new Runnable() {
    public void run() {
      if (isDestroyed() || isFinishing()) return;
      boolean room = doc != null && (doc.optBoolean("guest") || doc.optBoolean("hosting"));
      long now = android.os.SystemClock.elapsedRealtime();
      long revision = room ? doc.optLong("revision") : -1;
      if (revision != syncRevision) {
        syncRevision = revision;
        rapidUntil = now + 3000;
      }
      boolean rapid = room && now < rapidUntil && syncFailures == 0 && hasWindowFocus() && !tools;
      frame.postDelayed(this, rapid ? 65L : 650L << syncFailures);
      if (doc == null || polling || !active.isEmpty() || tools || inputDock!=null || !hasWindowFocus()
          || (!doc.optBoolean("guest") && !doc.optBoolean("hosting"))) return;
      final JSONObject current = doc;
      final JSONObject q = obj("op",doc.optBoolean("guest")?"sync":"info",
          "documentId",current.optString("documentId"),"revision",current.optLong("revision"));
      polling = true;
      worker.execute(() -> {
        JSONObject result;
        try { result=Core.call(Main.this,q); }
        catch(Exception e){result=obj("error",String.valueOf(e.getMessage()));}
        final JSONObject next=result;
        runOnUiThread(() -> {
          polling=false;
          if(isDestroyed() || doc!=current) return;
          if(next.has("error")){
            if(next.optString("error").contains("COLLAB_CONFLICT")) {
              syncFailures=0;
              toast(Words.get("请在协作面板查看待确认修改，核对最新文档后再提交"));
              return;
            }
            else if(syncFailures==0) toast(Words.get("协作暂时中断，保留当前文档并自动重试"));
            syncFailures=Math.min(5,syncFailures+1);
            return;
          }
          if(syncFailures>0) toast(Words.get("协作已恢复"));
          syncFailures=0;
          if(active.isEmpty() && !tools && hasWindowFocus() && next.optLong("revision")>doc.optLong("revision")){
            doc=next;dirty=true;render(Math.min(page,doc.optInt("pages")-1),()->{});
          }
        });
      });
    }
  };
  @Override protected void onResume(){
    super.onResume();appearance.resume();syncFailures=0;syncRevision=-1;frame.removeCallbacks(refresh);frame.post(refresh);
  }
  @Override protected void onPause(){
    if(typing!=null)typing.flush();
    appearance.pause();frame.removeCallbacks(refresh);super.onPause();
  }
  protected void onCreate(Bundle b) {
    super.onCreate(b);
    Words.load(this);
    getWindow().setStatusBarColor(BG);
    getWindow().setNavigationBarColor(BG);
    frame = new FrameLayout(this);
    frame.setBackgroundColor(BG);
    frame.setSystemUiVisibility(
        View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    frame.setOnApplyWindowInsetsListener((v, i) -> {
      v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(),
          i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
      return i;
    });
    root = stack(false);
    frame.addView(root);
    setContentView(frame);
    try (InputStream in = getAssets().open("tools.json");
         ByteArrayOutputStream out = new ByteArrayOutputStream()) {
      Core.copy(in, out, 100000);
      JSONArray a = new JSONArray(out.toString("UTF-8"));
      for (int i = 0; i < a.length(); i++) {
        JSONArray t = a.getJSONArray(i);
        String id=t.getString(0);
        String sourceTitle=t.optString(1);
        t.put(1,Words.get(sourceTitle)).put(3,Words.get(t.optString(3)));
        catalog.put(id,t);
        toolIndex.put(id,normalizeTool(id+"|"+sourceTitle+"|"+t.optString(1)+"|"+t.optString(3)+"|"+t.optString(4)));
        iconIDs.put(id,getResources().getIdentifier("tool_"+id,"drawable",getPackageName()));
      }
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
    profile=new Profile(this);
    appearance=new Appearance(this);
    home();
    appearance.welcome();
  }
  void recoveryList() {
    queued = "";
    pending = null;
    execute(() -> send(obj("op","recoveries")), r -> {
      JSONArray rows = r.optJSONArray("entries");
      if (rows == null || rows.length() == 0) {toast(Words.get("没有待恢复的本机副本")); return;}
      String[] labels = new String[rows.length()];
      for (int i = 0; i < labels.length; i++) {
        JSONObject item = rows.optJSONObject(i);
        String key = item.optString("key");
        labels[i] = key.substring(key.lastIndexOf('.') + 1).toUpperCase(Locale.ROOT) + " · "
            + java.text.DateFormat.getDateTimeInstance().format(new Date(item.optLong("modified")*1000));
      }
      options(Words.get("恢复自动保存"), labels, i -> {
        String key = rows.optJSONObject(i).optString("key");
        new AlertDialog.Builder(this).setTitle(labels[i])
          .setPositiveButton(Words.get("恢复"),(d,w) -> recover(key,""))
          .setNegativeButton(Words.get("取消"),null)
          .setNeutralButton(Words.get("删除副本"),(d,w) -> new AlertDialog.Builder(this)
            .setTitle(Words.get("永久删除本机副本？")).setNegativeButton(Words.get("取消"),null)
            .setPositiveButton(Words.get("删除"),(a,b) -> execute(() -> send(obj("op","forgetRecovery","key",key)),
              ignored -> recoveryList())).show()).show();
      });
    });
  }
  String recoveryKey = "";
  void recover(String key,String password) {
    recoveryKey = key;
    execute(() -> send(obj("op","recover","key",key,"password",password)), r -> {
      recoveryKey = "";
      typingSource=password.isEmpty()?r.optString("documentId"):"";
      title = Words.get("已恢复.") + r.optString("format");
      doc = r;
      dirty = true;
      page = offset = 0;
      part = query = search = "";
      image = null;
      showDocument();
      if (doc.has("pages")) render(0, () -> {});
    });
  }
  void home() {
    tools = false;
    group = "";
    screen();
    LinearLayout top = stack(true);
    top.addView(profile.button());
    gap(top,9);
    TextView brand = text("Better PDF", 24, INK, true);
    brand.setSingleLine();
    brand.setAutoSizeTextTypeUniformWithConfiguration(15,24,1,android.util.TypedValue.COMPLEX_UNIT_SP);
    flex(top,brand);
    TextView create =
        button("＋", false, () -> options(Words.get("新建"), new String[] {Words.get("Word 文档"), Words.get("Excel 表格")}, i -> {
          execute(() -> send(obj("op", "create", "format", i == 0 ? "docx" : "xlsx")), r -> {
            doc = r;
            typingSource=r.optString("documentId");
            title = i == 0 ? Words.get("新建文档.docx") : Words.get("新建表格.xlsx");
            dirty = true;
            page = offset = 0;
            part = query = search = queued = "";
            showDocument();
            if (i == 0)
              editor(doc.optJSONArray("items").optJSONObject(0));
          });
        }));
    create.setContentDescription(Words.get("新建"));
    top.addView(create);
    gap(top, 6);
    top.addView(button(Words.get("协作"), false, this::collab));
    root.addView(top);
    gap(root, 15);
    scroll();
    TextView findTool=button(Words.get("搜索工具、格式或用途"),false,()->menu("",true));
    findTool.setTextColor(MUTED);findTool.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
    findTool.setCompoundDrawablesRelativeWithIntrinsicBounds(android.R.drawable.ic_menu_search,0,0,0);
    findTool.setCompoundDrawableTintList(android.content.res.ColorStateList.valueOf(MUTED));
    findTool.setCompoundDrawablePadding(dp(10));
    body.addView(findTool);gap(body,14);
    LinearLayout hero = stack(true);
    pad(hero, 21, 23);
    heroView=hero;appearance.paintHero(hero);
    LinearLayout left = stack(false);
    left.addView(text(Words.get("打开文档"), 25, Color.WHITE, true));
    gap(left, 5);
    left.addView(text("PDF  ·  Word  ·  Excel  ·  PPT", 13, 0xffe3ebff, false));
    gap(left, 20);
    left.addView(text(Words.get("从设备中选择   →"), 15, Color.WHITE, true));
    flex(hero, left);
    View paper = new View(this) {
      protected void onDraw(Canvas c) {
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        c.scale(getWidth() / 100f, getHeight() / 110f);
        c.save();
        c.rotate(-12, 50, 55);
        p.setColor(0x58ffffff);
        c.drawRoundRect(9, 13, 72, 100, 8, 8, p);
        c.restore();
        c.rotate(10, 50, 55);
        p.setColor(Color.WHITE);
        c.drawRoundRect(26, 8, 90, 94, 8, 8, p);
        p.setColor(0xffc8d5ff);
        for (int i = 0; i < 3; i++) c.drawRoundRect(37, 26 + i * 10, 78 - i * 5, 30 + i * 10, 2, 2, p);
        p.setColor(0xfff05b66);
        c.drawRoundRect(15, 58, 66, 82, 5, 5, p);
        p.setColor(Color.WHITE);
        p.setTextSize(15);
        p.setFakeBoldText(true);
        c.drawText("PDF", 25, 75, p);
      }
    };
    hero.addView(paper, dp(96), dp(106));
    click(hero, () -> pick("", false));
    body.addView(hero);
    gap(body,10);
    body.addView(button(Words.get("智能扫描    ·    拍摄或导入照片"),false,()->{scanner=new ScanStudio(this);scanner.show();}));
    gap(body, 23);
    LinearLayout extras=stack(true);
    flex(extras,button(Words.get("恢复自动保存"),false,this::recoveryList));
    gap(extras,8);flex(extras,button(Words.get("个性化主题"),false,appearance::picker));
    body.addView(extras);
    gap(body, 12);
    body.addView(text(Words.get("常用工具"), 19, INK, true));
    gap(body, 12);
    LinearLayout quick = stack(true);
    String[] ids = profile.shortcuts();
    for (int i = 0; i < ids.length; i++) {
      String id = ids[i];
      LinearLayout tile = stack(false);
      tile.setGravity(Gravity.CENTER);
      tile.setBackground(shape(WHITE, 17));
      pad(tile, 0, 13);
      tile.addView(mark(id, colors[Arrays.asList(groups).indexOf(catalog.get(id).optString(2))]), dp(40), dp(40));
      gap(tile, 7);
      String label = catalog.get(id).optString(1).replace(Words.get("PDF 转 "), Words.get("转 ")).replace(" PDF", "");
      TextView caption = text(label, 13, INK, true);
      caption.setMaxLines(2);
      caption.setEllipsize(TextUtils.TruncateAt.END);
      caption.setGravity(Gravity.CENTER);
      tile.addView(caption);
      click(tile, () -> choose(id));
      if (i > 0)
        gap(quick, 8);
      flex(quick, tile);
    }
    body.addView(quick);
    gap(body, 22);
    profile.home(body);
    LinearLayout title = stack(true);
    flex(title, text(Words.get("工具分类 · ")+catalog.size(), 19, INK, true));
    title.addView(button(Words.get("全部工具  ›"), false, () -> menu("")));
    body.addView(title);
    gap(body, 10);
    categories(body);
    body.addView(button(Words.get("新手教程"),false,appearance::tour));
    String version = installedVersion();
    TextView about = text("Better PDF   ·   " + version + Words.get("   ·   开源许可"), 13, MUTED, false);
    about.setGravity(Gravity.CENTER);
    pad(about, 4, 12);
    click(about,
        ()
            -> new AlertDialog.Builder(this)
                   .setTitle("Better PDF")
                   .setMessage(Words.get("本地文档工具 · Android ")
                       + version + Words.get("\n\n文件保留在设备上。使用协作功能时，会通过局域网向加入者共享文档。\n")
                       + "\nA"
                       + Words.get("GPL-3.0 · 使用 MuPDF 和 Tesseract。许可证和组件清单随应用内置。\n\n源码  ")
                       + "github.com/Starry331/BetterPDF")
                   .setPositiveButton(Words.get("完成"), null)
                   .show());
    body.addView(about);
  }
  String installedVersion() {
    try {
      return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
    } catch (android.content.pm.PackageManager.NameNotFoundException unavailable) {
      return "";
    }
  }
  void categories(LinearLayout into) {
    int columns = getResources().getConfiguration().fontScale > 1.25f ? 2
        : getResources().getConfiguration().screenWidthDp >= 640 ? 5 : 3;
    for (int i=0;i<groups.length;i++) {
      final int k=i;
      LinearLayout list=stack(false);
      list.setBackground(shape(WHITE,18));
      LinearLayout heading=stack(true);
      pad(heading,14,10);
      flex(heading,text(Words.get(names[i]),16,INK,true));
      heading.addView(text("›",22,MUTED,false));
      click(heading,()->menu(groups[k]));
      list.addView(heading);
      if (doc!=null && groups[i].equals("input")) {
        TextView hint=text(Words.get("另选文件转换，当前文档不变。文件转图片导出首页。"),13,MUTED,false);
        pad(hint,14,6);list.addView(hint);
      }
      LinearLayout line=null;
      int count=0;
      for(JSONArray t:catalog.values()) {
        if(!t.optString(2).equals(groups[i])) continue;
        if(count++%columns==0) {line=stack(true);list.addView(line);}
        String id=t.optString(0);
        LinearLayout tile=stack(false);
        tile.setGravity(Gravity.CENTER_HORIZONTAL);
        pad(tile,2,6);
        tile.addView(mark(id,colors[i]),dp(38),dp(38));
        gap(tile,5);
        TextView label=text(t.optString(1),13,INK,false);
        label.setGravity(Gravity.CENTER_HORIZONTAL);
        label.setMinLines(2);
        tile.addView(label);
        click(tile,()->choose(id));
        flex(line,tile);
      }
      if(line!=null)while(count++%columns!=0)flex(line,new Space(this));
      into.addView(list);
      gap(into,12);
    }
  }
  static String normalizeTool(String raw){
    return java.text.Normalizer.normalize(raw,java.text.Normalizer.Form.NFKC)
        .toLowerCase(Locale.ROOT).replaceAll("[\\s_./-]+","");
  }
  void menu(String category){menu(category,false);}
  void menu(String category, boolean focus) {
    tools = true;
    group = category;
    screen();
    int pos = Arrays.asList(groups).indexOf(category);
    bar(pos < 0 ? Words.get("全部工具") : Words.get(names[pos]), Words.get("完成"), this::showDocument);
    EditText filter = field(Words.get("搜索工具或格式"), "");
    filter.setFilters(new InputFilter[]{new InputFilter.LengthFilter(96)});
    filter.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
    root.addView(filter);
    gap(root, 12);
    scroll();
    LinearLayout list = body;
    Map<String,View> rows=new LinkedHashMap<>();
    Runnable draw = () -> {
      String term = filter.getText().toString().trim();
      if (category.isEmpty() && term.isEmpty()) {
        list.removeAllViews();list.setBackground(null);categories(list);
        return;
      }
      String[] words=term.split("\\s+");
      for(int k=0;k<words.length;k++)words[k]=normalizeTool(words[k]);
      if(list.getChildCount()==0 || rows.isEmpty() || !rows.containsValue(list.getChildAt(0))){
        list.removeAllViews();list.setBackground(shape(WHITE, 18));
        if(rows.isEmpty()) {
          for (JSONArray t : catalog.values()) {
            String id=t.optString(0),kind=t.optString(2);

            int i=Arrays.asList(groups).indexOf(kind);
            row(list,id,colors[i],t.optString(1),t.optString(3),()->choose(id));
            rows.put(id,list.getChildAt(list.getChildCount()-1));
          }
        }else for(View r:rows.values())list.addView(r);
        TextView empty=text(Words.get("没有匹配的工具，试试「压缩」或「扫描件」"),15,MUTED,false);
        pad(empty,18,18);list.addView(empty);
      }
      boolean found=false;
      for(Map.Entry<String,View> entry:rows.entrySet()){
        String id=entry.getKey();
        boolean ok=!term.isEmpty() || category.isEmpty() || category.equals(catalog.get(id).optString(2));
        for(String word:words)if(!toolIndex.get(id).contains(word)){ok=false;break;}
        entry.getValue().setVisibility(ok?View.VISIBLE:View.GONE);
        found|=ok;
      }
      list.getChildAt(list.getChildCount()-1).setVisibility(found?View.GONE:View.VISIBLE);
    };
    filter.addTextChangedListener(new TextWatcher() {
      public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
      public void onTextChanged(CharSequence s, int a, int b, int c) {}
      public void afterTextChanged(Editable s) {draw.run();}
    });
    filter.setOnEditorActionListener((v,action,event)->{
      if(filter.length()==0)return false;
      for(View r:rows.values())if(r.getVisibility()==View.VISIBLE){r.performClick();return true;}
      return false;
    });
    draw.run();
    if(focus)filter.post(()->{
      filter.requestFocus();
      getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(filter,0);
    });
  }
  void choose(String id) {
    if (doc == null || catalog.get(id).optString(2).equals("input"))
      pick(id, false);
    else {
      showDocument();
      tool(id);
    }
  }
  void pick(String id, boolean merge) {
    queued = id;
    merging = merge;
    Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE);
    if (!merge && id.equals("ocr")) {
      i.setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES,
          new String[] {"application/pdf", "image/png", "image/jpeg"});
    } else {
      boolean pdfOnly = merge || !id.isEmpty() && !catalog.get(id).optString(2).equals("input");
      i.setType(pdfOnly ? "application/pdf" : "*/*");
    }
    i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
    startActivityForResult(i, 1);
  }
  interface Job {
    JSONObject run() throws Exception;
  }
  interface Result {
    void receive(JSONObject r);
  }
  void execute(Job work, Result callback) {
    execute(work, callback, true);
  }
  void execute(Job work, Result callback, boolean canCancel) {
    execute(work, callback, canCancel, false);
  }
  void execute(Job work, Result callback, boolean canCancel, boolean deferOverlay) {
    if (!active.isEmpty())
      return;
    String key = UUID.randomUUID().toString();
    active = key;
    canceled = false;
    allowCancel = canCancel;
    final View[] overlay = new View[1];
    Runnable show = () -> {
      if (!key.equals(active) || isDestroyed()) return;
      LinearLayout banner = stack(true);
      banner.setBackground(shape(WHITE, 20));
      pad(banner, 20, 15);
      banner.addView(new ProgressBar(this), dp(30), dp(30));
      gap(banner, 12);
      flex(banner, text(canCancel ? Words.get("正在处理…") : Words.get("正在保存…"), 16, INK, true));
      if (canCancel)
        banner.addView(button(Words.get("取消"), false, () -> {
          canceled = true;
          Core.cancel(key);
        }));
      FrameLayout shade = new FrameLayout(this);
      shade.setClickable(true);
      shade.setBackgroundColor(0x40172436);
      FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(-1, -2, Gravity.CENTER);
      params.setMargins(dp(26), 0, dp(26), 0);
      shade.addView(banner, params);
      overlay[0] = shade;
      frame.addView(shade);
    };
    if (deferOverlay) frame.postDelayed(show, 165);
    else show.run();
    worker.execute(() -> {
      JSONObject data;
      try {
        data = work.run();
      } catch (Exception e) {
        String msg = e.getMessage();
        data = obj("error", msg == null || msg.contains("/") ? Words.get("无法处理此文件") : msg);
      }
      JSONObject r = data;
      runOnUiThread(() -> {
        frame.removeCallbacks(show);
        if (overlay[0] != null) frame.removeView(overlay[0]);
        active = "";
        if (isDestroyed())
          return;
        Runnable retry = restoreDraft;
        restoreDraft = null;
        if (r.has("error")) {
          if (retry != null)
            retry.run();
          String s = r.optString("error");
          if (s.equals("FUZZY_QUERY_TOO_LONG")) s = Words.get("模糊查找最多支持 63 个字符");
          if (s.equals("PASSWORD_REQUIRED"))
            ask(Words.get("打开密码"), Words.get("密码"), "", true, v -> { if(pending==null&&!recoveryKey.isEmpty()) recover(recoveryKey,v); else open(v); });
          else if (!s.equals("CANCELLED"))
            toast(s);
        } else
          callback.receive(r);
      });
    });
  }
  JSONObject send(JSONObject args) throws Exception {
    if (canceled)
      throw new IOException("CANCELLED");
    return Core.call(this, args.put("requestId", active));
  }
  Runnable restoreDraft;
  void op(String operation, Result callback, Object... args) {
    JSONObject o = obj(args);
    if(doc!=null && !doc.has("pages") && ("edit".equals(operation)||"undo".equals(operation)||"redo".equals(operation))) {
      try { o.put("offset",offset).put("part",part).put("query",query); }
      catch(JSONException invalid){ toast(Words.get("无法读取当前范围")); return; }
    }
    execute(()
                -> send(o.put("op", operation)
                            .put("page", page)
                            .put("documentId", doc.optString("documentId"))
                            .put("revision", doc.optLong("revision"))),
        callback);
  }
  protected void onActivityResult(int code, int result, Intent intent) {
    super.onActivityResult(code, result, intent);
    if(code==5 || code==6){if(scanner!=null)scanner.result(code,result,intent);return;}
    if (code == Profile.PHOTO) {
      if (result==RESULT_OK && intent!=null && intent.getData()!=null) profile.setPhoto(intent.getData());
      return;
    }
    if (code == 3) {
      JSONObject target = pendingObject;
      pendingObject = null;
      if (target != null && doc != null) {
        if (result == RESULT_OK && intent != null && intent.getData() != null)
          replacePicture(intent.getData(), target);
        else
          objectPanel(target);
      }
      return;
    }
    if (result != RESULT_OK || intent == null || intent.getData() == null)
      return;
    Uri uri = intent.getData();
    if (code == 2) {
      execute(
          ()
              -> {
            try (InputStream in = new FileInputStream(output);
                 OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
              Core.copy(in, out, Long.MAX_VALUE);
            }
            profile.history.saved(resultId, uri);
            return obj();
          },
          r
          -> {
            if (savingOriginalFormat)
              dirty = false;
            toast(Words.get("副本已保存"));
          },
          false);
      return;
    }
    if (code == 1) importDocument(uri, false);
  }
  void reopen(Uri uri) {
    queued = "";
    merging = false;
    importDocument(uri, true);
  }
  private void importDocument(Uri uri, boolean recent) {
    if (!"content".equals(uri.getScheme())) { toast(Words.get("请重新选择文件")); return; }
    execute(
        ()
            -> {
          String name = null;
          try (Cursor c = getContentResolver().query(
                   uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst())
              name = c.getString(0);
          } catch (RuntimeException e) {
            throw new IOException(Words.get("无法访问文件，请重新选择文件"));
          }
          if (recent && name==null) throw new IOException(Words.get("文件已移动或访问权限已过期，请重新选择文件"));
          if (name == null || !name.matches("(?s).+\\.[A-Za-z0-9]{1,6}"))
            throw new IOException(Words.get("请选择支持的文件格式"));
          String suffix = name.substring(name.lastIndexOf('.')).toLowerCase(Locale.ROOT);
          if (!queued.isEmpty()) {
            String allowed = null;
            switch (queued) {
              case "word_pdf":
                allowed = ".docx";
                break;
              case "ppt_pdf":
                allowed = ".pptx";
                break;
              case "excel_pdf":
                allowed = ".xlsx";
                break;
              case "ocr":
                allowed = ".pdf .png .jpg .jpeg";
                break;
              case "images_pdf":
                allowed = ".png .jpg .jpeg";
                break;
              case "epub_pdf":
                allowed = ".epub";
                break;
              case "caj_pdf":
                allowed = ".caj .hn .nh";
                break;
            }
            if (allowed != null && !Arrays.asList(allowed.split(" ")).contains(suffix))
              throw new IOException(catalog.get(queued).optString(3));
          }
          Core.init(this);
          if (pending != null)
            pending.delete();
          pending = File.createTempFile("import", suffix, new File(getCacheDir(), "workspace"));
          pendingSource = merging ? null : uri;
          pendingName = name;
          try (InputStream in = getContentResolver().openInputStream(uri);
               OutputStream out = new FileOutputStream(pending)) {
            Core.copy(in, out, 512L << 20, () -> canceled);
          } catch (Exception e) {
            pending.delete();
            if(recent && (e instanceof FileNotFoundException || e instanceof SecurityException))
              throw new IOException(Words.get("文件已移动或访问权限已过期，请重新选择文件"));
            throw e;
          }
          return obj();
        },
        r -> {
          if (canceled) {
            pending.delete();
            return;
          }
          if (merging)
            op("merge", merged -> {
              pending.delete();
              publish(merged, Words.get("合并 PDF"));
            }, "path", pending.getPath());
          else
            open("");
        });
  }
  void open(String password) {
    boolean convert = !queued.isEmpty() && catalog.get(queued).optString(2).equals("input");
    execute(() -> {
          if (doc != null && convert) {
            return send(obj("op","convert_input","kind",queued,"path",pending.getPath(),
                "password",password,"documentId",doc.optString("documentId"),"revision",doc.optLong("revision")));
          }
          JSONObject result = send(obj("op", "open", "path", pending.getPath(),
              "convert", convert, "password", password));
          profile.history.opened(pendingSource, pendingName);
          return result;
        },
        r -> {
          pending.delete();
          if(doc==null || !convert)typingSource=password.isEmpty() && pendingSource!=null ? pendingSource.toString():"";
          pendingSource = null;
          if(doc!=null && convert){
            String action=catalog.get(queued).optString(1);
            queued="";
            showDocument();
            publish(r,action,pendingName);
            return;
          }
          title = pendingName;
          doc = r;
          dirty = false;
          page = offset = 0;
          part = query = search = "";
          image = null;
          String id = queued;
          queued = "";
          showDocument();
          if (doc.has("pages"))
            render(0, () -> {
              if (!id.isEmpty())
                tool(id);
            });
        });
  }
  void saveCopy() {
    op("save", r -> {
      publish(r,Words.get("导出副本"));
      savingOriginalFormat = true;
    });
  }
  void publish(JSONObject r, String operation) { publish(r,operation,title); }
  void publish(JSONObject r, String operation, String sourceName) {
    savingOriginalFormat = false;
    output = new File(r.optString("path"));
    String ext = output.getName().substring(output.getName().lastIndexOf('.'));
    String name = sourceName.replaceFirst("\\.[^.]+$", "") + Words.get("-副本") + ext;
    resultId = profile.history.generated(sourceName,operation,name);
    String message =
        name + "\n" + (r.has("before") ? size(r.optLong("before")) + " → " : "") + size(output.length());
    JSONArray warnings = r.optJSONArray("warnings");
    if (warnings != null)
      for (int i = 0; i < warnings.length(); i++) message += "\n" + warnings.optString(i);
    AlertDialog.Builder report=new AlertDialog.Builder(this)
        .setTitle(Words.get("导出完成"))
        .setView(r.has("originalImage") ? new PageTools(this).comparison(r) : (View)null)
        .setMessage(message)
        .setNegativeButton(Words.get("关闭"), null)
        .setPositiveButton(Words.get("保存到文件"),
            (d, w) -> {
              String type =
                  android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext.substring(1));
              startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT)
                                         .addCategory(Intent.CATEGORY_OPENABLE)
                                         .setType(type == null ? "application/octet-stream" : type)
                                         .putExtra(Intent.EXTRA_TITLE, name),
                  2);
            });
    JSONArray review=r.optJSONArray("review");
    if(review!=null && review.length()>0){
      report.setNeutralButton(review.optJSONObject(0).optBoolean("office")?Words.get("核对首页"):Words.get("核对问题页"),null);
      AlertDialog dialog=report.show();
      dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v->new PageTools(this).review(review));
    }else report.show();
  }
  String size(long bytes) {
    return android.text.format.Formatter.formatShortFileSize(this, bytes);
  }
  interface Input {
    void accept(String v);
  }
  void ask(String title, String hint, String value, boolean password, Input ok) {
    EditText input = field(hint, value);
    if (password)
      input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
    new AlertDialog.Builder(this)
        .setTitle(title)
        .setView(input)
        .setNegativeButton(Words.get("取消"), null)
        .setPositiveButton(Words.get("确定"),
            (d, w) -> {
              String s = input.getText().toString();
              if (!s.trim().isEmpty())
                ok.accept(s);
            })
        .show();
  }
  void options(String title, String[] values, java.util.function.IntConsumer action) {
    new AlertDialog.Builder(this)
        .setTitle(title)
        .setItems(values, (d, n) -> action.accept(n))
        .setNegativeButton(Words.get("取消"), null)
        .show();
  }
  void export(String kind, Object... args) {
    Object[] all = Arrays.copyOf(args, args.length + 2);
    all[args.length] = "kind";
    all[args.length + 1] = kind;
    String id = Arrays.asList("light","balanced","strong","tiny").contains(kind) ? "compress" : kind;
    String action = catalog.containsKey(id) ? catalog.get(id).optString(1) : Words.get("整理页面");
    op("export", r -> publish(r,action), all);
  }
  void customOrder() {
        StringBuilder seq = new StringBuilder();
        for (int i = 1; i <= doc.optInt("pages"); i++) seq.append(i == 1 ? "" : ",").append(i);
        ask(Words.get("按新顺序输入全部页码"), Words.get("例如 2,1,3"), seq.toString(), false, s -> {
          try {
            JSONArray a = new JSONArray();
            for (String v : s.split("[,，]")) a.put(Integer.parseInt(v.trim()));
            export("reorder", "order", a);
          } catch (Exception e) {
            toast(Words.get("请使用逗号分隔页码"));
          }
        });
  }
  void tool(String id) {
    String label = catalog.get(id).optString(1);
    switch (id) {
      case "merge":
        pick(id, true);
        return;
      case "word_pdf":
      case "ppt_pdf":
      case "excel_pdf":
      case "images_pdf":
      case "epub_pdf":
      case "caj_pdf":
      case "file_pdf":
        op("save", r -> publish(r,label));
        return;
      case "file_images":
      case "png":
        op("png", r -> publish(r,label));
        return;
      case "ocr":
      case "to_docx":
      case "to_pptx":
      case "to_xlsx":
      case "to_txt":
      case "to_epub":
      case "to_md":
        options(label + Words.get(" · 扫描页识别"),
            new String[] {Words.get("自动识别"), Words.get("简体中文和英文"), Words.get("繁体中文和英文"), Words.get("英文")},
            i -> export(id, "language", new String[] {"auto", "chi_sim+eng", "chi_tra+eng", "eng"}[i]));
        return;
      case "compress":
        new PageTools(this).compression();
        return;
      case "rotate":
        options(Words.get("旋转第 ") + (page + 1) + Words.get(" 页"), new String[] {"90°", "180°", "270°"},
            i -> export(id, "angle", (i + 1) * 90));
        return;
      case "resize":
        String[] sizes = {"A4", "A5", "Letter"};
        options(label, sizes, i -> export(id, "size", sizes[i]));
        return;
      case "crop":
        ask(label, Words.get("每边裁剪点数 1–144"), "18", false, s -> {
          try {
            export(id, "inset", Integer.parseInt(s));
          } catch (Exception e) {
            toast(Words.get("请输入整数"));
          }
        });
        return;
      case "reorder":
        options(Words.get("整理页面"), new String[]{Words.get("手动排序"),Words.get("仅奇数页"),Words.get("仅偶数页"),Words.get("全部倒序"),Words.get("交错合并正面与逆序背面")}, i -> {
          if(i==0) customOrder();
          else export(new String[]{"","odd","even","reverse","duplex"}[i]);
        });
        return;
      case "protect":
        ask(Words.get("设置打开密码"), Words.get("密码"), "", true, s -> export(id, "password", s));
        return;
      case "watermark":
        ask(label, Words.get("输入单行文字"), "", false, s -> export(id, "text", s));
        return;
      case "remove_watermark":
        op("marks", r -> {
          JSONArray a = r.optJSONArray("pages");
          if (a == null || a.length() == 0) {
            toast(Words.get("没有识别到独立水印"));
            return;
          }
          new AlertDialog.Builder(this)
              .setTitle(Words.get("确认移除水印"))
              .setMessage(Words.get("影响页码 ") + a)
              .setNegativeButton(Words.get("取消"), null)
              .setPositiveButton(Words.get("导出副本"), (d, w) -> export(id, "confirmed", a))
              .show();
        });
        return;
      case "text":
        options(Words.get("文档文字"), new String[] {Words.get("全文查找"), Words.get("模糊查找"), Words.get("提取本页文字")}, i -> {
          boolean fuzzy = i == 1;
          if (i < 2)
            ask(fuzzy ? Words.get("模糊查找") : Words.get("全文查找"), fuzzy ? Words.get("允许少量错字，最多 63 个字符") : Words.get("查找下一个匹配页"), search, false, s -> {
              boolean next = s.equals(search) && fuzzy == fuzzySearch;
              fuzzySearch = fuzzy;
              search = s;
              int start = (page + (next ? 1 : 0)) % doc.optInt("pages");
              execute(()
                          -> send(obj("op", "find", "query", s, "fuzzy", fuzzy, "page", start, "documentId",
                              doc.getString("documentId"), "revision", doc.getLong("revision"))),
                  r -> {
                    if (r.isNull("page"))
                      toast(Words.get("没有找到匹配文字"));
                    else
                      render(r.optInt("page"), () -> toast(r.optString("match")));
                  });
            });
          else
            op("text", r -> {
              TextView v = text(r.optString("text"), 16, INK, false);
              v.setTextIsSelectable(true);
              pad(v, 18, 12);
              ScrollView sv = new ScrollView(this);
              sv.addView(v);
              new AlertDialog.Builder(this)
                  .setTitle(Words.get("本页文字"))
                  .setView(sv)
                  .setPositiveButton(Words.get("完成"), null)
                  .show();
            });
        });
        return;
      case "note":
        dock(Words.get("输入批注"),"",null,s->op("note",this::edited,"text",s));
        return;
      case "fields":
        op("fields", r -> {
          JSONArray a = r.optJSONArray("fields");
          if (a.length() == 0) {
            toast(Words.get("本页没有可编辑的文本字段"));
            return;
          }
          String[] items = new String[a.length()];
          for (int i = 0; i < items.length; i++)
            items[i] = a.optJSONObject(i).optString("name", Words.get("字段 ") + (i + 1));
          options(label, items, i -> {
            JSONObject f = a.optJSONObject(i);
            ask(items[i], Words.get("填写内容"), f.optString("value"), false,
                v -> op("widget", this::edited, "widget", f.optInt("id"), "value", v));
          });
        });
        return;
      default:
        new AlertDialog.Builder(this)
            .setTitle(label)
            .setMessage(catalog.get(id).optString(3) + Words.get("\n当前第 ") + (page + 1) + Words.get(" 页，共 ")
                + doc.optInt("pages") + Words.get(" 页"))
            .setPositiveButton(Words.get("导出副本"), (d, w) -> export(id))
            .setNegativeButton(Words.get("取消"), null)
            .show();
    }
  }
  void render(int n, Runnable ready) {
    if (n < 0 || n >= doc.optInt("pages")) {
      toast(Words.get("页码超出范围"));
      return;
    }
    final JSONObject current = doc;
    final String id = current.optString("documentId");
    final long revision = current.optLong("revision");
    final ImageView target = readerPaper;
    final Bitmap[] decoded = new Bitmap[1];
    execute(() -> {
      JSONObject result = send(obj("op","render","page",n,"documentId",id,"revision",revision));
      decoded[0] = BitmapFactory.decodeFile(result.getString("path"));
      if (decoded[0] == null) throw new IOException(Words.get("无法显示页面"));
      return result;
    }, r -> {
      if (doc != current || target != readerPaper || revision != current.optLong("revision") || canceled) return;
      int old = page;
      page = n;
      image = decoded[0];
      if (readerPaper != null && id.equals(readerId)) {
        readerPaper.setImageBitmap(image);
        readerCounter.setText((page + 1) + " / " + doc.optInt("pages"));
        if (old != page) {
          readerPaper.setScaleX(1);
          readerPaper.setScaleY(1);
          enter(readerPaper, Integer.compare(page, old));
        }
      } else showDocument();
      if(editingPage)annotate();
      ready.run();
    }, true, readerPaper != null && id.equals(readerId));
  }
  void showDocument() {
    group = "";
    tools = false;
    if (doc == null) {
      home();
      return;
    }
    screen();
    bar(title, Words.get("导出"), this::saveCopy);
    if (!doc.has("pages")) {
      office();
      return;
    }
    FrameLayout viewport = new FrameLayout(this);
    ImageView paper = new ImageView(this);
    readerPaper = paper;
    readerId = doc.optString("documentId");
    paper.setImageBitmap(image);
    paper.setScaleType(ImageView.ScaleType.FIT_CENTER);
    viewport.addView(paper);
    root.addView(viewport, new LinearLayout.LayoutParams(-1, 0, 1));
    ScaleGestureDetector scale =
        new ScaleGestureDetector(this, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
          public boolean onScaleBegin(ScaleGestureDetector d) {
            paper.animate().cancel();
            paper.setAlpha(1);
            return true;
          }
          public boolean onScale(ScaleGestureDetector d) {
            float s = Math.min(5, Math.max(1, paper.getScaleX() * d.getScaleFactor()));
            paper.setScaleX(s);
            paper.setScaleY(s);
            if (s == 1) {
              paper.setTranslationX(0);
              paper.setTranslationY(0);
            }
            return true;
          }
        });
    GestureDetector gestures = new GestureDetector(this, new GestureDetector.SimpleOnGestureListener() {
      public boolean onDown(MotionEvent e) {
        return true;
      }
      public boolean onSingleTapConfirmed(MotionEvent e) {
        if(!editingPage || readerPaper!=paper || image==null || doc.optBoolean("guest") || doc.optBoolean("hosting"))return false;
        Matrix inverse=new Matrix();
        if(!paper.getImageMatrix().invert(inverse))return false;
        float[] xy={e.getX()-paper.getPaddingLeft(),e.getY()-paper.getPaddingTop()};
        inverse.mapPoints(xy);
        float x=xy[0]/paper.getDrawable().getIntrinsicWidth(), y=xy[1]/paper.getDrawable().getIntrinsicHeight();
        if(x<0||x>1||y<0||y>1)return false;
        op("pick_object",r->{
          JSONObject item=r.optJSONObject("item");
          if(item==null)toast(Words.get("未选中，请点按文字或使用对象列表"));
          else if ("text".equals(item.optString("kind"))) {
            dock(Words.get("单行文字"), item.optString("text"),item.optString("text"), text -> objectPanel(item,text),
                text -> op("editObject", Main.this::edited, "id", item.optInt("id"),
                           "kind", "text", "text", text),item.optString("id"),null);
          } else objectPanel(item);
        },"x",x,"y",y);
        return true;
      }
      public boolean onDoubleTap(MotionEvent e) {
        float z = paper.getScaleX() > 1 ? 1 : 2;
        paper.animate().cancel();
        paper.setAlpha(1);
        paper.animate().scaleX(z).scaleY(z).translationX(0).translationY(0)
            .setInterpolator(ARRIVE).setDuration(android.animation.ValueAnimator.areAnimatorsEnabled() ? 148 : 0).start();
        return true;
      }
      public boolean onScroll(MotionEvent a, MotionEvent b, float x, float y) {
        float edge = (paper.getScaleX() - 1) / 2;
        if (edge > 0) {
          float w = paper.getWidth() * edge, h = paper.getHeight() * edge;
          paper.setTranslationX(Math.min(w, Math.max(-w, paper.getTranslationX() - x)));
          paper.setTranslationY(Math.min(h, Math.max(-h, paper.getTranslationY() - y)));
        }
        return true;
      }
      public boolean onFling(MotionEvent a, MotionEvent b, float x, float y) {
        if (paper.getScaleX() == 1 && Math.abs(x) > Math.max(750, Math.abs(y)))
          render(page + (x < 0 ? 1 : -1), () -> {});
        return true;
      }
    });
    paper.setOnTouchListener((v, e) -> {
      scale.onTouchEvent(e);
      gestures.onTouchEvent(e);
      return true;
    });
    readerControls = stack(false);
    root.addView(readerControls);
    LinearLayout nav = stack(true);
    gap(readerControls, 8);
    nav.addView(button(Words.get("多选"),false,()->new PageTools(this).open(page/12*12)));
    nav.addView(button("   ‹   ", false, () -> render(page - 1, () -> {})));
    readerCounter = button((page + 1) + " / " + doc.optInt("pages"), false,
            () -> ask(Words.get("跳转到页面"), Words.get("页码"), "", false, s -> {
              try {
                render(Integer.parseInt(s) - 1, () -> {});
              } catch (Exception e) {
                toast(Words.get("请输入有效页码"));
              }
            }));
    flex(nav, readerCounter);
    nav.addView(button("   ›   ", false, () -> render(page + 1, () -> {})));
    readerControls.addView(nav);
    gap(readerControls, 9);
    LinearLayout bottom = stack(true);
    readerControls.addView(bottom);
    flex(bottom, button(Words.get("查找"), false, () -> tool("text")));
    gap(bottom, 5);
    editStrip=stack(false);
    editStrip.setVisibility(View.GONE);
    readerControls.addView(editStrip,readerControls.indexOfChild(bottom));
    TextView edit=button(Words.get("编辑"), false, ()->{});
    click(edit,()->{
      editingPage=!editingPage;
      edit.setText(editingPage?Words.get("完成"):Words.get("编辑"));
      annotate();
    });
    flex(bottom,edit);
    gap(bottom, 5);
    flex(bottom, button(Words.get("协作"), false, this::collab));
    gap(bottom, 5);
    flex(bottom, button(Words.get("工具"), true, () -> menu("")));
  }
  void annotate() {
    if(editStrip==null)return;
    editStrip.removeAllViews();
    editStrip.setVisibility(editingPage?View.VISIBLE:View.GONE);
    if(!editingPage)return;
    boolean local=!doc.optBoolean("hosting")&&!doc.optBoolean("guest");
    if(local){
      TextView hint=text(Words.get("点按页面中的文字或图片"),12,MUTED,false);
      hint.setGravity(Gravity.CENTER);editStrip.addView(hint);
    }
    LinearLayout line=stack(true);
    if(local)flex(line,button(Words.get("列表"),false,()->op("objects",this::objects)));
    flex(line,button(Words.get("批注"),false,()->tool("note")));
    if(!doc.optBoolean("guest"))
      flex(line,button(Words.get("高亮"),false,()->dock(Words.get("高亮本页匹配文字"),search,null,
        s->op("highlight",this::edited,"query",s))));
    if(local)for(String k:new String[]{"undo","redo"}){
      TextView ctl=button(k.equals("undo")?Words.get("撤销"):Words.get("重做"),false,()->op(k,this::edited));
      ctl.setEnabled(doc.optBoolean(k.equals("undo")?"canUndo":"canRedo"));
      if(!ctl.isEnabled())ctl.setAlpha(.45f);
      flex(line,ctl);
    }
    editStrip.addView(line);
    gap(editStrip,6);
  }
  void collab() {
    if (doc == null) {
      ask(Words.get("加入本地协作"), Words.get("粘贴邀请"), "", false,
          s -> execute(() -> send(obj("op", "join", "code", s)), r -> {
            doc = r;
            title = Words.get("协作文档.pdf");
            render(0, () -> {});
          }));
      return;
    }
    if (doc.optBoolean("guest") || doc.optBoolean("hosting")) {
      boolean guest = doc.optBoolean("guest");
      String[] actions = guest ? new String[] {Words.get("同步更改"), Words.get("结束协作"), Words.get("查看待确认修改")}
                               : new String[] {Words.get("同步更改"), Words.get("结束协作")};
      options(Words.get("本地协作"), actions, i -> {
        if (i == 2) {
          op("draft", r -> {
            String status;
            switch (r.optString("status")) {
              case "pending": status = Words.get("等待主持端确认。重新连接后会用原操作编号重试。"); break;
              case "conflict": status = Words.get("请先核对并保存草稿内容，再提交新修改。"); break;
              case "cleanup": status = Words.get("修改已确认，请检查本机存储空间以便清理草稿。"); break;
              default: status = Words.get("没有待确认的修改");
            }
            TextView draft = text(r.isNull("text") ? status : status + "\n\n" + r.optString("text"), 16, INK, false);
            pad(draft, 20, 16);
            draft.setTextIsSelectable(true);
            ScrollView scroll = new ScrollView(this);
            scroll.addView(draft);
            new AlertDialog.Builder(this).setTitle(Words.get("协作草稿")).setView(scroll)
                .setMessage(Words.get("待确认操作加密保存在本机。同一邀请重新加入后重试，冲突需手动核对。"))
                .setPositiveButton(Words.get("完成"), null).show();
          });
          return;
        }
        op(i == 1 ? "leave" : guest ? "sync" : "info", r -> {
          syncFailures = 0;
          if (r.optLong("revision") > doc.optLong("revision")) dirty = true;
          doc = r;
          render(page, () -> {});
        });
      });
      return;
    }
    ask(Words.get("创建本地协作"), Words.get("本机局域网 IPv4 地址"), "", false, s -> op("host", r -> {
      invite = r.optString("code");
      doc = objHosting(doc);
      TextView code = text(invite, 14, INK, false);
      pad(code, 20, 16);
      code.setTextIsSelectable(true);
      new AlertDialog.Builder(this)
          .setTitle(Words.get("选取并复制邀请"))
          .setView(code)
          .setPositiveButton(Words.get("完成"), null)
          .show();
    }, "ip", s));
  }
  JSONObject objHosting(JSONObject d) {
    try {
      return d.put("hosting", true);
    } catch (Exception e) {
      return d;
    }
  }
  void edited(JSONObject r) {
    if(submitted!=null){submitted.save(null);submitted=null;}
    JSONObject next=advance;advance=null;
    if(next!=null && r.has("items"))frame.post(()->{
      if(doc==r && next.has("nextWindow")){list(offset+80,true);return;}
      JSONArray items=r.optJSONArray("items");
      if(doc!=r || items==null)return;
      for(int i=0;i<items.length();i++){
        JSONObject row=items.optJSONObject(i);
        if(row.optInt("id")==next.optInt("id")&&row.optBoolean("editable")){editor(row);return;}
      }
    });
    doc = r;
    dirty = true;
    if (doc.has("pages"))
      render(page, () -> {});
    else if (offset > 0 && offset >= r.optInt("total"))
      list(0);
    else
      showDocument();
  }
  void list(int start) { list(start,false); }
  void list(int start,boolean editing) {
    op("list", r -> {
      try {
        for (String key : new String[] {"items", "total", "labels", "parts"}) doc.put(key, r.get(key));
      } catch (JSONException e) {
        toast(Words.get("无法读取内容"));
        return;
      }
      if (start > 0 && start >= r.optInt("total")) {
        list(0);
        return;
      }
      offset = start;
      showDocument();
      if(editing){
        JSONArray rows=doc.optJSONArray("items");
        for(int i=0;i<rows.length();i++){
          JSONObject row=rows.optJSONObject(i);
          if(row.optBoolean("editable")){editor(row);break;}
        }
      }
    }, "query", query, "part", part, "offset", start);
  }
  // Only materialize rows and columns present in the current 80-cell window.
  void sheetGrid(JSONArray rows) {
    Map<String, List<JSONObject>> sheets = new LinkedHashMap<>();
    for (int i = 0; i < rows.length(); i++) {
      JSONObject item = rows.optJSONObject(i);
      sheets.computeIfAbsent(item.optString("part"), k -> new ArrayList<>()).add(item);
    }
    body.setBackgroundColor(BG);
    for (Map.Entry<String, List<JSONObject>> entry : sheets.entrySet()) {
      Set<String> cols =
          new TreeSet<>(Comparator.comparingInt(String::length).thenComparing(String::compareTo));
      Map<Integer, Map<String, JSONObject>> cells = new TreeMap<>();
      for (JSONObject item : entry.getValue()) {
        String name = item.optString("label").toUpperCase(Locale.ROOT);
        String col = name.replaceFirst("[0-9]+$", "");
        try {
          int n = Integer.parseInt(name.substring(col.length()));
          cols.add(col);
          cells.computeIfAbsent(n, k -> new HashMap<>()).put(col, item);
        } catch (NumberFormatException e) {
          row(body, "·", MUTED, name, item.optString("text"), () -> {
            if (item.optBoolean("editable"))
              editor(item);
          });
        }
      }
      boolean canInsert = query.isEmpty() && offset == 0 && rows.length() == doc.optInt("total");
      if (canInsert) {
        cols.addAll(Arrays.asList("A", "B", "C", "D", "E"));
        for (int row = 1; row <= 12; row++) cells.putIfAbsent(row, new TreeMap<>());
      }
      String label = doc.optJSONObject("labels").optString(entry.getKey(), entry.getKey());
      TextView heading = text(label, 16, INK, true);
      pad(heading, 6, 12);
      body.addView(heading);
      HorizontalScrollView scroller = new HorizontalScrollView(this);
      LinearLayout grid = stack(false);
      scroller.addView(grid);
      body.addView(scroller);
      LinearLayout header = stack(true);
      grid.addView(header);
      cell(header, "", true, true, null);
      for (String col : cols) cell(header, col, true, false, null);
      for (Map.Entry<Integer, Map<String, JSONObject>> line : cells.entrySet()) {
        LinearLayout r = stack(true);
        grid.addView(r);
        cell(r, line.getKey().toString(), true, true, null);
        for (String col : cols) {
          JSONObject item = line.getValue().get(col);
          if (item == null && canInsert)
            item = obj("id", 100000, "label", col + line.getKey(), "kind", "text", "part",
                entry.getKey(), "editable", true);
          cell(r, item == null ? "" : item.optString("text"), false, false, item);
        }
      }
      gap(body, 12);
    }
  }
  void cell(LinearLayout line, String value, boolean header, boolean narrow, JSONObject item) {
    String kind = item == null ? "" : item.optString("kind");
    TextView t = text(value, header ? 13 : 15,
        header                         ? 0xff117260
            : "formula".equals(kind) ? BLUE
                                       : INK,
        header);
    t.setSingleLine();
    t.setEllipsize(TextUtils.TruncateAt.END);
    t.setGravity(header
            ? Gravity.CENTER
            : Gravity.CENTER_VERTICAL | ("number".equals(kind) ? Gravity.END : Gravity.START));
    t.setBackgroundColor(header ? 0xffdef1ea : WHITE);
    pad(t, 9, 5);
    if (item != null) {
      t.setContentDescription(item.optString("label") + " " + value);
      if (item.optBoolean("editable"))
        click(t, () -> editor(item));
      else
        click(t, () -> toast(value));
    }
    LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(narrow ? 54 : 128), dp(48));
    p.setMargins(0, 0, dp(1), dp(1));
    line.addView(t, p);
  }
  void office() {
    String fmt = doc.optString("format");
    boolean sheet = fmt.equals("xlsx"), word = fmt.equals("docx");
    LinearLayout top = stack(true);
    root.addView(top);
    flex(top,
        button(query.isEmpty() ? Words.get("查找") : query, false,
            ()
                -> ask(Words.get("查找文字或单元格"), sheet ? Words.get("内容、@A1 或 @A1:C8") : Words.get("输入关键词"), query, false,
                    s -> {
                      query = s;
                      list(0);
                    })));
    if (!query.isEmpty())
      top.addView(button(Words.get("清除"), false, () -> {
        query = "";
        list(0);
      }));
    if (!word) {
      gap(top, 6);
      JSONArray parts = doc.optJSONArray("parts");
      JSONObject names = doc.optJSONObject("labels");
      String[] labels = new String[parts.length() + 1];
      labels[0] = sheet ? Words.get("全部工作表") : Words.get("全部幻灯片");
      for (int i = 1; i < labels.length; i++)
        labels[i] = names.optString(parts.optString(i - 1), Words.get("第 ") + i + Words.get(" 页"));
      flex(top,
          button(part.isEmpty() ? labels[0] : names.optString(part), false,
              () -> options(Words.get("选择范围"), labels, i -> {
                part = i == 0 ? "" : parts.optString(i - 1);
                list(0);
              })));
    }
    gap(root, 10);
    scroll();
    body.setBackground(shape(WHITE, 18));
    JSONArray rows = doc.optJSONArray("items");
    if (sheet)
      sheetGrid(rows);
    else
      for (int i = 0; i < rows.length(); i++) {
        JSONObject item = rows.optJSONObject(i);
        LinearLayout line = stack(false);
        pad(line, 16, 12);
        String tag = item.optString("label");
        if (!word && part.isEmpty())
          tag = doc.optJSONObject("labels").optString(item.optString("part")) + " · " + tag;
        if (!word)
          line.addView(text(tag, 13, BLUE, true));
        TextView value = text(item.optString("text"), word ? 17 : 16, INK, false);
        if (word && item.optString("text").isEmpty())
          value.setHint(Words.get("点按输入正文"));
        value.setLineSpacing(dp(3), 1);
        value.setTextIsSelectable(!item.optBoolean("editable"));
        line.addView(value);
        if (item.optBoolean("editable"))
          click(line, () -> editor(item));
        body.addView(line);
        if(word && query.isEmpty() && item.optInt("flow",1)>1 && i+1<rows.length()){
          final int start=i;
          if(i==0) body.addView(button(Words.get("连续编辑，每段一行"),false,()->editTogether(rows,start)));
          line.setOnLongClickListener(v->{editTogether(rows,start);return true;});
        }
      }
    if (rows.length() == 0)
      body.addView(text(Words.get("没有匹配的内容"), 16, MUTED, false));
    LinearLayout nav = stack(true);
    gap(root, 9);
    root.addView(nav);
    if (offset > 0)
      nav.addView(button(Words.get("上一组"), false, () -> list(offset - 80)));
    flex(nav, text("  " + (offset + rows.length()) + " / " + doc.optInt("total"), 14, MUTED, false));
    if (offset + rows.length() < doc.optInt("total"))
      nav.addView(button(Words.get("下一组"), false, () -> list(offset + 80)));
    if (sheet)
      nav.addView(button(Words.get("新增单元格"), false, () -> {
        if (part.isEmpty() && doc.optJSONArray("parts").length() != 1) {
          toast(Words.get("请先选择工作表"));
          return;
        }
        ask(Words.get("新增单元格"), Words.get("例如 D12"), "", false,
            s
            -> editor(obj("label", s, "kind", "text", "id", 100000, "part",
                part.isEmpty() ? doc.optJSONArray("parts").optString(0) : part)));
      }));
    LinearLayout bottom = stack(true);
    gap(root, 9);
    root.addView(bottom);
    for (String k : new String[] {"undo", "redo"}) {
      TextView control = button(k.equals("undo") ? Words.get("撤销") : Words.get("重做"), false, () -> op(k, this::edited));
      if (!doc.optBoolean(k.equals("undo") ? "canUndo" : "canRedo")) {
        control.setEnabled(false);
        control.setAlpha(.45f);
      }
      flex(bottom, control);
      gap(bottom, 6);
    }
    flex(bottom, button(Words.get("转 PDF"), true, () -> op("office_pdf", r -> publish(r,Words.get("转 PDF")))));
  }
  JSONObject pendingObject;
  void objects(JSONObject result) {
    JSONArray items = result.optJSONArray("items");
    if (items == null || items.length() == 0) {
      toast(Words.get("未找到可编辑的文字行或图片"));
      return;
    }
    String[] labels = new String[items.length()];
    for (int i = 0; i < items.length(); i++) {
      JSONObject item = items.optJSONObject(i);
      String line = item.optString("text");
      labels[i] = item.optString("kind").equals("image")
          ? Words.get("图片  ") + item.optInt("width") + " × " + item.optInt("height") + Words.get("   ·   距顶部 ")
              + item.optInt("y") + " pt"
          : line.substring(0, Math.min(90, line.length()));
    }
    options(Words.get("选择本页文字行或图片"), labels, i -> objectPanel(items.optJSONObject(i)));
  }
  void objectPanel(JSONObject item) {
    objectPanel(item,item.optString("text"));
  }
  void objectPanel(JSONObject item, String draft) {
    boolean image = item.optString("kind").equals("image");
    LinearLayout form = stack(false);
    pad(form, 20, 8);
    EditText body = field(Words.get("单行文字"), draft);
    EditText size = field(Words.get("字号"), String.valueOf(item.optDouble("size", 12)));
    EditText dx = field(Words.get("水平偏移"), "0"), dy = field(Words.get("垂直偏移"), "0"), scale = field(Words.get("缩放"), "100");
    if (image) {
      form.addView(text(Words.get("水平偏移  ·  pt"), 13, MUTED, true));
      form.addView(dx);
      form.addView(text(Words.get("垂直偏移  ·  pt"), 13, MUTED, true));
      form.addView(dy);
      form.addView(text(Words.get("缩放  ·  %"), 13, MUTED, true));
      form.addView(scale);
    } else {
      form.addView(body);
      form.addView(text(Words.get("字号  ·  pt"), 13, MUTED, true));
      form.addView(size);
      form.addView(text(Words.get("使用替代字体，请核对字距与相邻内容。"), 13, MUTED, false));
    }
    for (EditText number : new EditText[] {size, dx, dy, scale})
      number.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL
          | InputType.TYPE_NUMBER_FLAG_SIGNED);
    ScrollView scroll = new ScrollView(this);
    scroll.addView(form);
    AlertDialog dialog = new AlertDialog.Builder(this)
                             .setTitle(image ? Words.get("编辑图片") : Words.get("修改文字"))
                             .setView(scroll)
                             .setNegativeButton(Words.get("取消"), null)
                             .setNeutralButton(Words.get("删除"), null)
                             .setPositiveButton(Words.get("应用"), null)
                             .create();
    if (image)
      form.addView(button(Words.get("选择替换图片"), false, () -> {
        pendingObject = item;
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                            .addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("image/*");
        picker.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/png", "image/jpeg"});
        dialog.dismiss();
        startActivityForResult(picker, 3);
      }));
    dialog.show();
    dialog.getButton(-3).setOnClickListener(v
        -> new AlertDialog.Builder(this)
               .setTitle(Words.get("删除此对象？"))
               .setNegativeButton(Words.get("取消"), null)
               .setPositiveButton(Words.get("删除"),
                   (d, w) -> {
                     dialog.dismiss();
                     op("editObject", this::edited, "id", item.optInt("id"), "kind",
                         item.optString("kind"), "delete", true);
                   })
               .show());
    dialog.getButton(-1).setOnClickListener(v -> {
      try {
        double pt = Double.parseDouble(size.getText().toString()),
               x = Double.parseDouble(dx.getText().toString()),
               y = Double.parseDouble(dy.getText().toString()),
               factor = Double.parseDouble(scale.getText().toString()) / 100;
        if (!Double.isFinite(pt + x + y + factor))
          throw new NumberFormatException();
        dialog.dismiss();
        restoreDraft = dialog::show;
        op("editObject", this::edited, "id", item.optInt("id"), "kind", item.optString("kind"), "text",
            body.getText().toString(), "size", pt, "dx", x, "dy", y, "scale", factor);
      } catch (NumberFormatException e) {
        toast(Words.get("请输入有效数字"));
      }
    });
  }
  void replacePicture(Uri uri, JSONObject item) {
    execute(() -> {
      String type = getContentResolver().getType(uri);
      if (!"image/png".equals(type) && !"image/jpeg".equals(type))
        throw new IOException(Words.get("请选择 PNG 或 JPEG"));
      File temp = File.createTempFile(
          "replace", "image/png".equals(type) ? ".png" : ".jpg", new File(getCacheDir(), "workspace"));
      try {
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(temp)) {
          Core.copy(in, out, 24L << 20, () -> canceled);
        }
        return send(obj("op", "editObject", "page", page, "documentId", doc.getString("documentId"),
            "revision", doc.getLong("revision"), "kind", "image", "id", item.getInt("id"), "path",
            temp.getPath()));
      } finally {
        temp.delete();
      }
    }, this::edited);
  }
  Spinner spinner(LinearLayout form, String... choices) {
    Spinner s = new Spinner(this);
    s.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, choices));
    s.setMinimumHeight(dp(46));
    form.addView(s);
    return s;
  }
  void paragraph(JSONObject item, AlertDialog dialog) {
    options(Words.get("段落排版"),
        new String[] {
            Words.get("左对齐"), Words.get("居中"), Words.get("右对齐"), Words.get("两端对齐"), Words.get("项目符号"), Words.get("编号列表"), Words.get("移除列表"), Words.get("删除整个段落")},
        i -> {
          Runnable apply = () -> {
            dialog.dismiss();
            restoreDraft = dialog::show;
            JSONObject style = i < 4
                ? obj("alignment", new String[] {"left", "center", "right", "both"}[i])
                : i < 7 ? obj("list", new String[] {"bullet", "decimal", "none"}[i - 4])
                        : obj();
            op("edit", this::edited, "id", item.optInt("id"), "text", "", "kind",
                i < 4       ? "paragraph_align"
                    : i < 7 ? "paragraph_list"
                            : "paragraph_delete",
                "style", style);
          };
          if (i == 7)
            new AlertDialog.Builder(this)
                .setTitle(Words.get("删除整个段落及其中的对象？"))
                .setNegativeButton(Words.get("取消"), null)
                .setPositiveButton(Words.get("删除"), (d, w) -> apply.run())
                .show();
          else
            apply.run();
        });
  }
  void dismissDock() {
    if(typing!=null){typing.flush();typing=null;}
    if(inputDock==null)return;
    getSystemService(android.view.inputmethod.InputMethodManager.class)
        .hideSoftInputFromWindow(inputDock.getWindowToken(),0);
    frame.removeView(inputDock);
    if (readerControls != null) readerControls.setVisibility(View.VISIBLE);
    root.setPadding(root.getPaddingLeft(),root.getPaddingTop(),root.getPaddingRight(),dp(10));
    inputDock=null;
    root.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
  }
  private void dock(String hint,String value,Input format,Input apply) {
    dock(hint,value,value,format,apply,"",null);
  }
  private void dock(String hint,String original,String value,Input format,Input apply,String object,JSONObject following) {
    if(inputDock!=null)return;
    FrameLayout cover=new FrameLayout(this);
    cover.setClickable(true);
    LinearLayout line=stack(true);
    line.setBackgroundColor(BG);
    pad(line,6,5);
    EditText input=field(hint,value);
    input.setSingleLine(Words.get("单行文字").equals(hint));
    input.setMaxLines(4);
    input.setSelection(input.length());
    TextView status=text("",11,MUTED,false);
    InputRecord record=new InputRecord(this,Words.key(hint)+":"+page+":"+object,original,input,status);
    typing=record;
    TextView cancel=button("×",false,()->{record.save(null);dismissDock();});
    cancel.setContentDescription(Words.get("取消"));
    line.addView(cancel,dp(44),dp(48));
    gap(line,4);flex(line,input);gap(line,4);
    if(format!=null){
      TextView more=button("Aa",false,()->{dismissDock();format.accept(input.getText().toString());});
      more.setContentDescription(Words.get("更多格式"));line.addView(more);gap(line,4);
    }
    java.util.function.Consumer<Boolean> submit=next->{
      if(!input.isEnabled())return;
      String text=input.getText().toString();
      if((format==null || Words.get("单行文字").equals(hint)) && text.trim().isEmpty()){input.setError(Words.get("请输入内容"));return;}
      if(object.startsWith("flow:") && text.split("\n",-1).length!=original.split("\n",-1).length){
        input.setError(Words.get("每个段落请保留一行"));return;
      }
      dismissDock();
      if((format!=null || object.startsWith("flow:")) && text.equals(original)){
        record.save(null);
        if(next){if(following.has("nextWindow"))list(offset+80,true);else editor(following);}
        return;
      }
      advance=next?following:null;
      submitted=record;
      restoreDraft=()->{advance=null;submitted=null;dock(hint,original,text,format,apply,object,following);};
      apply.accept(text);
    };
    input.setOnKeyListener((v,key,event)->{
      if(key!=KeyEvent.KEYCODE_ENTER || !event.isCtrlPressed())return false;
      if(event.getAction()==KeyEvent.ACTION_DOWN && event.getRepeatCount()==0)submit.accept(following!=null);
      return true;
    });
    if(following!=null){
      TextView skip=button("→",false,()->submit.accept(true));skip.setContentDescription(Words.get("应用并编辑下一项"));
      line.addView(skip,dp(40),dp(48));
    }
    TextView done=button("✓",true,()->submit.accept(false));
    done.setContentDescription(Words.get("应用"));
    line.addView(done,dp(46),dp(48));
    LinearLayout dock=stack(false);dock.setBackgroundColor(BG);status.setGravity(Gravity.CENTER);
    dock.addView(status);dock.addView(line);
    cover.addView(dock,new FrameLayout.LayoutParams(-1,-2,Gravity.BOTTOM));
    root.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
    inputDock=cover;
    if (readerControls != null) readerControls.setVisibility(View.GONE);
    dock.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob) -> {
      if (inputDock==cover && b-t!=ob-ot)
        root.setPadding(root.getPaddingLeft(),root.getPaddingTop(),root.getPaddingRight(),b-t+dp(4));
    });
    frame.addView(cover,new FrameLayout.LayoutParams(-1,-1));
    enter(line,0);
    input.requestFocus();
    input.post(()->getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(input,0));
  }
  void editTogether(JSONArray rows,int start) {
    JSONObject first=rows.optJSONObject(start);
    int count=Math.min(first.optInt("flow",1),rows.length()-start);
    StringBuilder content=new StringBuilder();
    for(int i=0;i<count;i++){
      String s=rows.optJSONObject(start+i).optString("text");
      if(s.contains("\n")||s.contains("\t")||s.contains("\r")){toast(Words.get("请单独编辑此段落"));return;}
      if(i>0)content.append("\n");
      content.append(s);
    }
    String original=content.toString();
    JSONObject next=rows.optJSONObject(start+count);
    if(next==null && offset+rows.length()<doc.optInt("total"))next=obj("nextWindow",true);
    dock(Words.get("连续编辑，每段一行"),original,original,null,text->op("edit",this::edited,"id",first.optInt("id"),
      "text",text,"kind","paragraph_flow","style",obj("count",count)),
      "flow:"+count+":"+first.optInt("id"),next);
  }
  void editor(JSONObject item) {
    boolean sheet=doc.optString("format").equals("xlsx");
    String hint=sheet?Words.get("单元格 ")+item.optString("label"):Words.get("编辑内容");
    JSONArray items=doc.optJSONArray("items");JSONObject following=null;
    boolean seen=false;
    for(int i=0;items!=null&&i<items.length();i++){
      JSONObject row=items.optJSONObject(i);
      if(seen&&row.optBoolean("editable")){following=row;break;}
      if(row.optInt("id")==item.optInt("id"))seen=true;
    }
    if(following==null && seen && offset+items.length()<doc.optInt("total"))following=obj("nextWindow",true);
    dock(hint,item.optString("text"),item.optString("text"),text->advancedEditor(item,text),text->{
      String type=sheet?"auto":"text";
      JSONObject style=obj("part",item.optString("part"),"address",item.optString("label"));
      op("edit",this::edited,"id",item.optInt("id"),"text",text,"kind",type,"style",style);
    },item.optString("part")+":"+item.optString("id"),following);
  }
  void advancedEditor(JSONObject item,String draft) {
    boolean sheet = doc.optString("format").equals("xlsx"),
            word = doc.optString("format").equals("docx");
    LinearLayout form = stack(false);
    pad(form, 20, 8);
    EditText input = field(Words.get("输入内容"), draft);
    input.setSingleLine(false);
    input.setMaxLines(7);
    input.setMinLines(2);
    form.addView(input);
    Spinner type = new Spinner(this);
    String[] choices = sheet ? new String[] {Words.get("文本"), Words.get("数字"), Words.get("公式")}
        : word               ? new String[] {Words.get("修改文字"), Words.get("在下方插入段落")}
                             : new String[] {Words.get("修改文字")};
    type.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, choices));
    type.setSelection(sheet && draft.startsWith("=") ? 2 : item.optString("kind").equals("number") ? 1
            : item.optString("kind").equals("formula")        ? 2
                                                              : 0);
    form.addView(type);
    boolean insert = item.optInt("id") == 100000;
    if (word) {
      String[] drafts = {input.getText().toString(), ""};
      type.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
        int current = 0;
        public void onItemSelected(AdapterView<?> parent, View v, int position, long id) {
          if (current == position)
            return;
          drafts[current] = input.getText().toString();
          current = position;
          input.setText(drafts[position]);
        }
        public void onNothingSelected(AdapterView<?> parent) {}
      });
    }
    if (sheet) {
      String label = item.optString("label");
      String col = label.replaceAll("[0-9]+$", "");
      try {
        int row = Integer.parseInt(label.substring(col.length()));
        String[] operations = {"SUM", "AVERAGE", "COUNT", "MIN", "MAX"};
        if (row > 1)
          form.addView(button(Words.get("上方单元格统计"), false, () -> options(Words.get("选用公式"), operations, i -> {
            type.setSelection(2);
            input.setText("=" + operations[i] + "(" + col + "1:" + col + (row - 1) + ")");
          })));
      } catch (NumberFormatException ignored) {
      }
    }
    if (!query.isEmpty() && item.optString("text").contains(query)) {
      form.addView(
          button(Words.get("替换当前内容"), false, () -> ask(Words.get("替换「") + query + "」", Words.get("替换为"), "", false, s -> {
            String old = input.getText().toString();
            if (query.isEmpty() || (long) old.length() * s.length() / query.length() > 32767) {
              toast(Words.get("替换结果过长"));
              return;
            }
            input.setText(old.replace(query, s));
          })));
    }
    LinearLayout formatting = stack(false);
    if (!insert) {
      form.addView(button(Words.get("文字与数字格式  ›"), false,
          ()
              -> formatting.setVisibility(
                  formatting.getVisibility() == View.GONE ? View.VISIBLE : View.GONE)));
      form.addView(formatting);
      formatting.setVisibility(View.GONE);
    }
    Spinner bold = spinner(formatting, Words.get("保留粗细"), Words.get("加粗"), Words.get("常规粗细"));
    Spinner italic = spinner(formatting, Words.get("保留倾斜"), Words.get("斜体"), Words.get("正体"));
    Spinner underline = spinner(formatting, Words.get("保留下划线"), Words.get("添加下划线"), Words.get("移除下划线"));
    Spinner color = spinner(formatting, Words.get("保留文字颜色"), Words.get("黑色"), Words.get("蓝色"), Words.get("红色"), Words.get("绿色"));
    String[] points = {Words.get("保留字号"), "10", "12", "14", "16", "18", "20", "24", "28", "32", "36", "48"};
    Spinner sizes = spinner(formatting, points);
    Spinner number = sheet
        ? spinner(formatting, Words.get("保留数字格式"), Words.get("常规"), Words.get("两位小数"), Words.get("千分位"), Words.get("百分比"), Words.get("日期"))
        : null;
    Spinner fill = sheet ? spinner(formatting, Words.get("保留底色"), Words.get("浅黄"), Words.get("浅蓝"), Words.get("浅绿")) : null;
    ScrollView scroll = new ScrollView(this);
    scroll.addView(form);
    AlertDialog dialog =
        new AlertDialog.Builder(this)
            .setTitle(word  ? Words.get("编辑段落")
                    : sheet ? Words.get("单元格  ·  ") + item.optString("label")
                            : Words.get("编辑文字"))
            .setView(scroll)
            .setNegativeButton(Words.get("取消"), null)
            .setPositiveButton(Words.get("应用"),
                (d, w) -> {
                  JSONObject style =
                      obj("part", item.optString("part"), "address", item.optString("label"));
                  try {
                    if (sizes.getSelectedItemPosition() > 0)
                      style.put("size", Integer.parseInt(points[sizes.getSelectedItemPosition()]));
                    Spinner[] flags = {bold, italic, underline};
                    String[] keys = {"bold", "italic", "underline"};
                    for (int i = 0; i < 3; i++)
                      if (flags[i].getSelectedItemPosition() > 0)
                        style.put(keys[i], flags[i].getSelectedItemPosition() == 1);
                    if (color.getSelectedItemPosition() > 0)
                      style.put("color",
                          new String[] {"", "#111827", "#2563EB", "#DC2626",
                              "#15803D"}[color.getSelectedItemPosition()]);
                    if (sheet && number.getSelectedItemPosition() > 0)
                      style.put("numberFormat",
                          new String[] {"", "general", "decimal", "thousands", "percent",
                              "date"}[number.getSelectedItemPosition()]);
                    if (sheet && fill.getSelectedItemPosition() > 0)
                      style.put("fill",
                          new String[] {
                              "", "#FFF2CC", "#DBEAFE", "#DCFCE7"}[fill.getSelectedItemPosition()]);
                  } catch (JSONException ex) {
                    toast(Words.get("格式无效"));
                    return;
                  }
                  int n = type.getSelectedItemPosition();
                  String kind = sheet ? new String[] {"text", "number", "formula"}[n]
                      : n == 1        ? "paragraph_after"
                                      : "text";
                  restoreDraft = () -> ((AlertDialog) d).show();
                  op("edit", this::edited, "id", item.optInt("id"), "text", input.getText().toString(),
                      "kind", kind, "style", style);
                })
            .create();
    if (word)
      form.addView(button(Words.get("段落排版  ›"), false, () -> {
        if (!input.getText().toString().equals(item.optString("text"))
            || type.getSelectedItemPosition() != 0
            || bold.getSelectedItemPosition() + italic.getSelectedItemPosition()
                    + underline.getSelectedItemPosition() + color.getSelectedItemPosition()
                    + sizes.getSelectedItemPosition()
                != 0) {
          toast(Words.get("请先应用文字和格式修改"));
          return;
        }
        paragraph(item, dialog);
      }));
    dialog.show();
  }
  void close() {
    op("close", r -> {
      doc = null;
      dirty = false;
      image = null;
      invite = "";
      home();
    });
  }
  void back() {
    if (!active.isEmpty()) {
      if (allowCancel) {
        canceled = true;
        Core.cancel(active);
      }
      return;
    }
    if(scanner!=null){scanner.close();return;}
    if(inputDock!=null){dismissDock();return;}
    if(editingPage){showDocument();return;}
    if (tools) {
      if (group.isEmpty())
        showDocument();
      else
        menu("");
      return;
    }
    if (doc == null) {
      finish();
      return;
    }
    if (dirty || doc.optBoolean("guest") || doc.optBoolean("hosting")) {
      new AlertDialog.Builder(this)
          .setTitle(Words.get("关闭当前文档？"))
          .setMessage(Words.get("未导出的修改将丢失，协作将断开。"))
          .setNegativeButton(Words.get("取消"), null)
          .setNeutralButton(Words.get("放弃并关闭"), (d, w) -> close())
          .setPositiveButton(Words.get("导出副本"), (d, w) -> saveCopy())
          .show();
    } else
      close();
  }
  public void onBackPressed() {
    back();
  }
  @Override public void onConfigurationChanged(android.content.res.Configuration configuration){
    super.onConfigurationChanged(configuration);
    if(appearance!=null && doc==null&&!tools)appearance.refresh();
  }
  protected void onDestroy() {
    if(profile!=null)profile.close();
    if(appearance!=null)appearance.close();
    if (!active.isEmpty())
      Core.cancel(active);
    if (doc != null)
      worker.execute(() -> {
        try {
          Core.call(this, obj("op", "suspend", "documentId", doc.optString("documentId")));
        } catch (Exception ignored) {
        }
      });
    worker.shutdown();
    super.onDestroy();
  }
}
