// SPDX-License-Identifier: AGPL-3.0-only
// Input is a bounded, orientation-normalized JPEG. Coordinates are clockwise
// from top left. Estimate the local paper tone before resampling into output.
static float scan_distance(fz_point a, fz_point b) {
    return hypotf(a.x-b.x, a.y-b.y);
}
static int scan_valid(fz_point *p, float w, float h, int automatic) {
    float area=0;
    for (int i=0; i<4; ++i) {
        fz_point a=p[i], b=p[(i+1)%4], c=p[(i+2)%4];
        if (!isfinite(a.x+a.y) || a.x<0 || a.y<0 || a.x>w || a.y>h ||
            scan_distance(a,b)<24 || (b.x-a.x)*(c.y-b.y)-(b.y-a.y)*(c.x-b.x)<16) return 0;
        area+=a.x*b.y-b.x*a.y;
    }
    return area > w*h*(automatic ? .40f : .01f);
}
// Reject text blocks on white pages. Real paper should separate from its
// surroundings on most sides, not just along one printed rule.
static int scan_edges(fz_pixmap *src,fz_point p[4]) {
    int edges=0;
    for(int i=0;i<4;i++){
        fz_point a=p[i],b=p[(i+1)%4];
        float d=scan_distance(a,b),dx=(a.y-b.y)/d,dy=(b.x-a.x)/d;
        int votes=0;
        for(int j=1;j<=24;j++){
            float x=a.x+(b.x-a.x)*j/25.f,y=a.y+(b.y-a.y)*j/25.f;
            float step=fz_maxi(5,fz_mini(src->w,src->h)/80);
            int l=(int)(x-dx*step),r=(int)(x+dx*step),t=(int)(y-dy*step),u=(int)(y+dy*step);
            if(l<0||r<0||l>=src->w||r>=src->w||t<0||u<0||t>=src->h||u>=src->h)continue;
            unsigned char *out=src->samples+t*src->stride+l*3,*in=src->samples+u*src->stride+r*3;
            if((int)in[0]+in[1]+in[2]-out[0]-out[1]-out[2]>42) votes++;
        }
        if(votes>=12)edges++;
    }
    return edges>=3;
}
// Extreme projections of a bright silhouette provide a second candidate when
// the line detector follows an interior table. Both must pass the edge test.
static void scan_extend(fz_point p[4],float bounds[4],fz_point a) {
    float v[]={-a.x-a.y,a.x-a.y,a.x+a.y,a.y-a.x};
    for(int i=0;i<4;i++) if(v[i]>bounds[i]) {bounds[i]=v[i];p[i]=a;}
}
static int scan_outline(fz_pixmap *src,fz_point p[4]) {
    int step=fz_maxi(2,fz_maxi(src->w,src->h)/500);
    float bounds[]={-FLT_MAX,-FLT_MAX,-FLT_MAX,-FLT_MAX};
    int peak=0;
    for(int y=step;y<src->h-step;y+=step)for(int x=step;x<src->w-step;x+=step){
        unsigned char *c=src->samples+y*src->stride+x*3;
        peak=fz_maxi(peak,c[0]+c[1]+c[2]);
    }
    int min=fz_maxi(360,peak*62/100);
    for(int y=step;y<src->h-step;y+=step)for(int x=step;x<src->w-step;x+=step){
        unsigned char *c=src->samples+y*src->stride+x*3;
        if(c[0]+c[1]+c[2]<min)continue;
        int votes=0;
        for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
            unsigned char *v=c+step*(j*src->stride+i*3);
            votes+=v[0]+v[1]+v[2]>=min;
        }
        if(votes>=6)scan_extend(p,bounds,fz_make_point(x,y));
    }
    return bounds[0]>-FLT_MAX && scan_valid(p,src->w,src->h,1) && scan_edges(src,p);
}
static void scan_filter(fz_context *ctx, fz_pixmap *pix, int mode, const void *stop) {
    if (!mode) return;
    int w=pix->w,h=pix->h;
    // A high percentile rejects dark text without following isolated glare.
    // Interpolating tile centers keeps shadow correction smooth at boundaries.
    float paper[65][65];
    int block=(fz_maxi(w,h)+31)/32;
    int nx=(w+block-1)/block,ny=(h+block-1)/block;
    for(int ty=0;ty<ny;ty++) {
        if(bpdf_interrupted(stop)) fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        for(int tx=0;tx<nx;tx++){
            int hist[256]={0}, total=0;
            for(int y=ty*block;y<fz_mini(h,(ty+1)*block);y+=2) {
                unsigned char *s=pix->samples+y*pix->stride+3*tx*block;
                for(int x=tx*block;x<fz_mini(w,(tx+1)*block);x+=2,s+=6) {
                    hist[(s[0]*77+s[1]*150+s[2]*29)>>8]++;total++;
                }
            }
            int k=255, sum=0;
            while(k>0 && (sum+=hist[k])<total/6+1) k--;
            paper[ty][tx]=fz_maxi(70,k);
        }
    }
    for(int y=0;y<h;y++){
        if(!(y%64) && bpdf_interrupted(stop)) fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        unsigned char *s=pix->samples+y*pix->stride;
        float v=fmaxf(0,(y+.5f)/block-.5f);
        int t=(int)v,b=fz_mini(ny-1,t+1);v-=t;
        for(int x=0;x<w;x++,s+=3){
            float u=fmaxf(0,(x+.5f)/block-.5f);
            int l=(int)u,r=fz_mini(nx-1,l+1);u-=l;
            float white=(paper[t][l]*(1-u)+paper[t][r]*u)*(1-v)
                       +(paper[b][l]*(1-u)+paper[b][r]*u)*v;
            float lum=(77*s[0]+150*s[1]+29*s[2])/256.f;
            float ratio=lum/white;
            if(mode==2 || mode==4) {
                // Grayscale or adaptive bilevel. Keep very faint ink in receipt mode.
                int value=mode==4 ? (ratio>.84f?255:0) : (int)((ratio-.12f)*306);
                s[0]=s[1]=s[2]=fz_clampi(value,0,255);
            } else {
                float tone=(ratio-(mode==3?.55f:.09f))*(mode==3?615:287);
                float sat=mode==3 ? 0 : 1.2f;
                for(int c=0;c<3;c++)s[c]=fz_clampi((int)(tone+sat*(s[c]-lum)),0,255);
            }
        }
    }
}
int bpdf_scan(const char *input,const char *dest,float *corners,int crop,int mode,int preview,int turns,const void *stop) {
    fz_context *ctx=fz_new_context(NULL,NULL,24<<20);
    if(!ctx)return -1;
    fz_image *im=NULL;fz_pixmap *src=NULL,*dst=NULL;
    int result=-1;
    fz_var(im);fz_var(src);fz_var(dst);fz_var(result);
    fz_try(ctx) {
        im=fz_new_image_from_file(ctx,input);
        if(im->w<32||im->h<32||im->w>4608||im->h>4608||(int64_t)im->w*im->h>13000000)
            fz_throw(ctx,FZ_ERROR_LIMIT,"Image size");
        src=fz_get_unscaled_pixmap_from_image(ctx,im);
        if(src->n!=3 || src->alpha || !fz_colorspace_is_rgb(ctx,src->colorspace))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"RGB JPEG required");
        int w=src->w,h=src->h;
        fz_point full[4]={{0,0},{w,0},{w,h},{0,h}},p[4];
        memcpy(p,full,sizeof(p));
        int detected=0;
        if(crop==1){
            fz_quad q;
            if(fz_detect_document(ctx,&q,src)) {
                fz_point points[4]={q.ul,q.ur,q.ll,q.lr};
                float bounds[]={-FLT_MAX,-FLT_MAX,-FLT_MAX,-FLT_MAX};
                for(int i=0;i<4;i++)scan_extend(p,bounds,points[i]);
                detected=scan_valid(p,w,h,1) && scan_edges(src,p);
            }
            if(!detected){
                detected=scan_outline(src,p);
                if(!detected)memcpy(p,full,sizeof(p));
            }
        } else if(crop==2){
            for(int i=0;i<4;i++)p[i]=fz_make_point(corners[2*i]*w,corners[2*i+1]*h);
            if(!scan_valid(p,w,h,0))fz_throw(ctx,FZ_ERROR_ARGUMENT,"Bad corners");
            detected=1;
        }
        for(int i=0;i<4;i++){corners[2*i]=p[i].x/w;corners[2*i+1]=p[i].y/h;}
        // Rotate the sampling coordinates, never resample a processed JPEG.
        for(int turn=0;turn<turns;turn++){
            fz_point prev=p[3];
            p[3]=p[2];p[2]=p[1];p[1]=p[0];p[0]=prev;
        }
        float width=fmaxf(scan_distance(p[0],p[1]),scan_distance(p[2],p[3]));
        float height=fmaxf(scan_distance(p[0],p[3]),scan_distance(p[1],p[2]));
        float factor=fminf(1,(preview?1250.f:3508.f)/fmaxf(width,height));
        int dw=fz_maxi(1,(int)roundf(width*factor)),dh=fz_maxi(1,(int)roundf(height*factor));
        if(bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        // Inverse projective map from the unit square to the paper quadrilateral.
        float dx=p[0].x-p[1].x+p[2].x-p[3].x,dy=p[0].y-p[1].y+p[2].y-p[3].y;
        float ax=p[1].x-p[2].x,ay=p[1].y-p[2].y,bx=p[3].x-p[2].x,by=p[3].y-p[2].y;
        float det=ax*by-bx*ay;
        if(fabsf(det)<1)fz_throw(ctx,FZ_ERROR_ARGUMENT,"Degenerate crop");
        float g=(dx*by-bx*dy)/det,k=(ax*dy-dx*ay)/det;
        if(fminf(1+g,fminf(1+k,1+g+k))<.001f)fz_throw(ctx,FZ_ERROR_ARGUMENT,"Degenerate crop");
        dst=fz_new_pixmap(ctx,fz_device_rgb(ctx),dw,dh,NULL,0);
        for(int y=0;y<dh;y++){
            if(!(y%64)&&bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
            float v=(y+.5f)/dh;
            unsigned char *d=dst->samples+y*dst->stride;
            for(int x=0;x<dw;x++){
                float u=(x+.5f)/dw,div=1/(1+g*u+k*v);
                float a=(1-u-v)*div,b=(1+g)*u*div,c=(1+k)*v*div;
                float sx=fz_clamp(p[0].x*a+p[1].x*b+p[3].x*c-.5f,0,w-1);
                float sy=fz_clamp(p[0].y*a+p[1].y*b+p[3].y*c-.5f,0,h-1);
                int ix=fz_mini(w-2,(int)sx),iy=fz_mini(h-2,(int)sy);
                float fx=sx-ix,fy=sy-iy;
                unsigned char *s=src->samples+iy*src->stride+ix*3,*t=s+src->stride;
                for(int j=0;j<3;j++) *d++=(unsigned char)(.5f+
                    (s[j]*(1-fx)+s[j+3]*fx)*(1-fy)+(t[j]*(1-fx)+t[j+3]*fx)*fy);
            }
        }
        scan_filter(ctx,dst,mode,stop);
        fz_save_pixmap_as_jpeg(ctx,dst,dest,preview?88:95);
        result=detected;
    }
    fz_always(ctx){fz_drop_pixmap(ctx,src);fz_drop_pixmap(ctx,dst);fz_drop_image(ctx,im);}
    fz_catch(ctx){fz_ignore_error(ctx);result=-1;}
    fz_drop_context(ctx);return result;
}
