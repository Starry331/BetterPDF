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
static void recognize(fz_context *ctx,pdf_document *doc,int index,float scale,const char *language,const char *output,const void *stop) {
    fz_pixmap *pix=NULL;
    TessBaseAPI *api=NULL;
    ETEXT_DESC *monitor=NULL;
    char *tsv=NULL;
    fz_output *out=NULL;
    fz_var(pix);fz_var(api);fz_var(monitor);fz_var(tsv);fz_var(out);
    fz_try(ctx){
        pix=fz_new_pixmap_from_page_number(ctx,(fz_document*)doc,index,fz_scale(scale,scale),fz_device_gray(ctx),0);
        // MuPDF owns the Leptonica allocator. Enter and leave it as a pair.
        api=ocr_init(ctx,language,getenv("TESSDATA_PREFIX"),NULL);
        monitor=TessMonitorCreate();
        if(!api||!monitor)
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"Missing recognition models");
        TessMonitorSetCancelThis(monitor,(void*)stop);
        TessMonitorSetCancelFunc(monitor,stop_ocr);
        TessMonitorSetDeadlineMSecs(monitor,120000);
        TessBaseAPISetImage(api,pix->samples,pix->w,pix->h,1,(int)pix->stride);
        TessBaseAPISetSourceResolution(api,(int)roundf(72*scale));
        TessBaseAPISetPageSegMode(api,PSM_AUTO);
        if(stop_ocr((void*)stop,0)||TessBaseAPIRecognize(api,monitor)!=0)
            fz_throw(ctx,FZ_ERROR_ABORT,"Recognition stopped");
        tsv=TessBaseAPIGetTsvText(api,0);
        if(!tsv||strlen(tsv)>4194304)fz_throw(ctx,FZ_ERROR_LIMIT,"OCR page too large");
        out=fz_new_output_with_path(ctx,output,0);
        fz_write_string(ctx,out,tsv);
        fz_close_output(ctx,out);
    }
    fz_always(ctx){
        fz_drop_output(ctx,out);
        if(tsv)TessDeleteText(tsv);
        if(monitor)TessMonitorDelete(monitor);
        if(api)ocr_fin(ctx,api);
        fz_drop_pixmap(ctx,pix);
    }
    fz_catch(ctx){fz_rethrow(ctx);}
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
