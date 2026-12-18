// No personal files. A native heading plus image, a text-free image and a
// scanned table exercise three distinct reconstruction paths in the same run.
var dir=scriptArgs[0], chart=new Image(scriptArgs[1]);
var graphic=new PDFDocument();
graphic.insertPage(-1,graphic.addPage([0,0,160,100],0,{},'0.1 0.3 0.6 rg 0 0 160 100 re f 0.2 0.8 0.5 rg 40 20 60 40 re f'));
var logo=new Image(graphic.loadPage(0).toPixmap([1,0,0,1,0,0],ColorSpace.DeviceRGB,false));
function create(name,pages){
 var d=new PDFDocument(),font=d.addSimpleFont(new Font('Helvetica-Bold'));
 for(var j=0;j<pages.length;j++){
  var type=pages[j], scan=type==='scan', image=d.addImage(scan?chart:logo);
  var content=type==='native'?'BT /F 20 Tf 0.2 0.4 0.6 rg 36 350 Td (Chapter One) Tj ET\n':'';
  content+=scan?'q 595 0 0 842 0 0 cm /Im Do Q':'q 160 0 0 100 68 160 cm /Im Do Q';
  d.insertPage(-1,d.addPage(scan?[0,0,595,842]:[0,0,640,400],0,{Font:{F:font},XObject:{Im:image}},content));
 }
 d.save(dir+'/'+name+'.pdf','compress');
}
create('photo',['photo']);
create('mixed',['native','scan','photo']);
create('scanned',['scan']);
