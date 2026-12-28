// SPDX-License-Identifier: AGPL-3.0-only
#include <tesseract/capi.h>
#include "tessocr.h"
extern int bpdf_scan_digest(const unsigned char *, size_t, unsigned char *);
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
    char *text;
    unsigned char digest[32];
    int width, height, dpi;
} scan_result;
typedef struct {
    fz_context *ctx;
    pdf_document *doc;
    TessBaseAPI *api;
    int pages;
    // Bounded to one current TSV plus three small recent scans (<=768 KiB).
    scan_result recent[4];
} bpdf_ocr;

void bpdf_ocr_drop(bpdf_ocr *s) {
    if (!s) return;
    for (int i=0;i<4;++i) if (s->recent[i].text) TessDeleteText(s->recent[i].text);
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
        if (pix->stride!=pix->w || !bpdf_scan_digest(pix->samples,(size_t)pix->w*pix->h,digest)) {
            fz_sha256 hash;
            fz_sha256_init(&hash);
            for (int y=0;y<pix->h;y++)
                fz_sha256_update(&hash,pix->samples+(ptrdiff_t)y*pix->stride,pix->w);
            fz_sha256_final(&hash,digest);
        }
        // Only reuse an exact raster from this immutable document and model.
        int hit=0;
        while (hit<4) {
            scan_result *r=&s->recent[hit];
            if (r->text && r->width==pix->w && r->height==pix->h && r->dpi==dpi &&
                !memcmp(digest,r->digest,sizeof(digest))) break;
            hit++;
        }
        scan_result *result=&s->recent[0];
        if (hit<4) {
            scan_result saved=s->recent[hit];
            memmove(result+1,result,hit*sizeof(*result));
            *result=saved;
        } else {
            if (result->text && strlen(result->text)<=262144) {
                if (s->recent[3].text) TessDeleteText(s->recent[3].text);
                memmove(result+1,result,3*sizeof(*result));
            } else if (result->text) TessDeleteText(result->text);
            memset(result,0,sizeof(*result));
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
            result->text=TessBaseAPIGetTsvText(s->api,0);
            if (!result->text || strlen(result->text)>4194304)
                fz_throw(ctx,FZ_ERROR_LIMIT,"OCR page too large");
            memcpy(result->digest,digest,sizeof(digest));
            result->width=pix->w; result->height=pix->h; result->dpi=dpi;
        }
    }
    fz_always(ctx) {
        TessBaseAPIClear(s->api);
        if (monitor) TessMonitorDelete(monitor);
        fz_drop_pixmap(ctx,pix);
        fz_drop_page(ctx,page);
    }
    fz_catch(ctx) { fz_ignore_error(ctx); return NULL; }
    return s->recent[0].text;
}
// A heading over an image is not a searchable page. Retain only ordinary
// text pages without images, annotations, optional content or page groups.
static int native_text_page(fz_context *ctx,pdf_document *doc,int i) {
    pdf_obj *obj=pdf_lookup_page_obj(ctx,doc,i);
    if(pdf_dict_gets(ctx,obj,"Annots") || pdf_dict_gets(ctx,obj,"Group") ||
       pdf_dict_gets(ctx,obj,"UserUnit")) return 0;
    fz_stext_options opts={0};
    opts.flags=FZ_STEXT_PRESERVE_IMAGES;
    fz_stext_page *layout=NULL;
    int letters=0,unsafe=0;
    fz_var(layout);fz_var(letters);fz_var(unsafe);
    fz_try(ctx) {
        layout=fz_new_stext_page_from_page_number(ctx,(fz_document*)doc,i,&opts);
        for(fz_stext_block *b=layout->first_block;b && !unsafe;b=b->next) {
            if(b->type!=FZ_STEXT_BLOCK_TEXT) {unsafe=1;break;}
            for(fz_stext_line *l=b->u.t.first_line;l;l=l->next) {
                for(fz_stext_char *ch=l->first_char;ch;ch=ch->next) {
                    int c=ch->c;
                    if(!c || c==0xfffd)unsafe=1;
                    if(letters<12 && ((c>='a'&&c<='z') || (c>='A'&&c<='Z') ||
                        (c>='0'&&c<='9') || (c>=0x3400&&c<=0x9fff))) letters++;
                }
            }
        }
    }
    fz_always(ctx){fz_drop_stext_page(ctx,layout);}
    fz_catch(ctx){fz_ignore_error(ctx);return 0;}
    return !unsafe && letters>=12;
}

// Write only the scanned subset with MuPDF's streaming writer. The scratch
// file belongs to the Rust TempPath; every error/cancellation drops it.
static void combine_ocr(fz_context *ctx,pdf_document *doc,const char *scratch,
                        const char *dest,const unsigned char *keep,int pages,int scans,
                        const void *stop) {
    pdf_document *output=NULL,*recognized=NULL;
    pdf_graft_map *originals=NULL,*layers=NULL;
    fz_var(output);fz_var(recognized);fz_var(originals);fz_var(layers);
    fz_try(ctx) {
        output=pdf_create_document(ctx);
        originals=pdf_new_graft_map(ctx,output);
        if(scans) {
            recognized=pdf_open_document(ctx,scratch);
            if(pdf_count_pages(ctx,recognized)!=scans)
                fz_throw(ctx,FZ_ERROR_FORMAT,"Incomplete OCR subset");
            layers=pdf_new_graft_map(ctx,output);
        }
        int j=0;
        for(int i=0;i<pages;i++) {
            if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
            if(keep[i])pdf_graft_mapped_page(ctx,originals,-1,doc,i);
            else pdf_graft_mapped_page(ctx,layers,-1,recognized,j++);
        }
        if(j!=scans || pdf_count_pages(ctx,output)!=pages)
            fz_throw(ctx,FZ_ERROR_FORMAT,"Incomplete OCR document");
        pdf_write_options opts=pdf_default_write_options;
        opts.do_garbage=1;
        pdf_save_document(ctx,output,dest,&opts);
    }
    fz_always(ctx){
        pdf_drop_graft_map(ctx,layers);pdf_drop_graft_map(ctx,originals);
        pdf_drop_document(ctx,recognized);pdf_drop_document(ctx,output);
    }
    fz_catch(ctx){fz_rethrow(ctx);}
}
static void searchable(fz_context *ctx,pdf_document *doc,int count,const char *dest,
                       const char *scratch,const char *models,const void *stop){
    if(!models || !*models) models="eng+chi_sim+chi_tra";
    if(strcmp(models,"eng") && strcmp(models,"chi_sim+eng") &&
       strcmp(models,"chi_tra+eng") && strcmp(models,"eng+chi_sim+chi_tra"))
        fz_throw(ctx,FZ_ERROR_ARGUMENT,"Unsupported OCR language");
    char options[96];
    // The RGB PDF writer and grayscale TSV path resample differently.
    // Keep the small-stroke Traditional Chinese regression in both probes.
    int dpi=strstr(models,"chi_tra") ? 210 : 216;
    unsigned char *keep=NULL;
    fz_document_writer *writer=NULL;
    fz_page *page=NULL;
    fz_var(keep);fz_var(writer);fz_var(page);fz_var(dpi);
    fz_try(ctx){
        int scans=0;
        keep=fz_calloc(ctx,count,1);
        pdf_obj *root=pdf_dict_gets(ctx,pdf_trailer(ctx,doc),"Root");
        int optional=pdf_dict_gets(ctx,root,"OCProperties")!=NULL;
        // Only scanned pages constrain the raster resolution of the writer.
        for(int i=0;i<count;i++){
            if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
            if(!optional && native_text_page(ctx,doc,i)){keep[i]=1;continue;}
            scans++;
            fz_rect box;
            fz_matrix transform;
            pdf_page_obj_transform(ctx,pdf_lookup_page_obj(ctx,doc,i),&box,&transform);
            box=fz_transform_rect(box,transform);
            double w=box.x1-box.x0,h=box.y1-box.y0;
            if(!(w>0 && h>0 && w<=2730 && h<=2730))
                fz_throw(ctx,FZ_ERROR_LIMIT,"OCR image too large");
            while(dpi>72 && ceil(w*dpi/72.0)*ceil(h*dpi/72.0)>7990000) dpi--;
        }
        if(scans){
            double scale=dpi/72.0;
            snprintf(options,sizeof(options),"resolution=%d,ocr-language=%s,compression=flate",dpi,models);
            writer=fz_new_pdfocr_writer(ctx,scans==count?dest:scratch,options);
            fz_pdfocr_writer_set_progress(ctx,writer,stop_writer,(void*)stop);
            for(int i=0;i<count;i++){
                if(stop_ocr((void*)stop,0))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
                if(keep[i]) continue;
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
            fz_drop_document_writer(ctx,writer);writer=NULL;
        }
        if(scans<count)combine_ocr(ctx,doc,scratch,dest,keep,count,scans,stop);
    }
    fz_always(ctx){
        fz_drop_page(ctx,page);fz_drop_document_writer(ctx,writer);fz_free(ctx,keep);
    }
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
