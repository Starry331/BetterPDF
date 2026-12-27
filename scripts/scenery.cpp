// SPDX-License-Identifier: AGPL-3.0-only
// Offline height-field renderer. Input is only a scene index. No textures or photographs.
#include <cmath>
#include <algorithm>
#include <cstdio>
#include <cstdint>
#include <vector>
#include <random>
#include <string>
#include <jpeglib.h>
using namespace std;
constexpr int W=1920,H=1200;
int scene;
struct C {
 float r,g,b;
 C operator+(C a)const{return {r+a.r,g+a.g,b+a.b};}
 C operator*(float a)const{return {r*a,g*a,b*a};}
};
float sat(float a){return clamp(a,0.f,1.f);}
float sq(float x){return x*x;}
float ease(float x){x=sat(x);return x*x*(3-2*x);}
C mix(C a,C b,float t){return a*(1-sat(t))+b*sat(t);}
float gridNoise(int a,int b){
 uint32_t k=a*1664525u+b*1013904223u;
 k=(k^(k>>16))*0x7feb352du;k=(k^(k>>15))*0x846ca68bu;
 return (k^(k>>16))*(1.f/4294967296.f);
}
float noise(float x,float y){
 int a=floorf(x),b=floorf(y);
 float u=ease(x-a),v=ease(y-b);
 return ((1-u)*gridNoise(a,b)+u*gridNoise(a+1,b))*(1-v)+((1-u)*gridNoise(a,b+1)+u*gridNoise(a+1,b+1))*v;
}
float fb(float x,float z,int count=7,float decay=.53f){
 float a=1,r=0;
 for(int j=0;j<count;j++){
  r+=a*(noise(x,z)-.5f);
  float X=1.73f*x-1.04f*z+11.7f;
  z=1.04f*x+1.73f*z+9.4f;x=X;a*=decay;
 }
 return r;
}
vector<C> pix(W*H);
mt19937 rng(142);
float rnd(){return rng()*(1.f/4294967296.f);}
const C ice={223,238,253},white={255,255,255};
float relief(float x,float z){
 float m=fb(x*1.55f+scene*13,z*1.55f,8,.55f);
 float ridge=abs(fb(x*3.7,z*3.7,6,.62));
 float X=x-(scene==0?.39f:-.23f), Z=z-3.55f;
 float r=sqrtf(X*X+Z*Z);
 if(scene==0){
  float slope=atan2f(X,-Z);
  float g=fb(12*slope+1.8f*m,r*4.8,7,.50f);
  return (min(1.00f+.006f*fb(x*34,z*32),1.11f*expf(-r*1.09f))+.021f*g*ease(r*4)+.019f*m-.034f)*ease((z-1.08f)*1.22f)+.032f*m+.056f*expf(-sq((z-1.65f)*3))-.016f;
 }
 if(scene==1){
  float face=max(abs(X)*.9f+abs(Z)*.47f,abs(X+.36f*Z)*.38f+abs(Z)*1.22f);
  float core=1.40f-face*1.30f;
  float base=.82f-r*.39f+.14f*fb(x*2,z*2,5);
  // Angular glacial ribs, exposed scree and adjoining summits.
  base=max(base,.87f-abs(abs(X+.25f*Z)-1.5f)*.52f-.54f*abs(Z));
  return (max(core,max(base,.15f+.14f*m))+m*.23f-.11f*ridge+.012f*fb(x*10,z*22))*ease((z-1.0f)*1.3f)-.05f;
 }
 if(scene==2){
  float cape=-x-.66f-.19f*sinf(z*5.35f)+.14f*m+.075f*ridge;
  cape=max(cape,.054f-hypotf(x+.29f,z-1.10f)+.032f*fb(x*25,z*25));
  return min(.050f+sqrtf(abs(x))*.13f+.10f*m+.057f*sinf(2*z),cape*1.35f)+.027f*m+.022f*ridge-.022f;
 }
 float coast=abs(x-.045f-.16f*sinf(z*2.2f)-.40f*ease(z-3))+.085f*m;
 return min((coast-.30f)*1.27f,.14f+z*.085f+.115f*sinf(x*4+z)+.14f)+.175f*m-.078f*ridge-.10f;
}
void landscape(){
 const bool warm=scene==2;
 float h=scene==2?.456f:scene==3?.41f:.605f;
 int horizon=int(H*h);
 float eye=scene==2?.23f:scene==3?.39f:.068f;
 C sky=scene==0?C{47,94,166}:scene==1?C{18,64,133}:warm?C{66,113,168}:C{60,114,150};
 C mist=warm?C{255,196,145}:scene==0?C{254,194,179}:C{190,219,241};
 for(int j=0;j<H;j++)for(int i=0;i<W;i++){
   float x=float(i)/W,y=float(j)/H;
   auto c=mix(sky,mist,powf(sat(y/h),1.35f));
   float curl=fb(x*7,y*11,7,.61f);
   float cl=fb(x*5+8*scene+curl*.34f,y*21+curl*.62f+2*x,9,.64f);
   c=mix(c,mix(white,mist,.27),ease((cl+.032f)*1.62f)*(.42f+.41f*y));
   if(warm){
    float d=sqrtf(sq((x-.72f)*1.6f)+sq(y-.354f));
    c=mix(c,{255,225,159},.79f*expf(-6*d))+C{116,108,99}*(expf(-26*d)+ease((.019f-d)*700));
   }
   pix[j*W+i]=c;
 }
 // Front-to-back terrain slices projected through a pinhole camera.
 vector<int> top(W,H);
 float focal=1350;
 vector<float> previous(W),current(W);
 for(float z=.455f;z<10.f;z*=1.00055f){
  float unit=z/focal;
  for(int i=0;i<W;i++)current[i]=relief((i-.5f*W)*unit,z);
  float skyline=-100;
  for(int i=0;i<W;i++){
   skyline=max(skyline-unit*(scene==0?.39f:.68f),current[i]);
   float height=current[i];
   if(height<=0){
    int surface=clamp(int(horizon+eye/unit),0,H);
    if(surface<top[i]){for(int y=surface;y<top[i];y++)pix[y*W+i]={-999,0,0};top[i]=surface;}
    continue;
   }
   if(horizon+(eye-height)/unit>=top[i]+7)continue;
   float dx=(current[min(W-1,i+1)]-current[max(0,i-1)])/(2*unit);
   float dz=(height-previous[i])/(z*.00055f)-dx*(i-W*.5f)/focal;
   float norm=1/sqrtf(1+dx*dx+dz*dz);
   // Ray visibility on this sun-facing slice. Soften penumbrae and
   // attenuate skylight below the surrounding crest on several scales.
   float diffuse=sat(((scene==0?.36f:.56f)+dx*.83f)*norm);
   float shade=0;
   for(int k:{5,18,70,240}){
    float occlusion=.5f*(current[min(W-1,i+k)]+current[max(0,i-k)])-height;
    shade+=.25f*sat(.6f*occlusion/(k*unit)+.15f);
   }
   float gran=gridNoise(i,int(3200*z));
   float exposure=1-ease((skyline-height)/(unit*5+.015f*height));
   float sun=exposure*diffuse;
   float x=(i-W*.5f)*unit;
   float rock=fb(x*7,z*10,6);
   C col=(C{45,52,67}+C{155,136,110}*sun)*(.9f+.36f*rock+.19f*gran);
   if(scene<2){
     float snow=ease((height-(scene==0?.55f:.64f)+.11f*norm+.13f*rock-(scene==0?.10f:.20f)*(1-norm))*16);
     C frost=mix(scene==0?C{107,111,152}:C{118,157,198},scene==0?C{255,205,176}:ice,sat(sun*(scene==0?1.19f:1.53f)));
     col=mix(col,frost,snow);
   }
   float trees=ease((norm-.46f)*3.2f)*ease((.42f-height+.07f*rock)*11);
   if(scene==0)trees*=ease((.14f-height)*12);
   if(warm)trees*=.65f;
   col=mix(col,(C{12,28,31}+C{65,84,32}*sun)*(.64f+.6f*gran+.61f*rock),trees);
   col=col*(1-.68f*shade);
   C fog=scene==0?C{230,162,162}:warm?C{255,176,127}:C{178,207,237};
   float haze=1-expf(-max(z-.68f,0.f)*(warm?.29f:scene==3?.17f:.07f));
   if(scene==0)haze+=(.38f+.035f*rock)*expf(-4*height)*ease((z-1.6f)*3);
   col=mix(col,fog,haze);
   int begin=max(0,int(horizon+(eye-height)/unit-trees*gran*3));
   if(begin>=top[i])continue;
   for(int y=begin;y<top[i];y++)pix[y*W+i]=col;
   top[i]=begin;
  }
  swap(previous,current);
 }
 for(int i=0;i<W;i++)for(int y=horizon;y<top[i];y++)pix[y*W+i]={-999,0,0};
 auto source=pix;
 for(int i=0;i<W;i++)for(int j=horizon;j<H;j++){
  
  if(pix[j*W+i].r>=0)continue;
  float u=float(i)/W,v=float(j-horizon)/(H-horizon);
  float swell=fb(u*11,v*29,5);
  float wave=fb(u*54+3*swell,j*.50f+1.9f*swell,6,.64f)+.25f*swell;
  int r=clamp(int(2*horizon-j+wave*(12+v*76)),0,horizon-1);
  int a=clamp(i+int(wave*(15+v*52)),0,W-1);
  C c=source[r*W+a];
  float glow=warm?expf(-abs(u-.72f)*18)*sat(1.0f-v*1.6f):0;
  C sea=scene==3?C{3,64,77}:warm?C{27,67,99}:C{13,46,86};
  c=mix(c,sea,(scene>=2?.40f:.14f)+.44f*v+.09f*wave);
  if(warm){
   // Surf traces the coast and breaks into streaks on the swell.
   float z=eye*focal/max(1,j-horizon);
   float depth=-relief((i-W*.5f)*z/focal,z)/z;
   float foam=ease((.037f+.016f*swell-depth)*50);
   c=mix(c,ice,foam*ease((wave+.15f)*3)*.85f);
  }
  c=c+ice*(.09f*wave)+C{255,175,87}*(glow*(.81f+wave*1.4f+3.6f*ease((wave-.31f)*6)));
  pix[j*W+i]=c;
 }
}
void dab(float u,float v,float radius,C c,float alpha){
 int r=ceil(radius);
 for(int y=max(0,int(v)-r);y<=min(H-1,int(v)+r);y++)
 for(int x=max(0,int(u)-r);x<=min(W-1,int(u)+r);x++){
  float d=(sq(x-u)+sq(y-v))/(radius*radius);
  if(d<1)pix[y*W+x]=mix(pix[y*W+x],c,alpha*ease(1-d));
 }
}
void coral(float x,float y,float a,float len,C c){
 float d=cosf(a),s=sinf(a);
 float w=max(1.4f,len*.13f);
 for(int k=0;k<len;k++){
  float t=k/len;
  dab(x,y,w*(1-.25f*t),c*(.53f+.46f*t+.24f*rnd()),.96f);
  dab(x-w*.26f,y,w*.37f,c*(1.1f+.3f*rnd()),.67f);
  x+=s+.85f*(rnd()-.5f);y-=d;
 }
 if(len<5){dab(x,y,1+rnd()*2,c*1.65f,.93f);return;}
 coral(x,y,a*.73f-.12f-rnd()*.78f,len*(.56f+.27f*rnd()),c);
 coral(x,y,a*.73f+.12f+rnd()*.78f,len*(.56f+.27f*rnd()),c);
}
void underwater(){
 bool kelp=scene==5;
 for(int j=0;j<H;j++)for(int i=0;i<W;i++){
  float x=float(i)/W,y=float(j)/H;
  float rays=(x-.62f)/(y+.42f);
  float beam=fb(rays*53,12,6);
  float glow=expf(-3*sqrtf(sq((x-.62f)*1.5f)+sq(y-.02f)));
  float light=sat(glow*(1.22f+beam)+.23f*(1-y)+fb(6*x,5*y)*.125f);
  auto c=mix(kelp?C{1,34,47}:C{2,43,95},kelp?C{80,174,145}:C{24,200,224},light);
  float caustic=abs(fb(x*19,y*89,5));
  c=c+ice*(.76f*glow+ease((.07f-caustic)*15)*expf(-y*13)*.54f);
  pix[j*W+i]=c;
 }
 if(kelp){
  for(int n=0;n<68;n++){
   float base=(rnd()<.52f?.28f: .83f)+.39f*(rnd()-.5f);
   float p=rnd()*7,drift=rnd()*.12f;
   float z=float(n)/68;
   for(int j=H;j>=0;j-=2){
    float y=float(j)/H;
    float x=W*(base+drift*y+.033f*sinf(5*y+p)+.011f*sinf(24*y+p));
    C c=mix(C{52,141,129},C{6,26,22},z);
    dab(x,j,6*z+1,c,.85f);
    if(rnd()<.082f){
     float side=rnd()<.5f?1:-1,size=(23+101*z)*(.6f+rnd()*.7f);
     for(int k=0;k<size;k++){
      float t=k/size;
      float w=(3+12*z)*sinf(t*3.14f)+1;
      float X=x+side*(k*.52f+9*sinf(7*t+p));
      dab(X,j-k,w,c+C{76,65,3}*(sat(.5f-y)*sinf(t*4)),.7f);
     }
    }
   }
  }
 }else{
  // Successive shelves of submerged limestone. Coral fans grow at points
  // on each rock surface, with foreground shelves occluding their bases.
  for(int k=0;k<5;k++){
   float t=k*.25f;
   vector<int> bed(W);
   for(int i=0;i<W;i++){
    float u=float(i)/W;
    int y0=H*(.56f+.40f*t+.24f*sin(4*u+.1f)+.18f*fb(7*u,1+k*.36f,8,.62f));
    bed[i]=y0;
    for(int y=y0;y<H;y++){
      float a=fb(i*.012f,y*.018f+k*7,6,.67f);
      float l=ease(.48f+1.85f*a+.48f*gridNoise(i,y));
      C stone=mix(C{9,30,57},C{74,127,112},l*expf(-.007f*(y-y0)));
      pix[y*W+i]=mix(C{9,82,121},stone,.21f+.79f*t);
    }
   }
   for(int n=0;n<108;n++){
    int x=rng()%W;
    int y=bed[x]+rng()%95;
    if(y>H+120)continue;
    C color=n%4==0?C{223,76,47}:n%4==1?C{232,156,64}:n%4==2?C{42,139,133}:C{175,77,109};
    C c=mix(C{8,76,117},color,(.1f+.9f*t)*(.51f+.51f*rnd()));
    float len=(17+56*t)*(.31f+.82f*rnd());
    coral(x,y,1.7f*rnd()-.85f,len,c);
    for(int m=0;m<150;m++){
     float dx=(rnd()-.5f)*len*1.6f,dy=rnd()*len*.46f;
     dab(x+dx,y+dy-4,1+6*rnd(),mix(C{8,76,117},c*(.18f+.81f*rnd()),t),.75f);
    }
   }
  }
 }
 for(int n=0;n<5900;n++)dab(rnd()*W,rnd()*H,1+3*powf(rnd(),8),ice,rnd()*.46f);
}
void save(const char*name,bool night){
 auto f=fopen(name,"wb");if(!f)exit(1);
 jpeg_compress_struct enc{};jpeg_error_mgr err;enc.err=jpeg_std_error(&err);
 jpeg_create_compress(&enc);jpeg_stdio_dest(&enc,f);enc.image_width=W;enc.image_height=H;
 enc.input_components=3;enc.in_color_space=JCS_RGB;jpeg_set_defaults(&enc);jpeg_set_quality(&enc,86,TRUE);
 jpeg_start_compress(&enc,TRUE);
 vector<unsigned char> row(W*3);
 for(int y=0;y<H;y++){
  for(int x=0;x<W;x++){
   C c=pix[y*W+x];
   if(night){
    c={.24f*c.r+.0000013f*c.r*c.r*c.r,5+.39f*c.g,18+.52f*c.b};
    if(scene<4 && y<310 && gridNoise(x,y)>.99946f)c=c+ice*(.32f+.46f*gridNoise(y,x));
   }
   float grain=4*(gridNoise(x,y)-.5f);
   int k=x*3;
   for(float channel:{c.r,c.g,c.b})row[k++]=clamp(channel+grain,0.f,255.f);
  }
  auto data=row.data();jpeg_write_scanlines(&enc,&data,1);
 }
 jpeg_finish_compress(&enc);jpeg_destroy_compress(&enc);fclose(f);
}
int main(int argc,char**argv){
 if(argc!=2)return 1;
 scene=atoi(argv[1]);
 if(scene<0||scene>=6)return 2;
 const char*names[]={"fuji","alps","pacific","fjord","reef","abyss"};
 if(scene<4)landscape();else underwater();
 string prefix="public/themes/"+string(names[scene]);
 save((prefix+"-day.jpg").c_str(),false);save((prefix+"-night.jpg").c_str(),true);
}
