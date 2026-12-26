// SPDX-License-Identifier: AGPL-3.0-only
#include <tesseract/capi.h>
#include "tessocr.h"
static bool stop_ocr(void *stop, int words) {
    (void)words;
    return stop && bpdf_interrupted(stop);
}
static int stop_writer(fz_context *ctx,void *stop,int page,int percent) {
    (void)ctx;(void)page;(void)percent;
    return stop_ocr(stop,0);
}
// One handle per export, used only under the Rust OCR guard. The context
// must outlive TessBaseAPI because MuPDF owns the Leptonica allocator.
typedef struct {
    fz_context *ctx;
    pdf_document *doc;
    TessBaseAPI *api;
    int pages;
    char *text;
    unsigned char digest[32];
    int width, height, dpi;
} bpdf_ocr;

void bpdf_ocr_drop(bpdf_ocr *s) {
    if (!s) return;
    if (s->text) TessDeleteText(s->text);
    if (s->api) ocr_fin(s->ctx, s->api);
    if (s->doc) pdf_drop_document(s->ctx, s->doc);
    fz_drop_context(s->ctx);
    free(s);
}

bpdf_ocr *bpdf_ocr_open(const char *path, const char *password, const char *models) {
    bpdf_ocr *s = calloc(1, sizeof(*s));
    if (!s) return NULL;
    fz_context *ctx = s->ctx = fz_new_context(NULL, NULL, 32*1024*1024);
    if (!ctx) { free(s); return NULL; }
    fz_try(ctx) {
        s->doc = pdf_open_document(ctx, path);
        if (pdf_needs_password(ctx,s->doc) && !pdf_authenticate_password(ctx,s->doc,password))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"Password required");
        s->pages = pdf_count_pages(ctx,s->doc);
        if (s->pages < 1 || s->pages > 20000)
            fz_throw(ctx,FZ_ERROR_LIMIT,"Bad page count");
        s->api = ocr_init(ctx,models,getenv("TESSDATA_PREFIX"),NULL);
        if (!s->api) fz_throw(ctx,FZ_ERROR_ARGUMENT,"Missing models");
    }
    fz_catch(ctx) {
        fz_ignore_error(ctx);
        bpdf_ocr_drop(s);
        return NULL;
    }
    return s;
}

// The returned TSV is owned by the handle until the next page or drop.
// No OCR text files are written into the mobile workspace.
const char *bpdf_ocr_read(bpdf_ocr *s, int index, float scale, const void *stop) {
    if (!s || index<0 || index>=s->pages || !isfinite(scale) || scale<=0 || scale>3)
        return NULL;
    fz_context *ctx=s->ctx;
    fz_pixmap *pix=NULL;
    fz_page *page=NULL;
    ETEXT_DESC *monitor=NULL;
    fz_var(pix); fz_var(page); fz_var(monitor);
    fz_try(ctx) {
        if (stop_ocr((void*)stop,0)) fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        page=fz_load_page(ctx,(fz_document*)s->doc,index);
        fz_matrix matrix=fz_scale(scale,scale);
        fz_irect box=fz_round_rect(fz_transform_rect(fz_bound_page(ctx,page),matrix));
        double w=(double)box.x1-box.x0, h=(double)box.y1-box.y0;
        // Allow rounding to an outward pixel boundary.
        if (!(w>0 && h>0 && w<=8194 && h<=8194 && w*h<=8020000))
            fz_throw(ctx,FZ_ERROR_LIMIT,"OCR page too large");
        pix=fz_new_pixmap_from_page(ctx,page,matrix,fz_device_gray(ctx),0);
        int dpi=(int)roundf(72*scale);
        unsigned char digest[32];
        fz_sha256 hash;
        fz_sha256_init(&hash);
        for (int y=0;y<pix->h;y++)
            fz_sha256_update(&hash,pix->samples+(ptrdiff_t)y*pix->stride,pix->w);
        fz_sha256_final(&hash,digest);
        // Only reuse an exact raster from this immutable document and model.
        if (!s->text || s->width!=pix->w || s->height!=pix->h || s->dpi!=dpi ||
            memcmp(digest,s->digest,sizeof(digest))!=0) {
            if (s->text) { TessDeleteText(s->text); s->text=NULL; }
            monitor=TessMonitorCreate();
            if (!monitor) fz_throw(ctx,FZ_ERROR_LIMIT,"Missing OCR monitor");
            TessMonitorSetCancelThis(monitor,(void*)stop);
            TessMonitorSetCancelFunc(monitor,stop_ocr);
            TessMonitorSetDeadlineMSecs(monitor,120000);
            TessBaseAPISetImage(s->api,pix->samples,pix->w,pix->h,1,(int)pix->stride);
            TessBaseAPISetSourceResolution(s->api,dpi);
            TessBaseAPISetPageSegMode(s->api,PSM_AUTO);
            if (stop_ocr((void*)stop,0) || TessBaseAPIRecognize(s->api,monitor)!=0)
                fz_throw(ctx,FZ_ERROR_ABORT,"Recognition stopped");
            s->text=TessBaseAPIGetTsvText(s->api,0);
            if (!s->text || strlen(s->text)>4194304)
                fz_throw(ctx,FZ_ERROR_LIMIT,"OCR page too large");
            memcpy(s->digest,digest,sizeof(digest));
            s->width=pix->w; s->height=pix->h; s->dpi=dpi;
        }
    }
    fz_always(ctx) {
        TessBaseAPIClear(s->api);
        if (monitor) TessMonitorDelete(monitor);
        fz_drop_pixmap(ctx,pix);
        fz_drop_page(ctx,page);
    }
    fz_catch(ctx) { fz_ignore_error(ctx); return NULL; }
    return s->text;
}
static void searchable(fz_context *ctx,pdf_document *doc,int count,const char *dest,
                       const char *models,const void *stop){
    if(!models || !*models) models="eng+chi_sim+chi_tra";
    if(strcmp(models,"eng") && strcmp(models,"chi_sim+eng") &&
       strcmp(models,"chi_tra+eng") && strcmp(models,"eng+chi_sim+chi_tra"))
        fz_throw(ctx,FZ_ERROR_ARGUMENT,"Unsupported OCR language");
    char options[96];
    // The RGB PDF writer and grayscale TSV path resample differently.
    // Keep the small-stroke Traditional Chinese regression in both probes.
    int dpi=strstr(models,"chi_tra") ? 210 : 216;
    // A PDF/OCR writer has a single resolution. Inspect only page boxes so
    // large photo pages fit the same memory budget without cropping them.
    for(int i=0;i<count;i++){
        if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        fz_rect box;
        fz_matrix transform;
        pdf_page_obj_transform(ctx,pdf_lookup_page_obj(ctx,doc,i),&box,&transform);
        box=fz_transform_rect(box,transform);
        double w=box.x1-box.x0,h=box.y1-box.y0;
        if(!(w>0 && h>0 && w<=2730 && h<=2730))
            fz_throw(ctx,FZ_ERROR_LIMIT,"OCR image too large");
        while(dpi>72 && ceil(w*dpi/72.0)*ceil(h*dpi/72.0)>7990000) dpi--;
    }
    double scale=dpi/72.0;
    snprintf(options,sizeof(options),"resolution=%d,ocr-language=%s,compression=flate",dpi,models);
    fz_document_writer *writer=NULL;
    fz_page *page=NULL;
    fz_var(writer);fz_var(page);
    fz_try(ctx){
        writer=fz_new_pdfocr_writer(ctx,dest,options);
        fz_pdfocr_writer_set_progress(ctx,writer,stop_writer,(void*)stop);
        for(int i=0;i<count;i++){
            if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
            page=fz_load_page(ctx,(fz_document*)doc,i);
            fz_rect b=fz_bound_page(ctx,page);
            double w=b.x1-b.x0,h=b.y1-b.y0;
            if(!(w>0 && h>0 && w<=2730 && h<=2730 && ceil(scale*w)*ceil(scale*h)<=8000000))
                fz_throw(ctx,FZ_ERROR_LIMIT,"OCR image too large");
            fz_device *dev=fz_begin_page(ctx,writer,b);
            fz_run_page(ctx,page,dev,fz_identity,NULL);
            fz_end_page(ctx,writer);
            fz_drop_page(ctx,page);page=NULL;
        }
        fz_close_document_writer(ctx,writer);
    }
    fz_always(ctx){fz_drop_page(ctx,page);fz_drop_document_writer(ctx,writer);}
    fz_catch(ctx){fz_rethrow(ctx);}
}

static void layout_images(fz_context *ctx,fz_stext_page *layout,const char *dest,const void *stop) {
    int count=0;
    double pixels=0;
    for(fz_stext_block *b=layout->first_block;b;b=b->next) {
        if(b->type!=FZ_STEXT_BLOCK_IMAGE)continue;
        if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
        fz_image *im=b->u.i.image;
        pixels+=(double)im->w*im->h;
        char path[4096];
        int len=snprintf(path,sizeof(path),"%s-%d.png",dest,count++);
        if(len<0||(size_t)len>=sizeof(path)||pixels>24000000||count>256)
            fz_throw(ctx,FZ_ERROR_LIMIT,"Too many image assets");
        fz_buffer *png=fz_new_buffer_from_image_as_png(ctx,im,fz_default_color_params);
        fz_try(ctx){fz_save_buffer(ctx,png,path);}
        fz_always(ctx){fz_drop_buffer(ctx,png);}
        fz_catch(ctx){fz_rethrow(ctx);}
    }
}
