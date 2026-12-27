// SPDX-License-Identifier: AGPL-3.0-only
// Called only inside the C exception boundary in pdf.c.
static void compact_images(fz_context *ctx, pdf_document *doc, int level) {
    if (!level) return;
    pdf_image_rewriter_options o = {0};
    int dpi = level==1 ? 240 : level==2 ? 150 : level==3 ? 110 : 72;
    char *quality = level==1 ? "90" : level==2 ? "78" : level==3 ? "65" : "45";
#define PROFILE(channel) \
    o.channel##_image_subsample_method=FZ_SUBSAMPLE_BICUBIC; \
    o.channel##_image_subsample_threshold=dpi*5/4; \
    o.channel##_image_subsample_to=dpi; \
    o.channel##_image_recompress_method=FZ_RECOMPRESS_JPEG; \
    o.channel##_image_recompress_quality=quality
    PROFILE(color_lossy);
    PROFILE(color_lossless);
    PROFILE(gray_lossy);
    PROFILE(gray_lossless);
#undef PROFILE
    o.recompress_when=FZ_RECOMPRESS_WHEN_SMALLER;
    pdf_rewrite_images(ctx,doc,&o);
}

static void append_pdf(fz_context *ctx, pdf_document *doc, const char *src) {
    pdf_document *other=NULL;
    pdf_graft_map *map=NULL;
    fz_var(other);fz_var(map);
    fz_try(ctx) {
        other=pdf_open_document(ctx,src);
        if (pdf_needs_password(ctx,other))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"Unlock the other PDF first");
        int n=pdf_count_pages(ctx,other);
        if(n<1||n>20000-pdf_count_pages(ctx,doc))
            fz_throw(ctx,FZ_ERROR_LIMIT,"Page budget");
        // Grafting does not copy the annotation tree. Keep its rendered appearance.
        pdf_bake_document(ctx,other,1,1);
        map=pdf_new_graft_map(ctx,doc);
        for(int i=0;i<n;++i) pdf_graft_mapped_page(ctx,map,-1,other,i);
    }
    fz_always(ctx){pdf_drop_graft_map(ctx,map);pdf_drop_document(ctx,other);}
    fz_catch(ctx){fz_rethrow(ctx);}
}

static void bitmap_pages(fz_context *ctx,pdf_document *doc,const char *dest,int gray) {
    if(pdf_needs_password(ctx,doc))fz_throw(ctx,FZ_ERROR_ARGUMENT,"Unlock first");
    fz_document_writer *writer=NULL;
    fz_page *page=NULL;
    fz_image *image=NULL;
    fz_pixmap *pix=NULL;
    fz_var(writer);fz_var(page);fz_var(image);fz_var(pix);
    fz_try(ctx){
        writer=fz_new_pdf_writer(ctx,dest,"compress,compress-images");
        int n=pdf_count_pages(ctx,doc);
        double budget=96*1024*1024;
        for(int i=0;i<n;i++){
            page=fz_load_page(ctx,(fz_document*)doc,i);
            fz_rect box=fz_bound_page(ctx,page);
            float w=box.x1-box.x0,h=box.y1-box.y0;
            double pixels=ceil(2*w)*ceil(2*h);
            budget-=pixels*(gray?1:3);
            if(!isfinite(pixels)||pixels<=0||pixels>8000000||w>4096||h>4096||budget<0)
                fz_throw(ctx,FZ_ERROR_LIMIT,"Bitmap budget exceeded");
            pix=fz_new_pixmap_from_page(ctx,page,fz_scale(2,2),gray?fz_device_gray(ctx):fz_device_rgb(ctx),0);
            image=fz_new_image_from_pixmap(ctx,pix,NULL);
            fz_device *dev=fz_begin_page(ctx,writer,fz_make_rect(0,0,w,h));
            fz_fill_image(ctx,dev,image,fz_scale(w,h),1,fz_default_color_params);
            fz_end_page(ctx,writer);
            fz_drop_image(ctx,image);image=NULL;
            fz_drop_pixmap(ctx,pix);pix=NULL;
            fz_drop_page(ctx,page);page=NULL;
        }
        fz_close_document_writer(ctx,writer);
    }
    fz_always(ctx){
        fz_drop_page(ctx,page);
        fz_drop_image(ctx,image);
        fz_drop_pixmap(ctx,pix);
        fz_drop_document_writer(ctx,writer);
    }
    fz_catch(ctx){fz_rethrow(ctx);}
}

// Wrap existing streams so text remains searchable and shared streams stay intact.
// Preserve page rotation. Clip to the old crop box to avoid revealing hidden content.
static void fit_sheet(fz_context *ctx,pdf_document *doc,pdf_obj *obj,float width,float height) {
    fz_rect box;
    fz_matrix transform;
    pdf_page_obj_transform(ctx,obj,&box,&transform);
    int rotate=pdf_to_int(ctx,pdf_dict_get_inheritable(ctx,obj,PDF_NAME(Rotate)));
    if (rotate%180!=0) {float tmp=width;width=height;height=tmp;}
    float w=box.x1-box.x0,h=box.y1-box.y0;
    float scale=fminf(width/w,height/h);
    if(!(scale>0)||!isfinite(scale)||w<=0||h<=0||!isfinite(w+h))
        fz_throw(ctx,FZ_ERROR_LIMIT,"Invalid page bounds");
    float tx=(width-w*scale)/2-scale*box.x0,ty=(height-h*scale)/2-scale*box.y0;
    pdf_obj *annotations=pdf_dict_get(ctx,obj,PDF_NAME(Annots));
    for(int i=0;i<pdf_array_len(ctx,annotations);++i){
        pdf_obj *a=pdf_array_get(ctx,annotations,i);
        // Don't move a rectangle apart from separate geometric coordinates.
        const char *unsupported[]={"InkList","QuadPoints","Vertices","L","CL","Path"};
        for(size_t k=0;k<sizeof(unsupported)/sizeof(*unsupported);k++)
            if(pdf_dict_gets(ctx,a,unsupported[k]))fz_throw(ctx,FZ_ERROR_ARGUMENT,"Flatten geometry before resizing");
        fz_rect r=pdf_dict_get_rect(ctx,a,PDF_NAME(Rect));
        pdf_dict_put_rect(ctx,a,PDF_NAME(Rect),fz_transform_rect(r,fz_make_matrix(scale,0,0,scale,tx,ty)));
    }
    pdf_obj *parts=NULL;fz_buffer *op=NULL;
    fz_var(parts);fz_var(op);
    fz_try(ctx){
        parts=pdf_new_array(ctx,doc,3);
        op=fz_new_buffer(ctx,256);
        fz_append_printf(ctx,op,"q %g 0 0 %g %g %g cm %g %g %g %g re W n\n",scale,scale,tx,ty,box.x0,box.y0,w,h);
        pdf_array_push_drop(ctx,parts,pdf_add_stream(ctx,doc,op,NULL,0));
        pdf_obj *contents=pdf_dict_get(ctx,obj,PDF_NAME(Contents));
        if(pdf_is_array(ctx,contents)){
            for(int k=0;k<pdf_array_len(ctx,contents);k++)pdf_array_push(ctx,parts,pdf_array_get(ctx,contents,k));
        }else if(contents)pdf_array_push(ctx,parts,contents);
        fz_drop_buffer(ctx,op);op=NULL;
        op=fz_new_buffer_from_copied_data(ctx,(const unsigned char*)"\nQ\n",3);
        pdf_array_push_drop(ctx,parts,pdf_add_stream(ctx,doc,op,NULL,0));
        pdf_dict_put(ctx,obj,PDF_NAME(Contents),parts);
        pdf_dict_put_int(ctx,obj,PDF_NAME(UserUnit),1);
        fz_rect sheet=fz_make_rect(0,0,width,height);
        pdf_dict_put_rect(ctx,obj,PDF_NAME(MediaBox),sheet);
        pdf_dict_put_rect(ctx,obj,PDF_NAME(CropBox),sheet);
        pdf_dict_del(ctx,obj,PDF_NAME(TrimBox));pdf_dict_del(ctx,obj,PDF_NAME(BleedBox));
        pdf_dict_del(ctx,obj,PDF_NAME(ArtBox));
    }
    fz_always(ctx){pdf_drop_obj(ctx,parts);fz_drop_buffer(ctx,op);}
    fz_catch(ctx){fz_rethrow(ctx);}
}

// A named independent annotation can be removed without redacting surrounding text.
static int marked(fz_context *ctx,pdf_annot *annot){
    return pdf_annot_type(ctx,annot)==PDF_ANNOT_WATERMARK ||
        (pdf_annot_type(ctx,annot)==PDF_ANNOT_FREE_TEXT &&
         pdf_to_int(ctx,pdf_dict_gets(ctx,pdf_annot_obj(ctx,annot),"BPDFWatermark"))==1);
}
static void stamp(fz_context *ctx,pdf_page *page,const char *value,float alpha){
    fz_rect b=fz_bound_page(ctx,(fz_page*)page);
    float w=b.x1-b.x0,h=b.y1-b.y0;
    float size=fminf(42,fminf(h/10,w*.8f/fmaxf(1,fz_utflen(value))));
    if(size<5)fz_throw(ctx,FZ_ERROR_LIMIT,"Watermark too wide");
    pdf_annot *a=pdf_create_annot(ctx,page,PDF_ANNOT_FREE_TEXT);
    fz_try(ctx){
        float color[3]={0.22f,0.30f,0.45f};
        float mid=(b.y0+b.y1)*.5f;
        pdf_set_annot_rect(ctx,a,fz_make_rect(b.x0+4,mid-.65f*size,b.x1-4,mid+1.15f*size));
        pdf_set_annot_border_width(ctx,a,0);
        pdf_set_annot_quadding(ctx,a,1);
        pdf_set_annot_language(ctx,a,FZ_LANG_zh_Hans);
        pdf_set_annot_default_appearance(ctx,a,"Helv",size,3,color);
        pdf_set_annot_opacity(ctx,a,alpha);
        pdf_set_annot_contents(ctx,a,value);
        pdf_dict_puts_drop(ctx,pdf_annot_obj(ctx,a),"BPDFWatermark",pdf_new_int(ctx,1));
        pdf_update_annot(ctx,a);
    }
    fz_always(ctx){pdf_drop_annot(ctx,a);}
    fz_catch(ctx){fz_rethrow(ctx);}
}

// Match the visible sheet, including any rotation and crop, without copying resources.
static void insert_blank_sheet(fz_context *ctx, pdf_document *doc, int index) {
    pdf_page *source = pdf_load_page(ctx, doc, index);
    pdf_obj *blank = NULL, *resources = NULL;
    fz_buffer *contents = NULL;
    fz_var(blank); fz_var(resources); fz_var(contents);
    fz_try(ctx) {
        fz_rect b = fz_bound_page(ctx, (fz_page *)source);
        float w = b.x1-b.x0, h = b.y1-b.y0;
        if (!(w >= 1 && h >= 1 && w <= 14400 && h <= 14400))
            fz_throw(ctx, FZ_ERROR_LIMIT, "Unsupported page dimensions");
        resources = pdf_new_dict(ctx, doc, 0);
        contents = fz_new_buffer(ctx, 1);
        blank = pdf_add_page(ctx, doc, fz_make_rect(0, 0, w, h), 0, resources, contents);
        pdf_insert_page(ctx, doc, index+1, blank);
    }
    fz_always(ctx) {
        pdf_drop_obj(ctx, blank);
        pdf_drop_obj(ctx, resources);
        fz_drop_buffer(ctx, contents);
        fz_drop_page(ctx, (fz_page *)source);
    }
    fz_catch(ctx) { fz_rethrow(ctx); }
}

// Review cleanup deliberately excludes ink, widgets, free text and redaction marks.
static int remove_page_marks(fz_context *ctx, pdf_page *page, int numbering) {
    int removed = 0;
    for (pdf_annot *a = pdf_first_annot(ctx,page), *next; a; a = next) {
        next = pdf_next_annot(ctx,a);
        enum pdf_annot_type type = pdf_annot_type(ctx,a);
        if (numbering) {
            if (type != PDF_ANNOT_FREE_TEXT ||
                pdf_to_int(ctx, pdf_dict_gets(ctx,pdf_annot_obj(ctx,a),"BPDFPageNumber")) != 1)
                continue;
        } else if (type != PDF_ANNOT_TEXT && type != PDF_ANNOT_HIGHLIGHT) continue;
        pdf_delete_annot(ctx, page, a);
        removed++;
    }
    return removed;
}

static void number_sheet(fz_context *ctx, pdf_page *page, int number) {
    fz_rect b = fz_bound_page(ctx, (fz_page *)page);
    if (!(b.x1-b.x0 >= 60 && b.y1-b.y0 >= 48))
        fz_throw(ctx,FZ_ERROR_LIMIT,"Page too small for numbering");
    float cx = (b.x0+b.x1)/2;
    pdf_annot *a = pdf_create_annot(ctx,page,PDF_ANNOT_FREE_TEXT);
    fz_try(ctx) {
        char label[16];
        float color[] = {0.22f,0.26f,0.32f};
        fz_snprintf(label,sizeof(label),"%d",number);
        int rotation = pdf_dict_get_inheritable_int(ctx,page->obj,PDF_NAME(Rotate));
        pdf_obj *obj = pdf_annot_obj(ctx,a);
        pdf_dict_puts_drop(ctx,obj,"BPDFPageNumber",pdf_new_int(ctx,1));
        pdf_dict_put_int(ctx,obj,PDF_NAME(Rotate),(rotation%360+360)%360);
        pdf_set_annot_rect(ctx,a,fz_make_rect(cx-28,b.y1-28,cx+28,b.y1-10));
        pdf_set_annot_flags(ctx,a,PDF_ANNOT_IS_PRINT);
        pdf_set_annot_border_width(ctx,a,0);
        pdf_set_annot_quadding(ctx,a,1);
        pdf_set_annot_default_appearance(ctx,a,"Helv",10,3,color);
        pdf_set_annot_contents(ctx,a,label);
        pdf_update_annot(ctx,a);
    }
    fz_always(ctx) { pdf_drop_annot(ctx,a); }
    fz_catch(ctx) { fz_rethrow(ctx); }
}
