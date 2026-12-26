// SPDX-License-Identifier: AGPL-3.0-only
// Catch MuPDF exceptions entirely within C. Only application-owned paths
// reach this interface, and every mutating operation gets a fresh destination.
#define BPDF_LIBRARY 1
#include "../../native/reader.c"
#include <mupdf/pdf.h>
#include "tools.h"

extern int bpdf_interrupted(const void *);
#include "recognize.h"
#include "archive.h"
#include "objects.h"
enum { COUNT, TEXT, ROTATE, EXTRACT, FLATTEN, NOTE, REPAIR, DELETE_PAGE, UNLOCK, LAYOUT, COMPRESS, PROTECT, CROP, REVERSE, MERGE, GRAY, RASTER, WIDGET, FIELDS, RESIZE, REORDER, STAMP, UNSTAMP, MARKS, OCR_TEXT, OCR_PDF, ARCHIVE, HIGHLIGHT, OBJECTS, EDIT_LINE, EDIT_IMAGE };
int bpdf_page_op(const char *path, const char *password, int op, int index,
                 const char *output, const char *note, float x, float y, const void *stop) {
    fz_context *ctx=fz_new_context(NULL,NULL,32*1024*1024);
    if (!ctx) return -1;
    pdf_document *doc=NULL;
    pdf_page *page=NULL;
    pdf_annot *annot=NULL;
    fz_buffer *text=NULL;
    fz_stext_page *layout=NULL;
    fz_output *stream=NULL;
    fz_var(layout); fz_var(stream);
    int *order=NULL;fz_var(order);
    int result=-1;
    fz_var(doc); fz_var(page); fz_var(annot); fz_var(text); fz_var(result);
    fz_try(ctx) {
        doc=pdf_open_document(ctx,path);
        if (pdf_needs_password(ctx,doc) && !pdf_authenticate_password(ctx,doc,password))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"PASSWORD_REQUIRED");
        int count=pdf_count_pages(ctx,doc);
        if (count<1 || count>20000 || index<0 || index>=count)
            fz_throw(ctx,FZ_ERROR_LIMIT,"Bad page range");
        if(op==OBJECTS) {
            page=pdf_load_page(ctx,doc,index);
            page_objects(ctx,doc,page,output,-1,0,"",0);
            result=1;
        } else if(op==ARCHIVE) {
            archive_pdf(ctx,doc,count,output,stop); result=count;
        } else if(op==MARKS || op==STAMP || op==UNSTAMP) {
            int hits=0;
            if(op==MARKS){
                text=fz_new_buffer(ctx,512);
                stream=fz_new_output_with_buffer(ctx,text);
                fz_write_byte(ctx,stream,'[');
            }
            for(int i=0;i<count;++i){
                if(stop && bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
                page=pdf_load_page(ctx,doc,i);
                if(op==STAMP)stamp(ctx,page,note,x);
                else{
                    for(pdf_annot *a=pdf_first_annot(ctx,page),*next; a; a=next){
                        next=pdf_next_annot(ctx,a);
                        if(!marked(ctx,a))continue;
                        if(op==UNSTAMP){pdf_delete_annot(ctx,page,a);hits++;continue;}
                        if(++hits>20000)fz_throw(ctx,FZ_ERROR_LIMIT,"Too many marks");
                        fz_write_printf(ctx,stream,"%s%d",hits>1?",":"",i+1);
                    }
                }
                fz_drop_page(ctx,(fz_page*)page);page=NULL;
            }
            if(op==MARKS){
                fz_write_byte(ctx,stream,']');fz_close_output(ctx,stream);
                fz_save_buffer(ctx,text,output);result=1;
            }else{
                if(op==UNSTAMP && !hits)fz_throw(ctx,FZ_ERROR_ARGUMENT,"No separate watermark");
                pdf_write_options opts=pdf_default_write_options;
                opts.do_garbage=2;opts.do_compress=1;opts.do_encrypt=PDF_ENCRYPT_KEEP;
                pdf_save_document(ctx,doc,output,&opts);result=count;
            }
        } else if (op==COUNT) {
            result=count;
        } else if(op==GRAY || op==RASTER) {
            bitmap_pages(ctx,doc,output,op==GRAY);
            result=count;
        } else if(op==FIELDS) {
            page=pdf_load_page(ctx,doc,index);
            text=fz_new_buffer(ctx,128);
            stream=fz_new_output_with_buffer(ctx,text);
            fz_write_byte(ctx,stream,'[');
            int i=0,found=0;
            for(pdf_annot *w=pdf_first_widget(ctx,page);w;w=pdf_next_widget(ctx,w),++i) {
                if(i>=1024)fz_throw(ctx,FZ_ERROR_LIMIT,"Too many form fields");
                if(pdf_widget_type(ctx,w)!=PDF_WIDGET_TYPE_TEXT||pdf_widget_is_readonly(ctx,w))continue;
                const char *label=pdf_annot_field_label(ctx,w);
                const char *value=pdf_annot_field_value(ctx,w);
                fz_write_printf(ctx,stream,"%s{\"id\":%d,\"label\":%q,\"value\":%q}",found++?",":"",i,label?label:"",value?value:"");
                if(fz_buffer_storage(ctx,text,NULL)>262144)fz_throw(ctx,FZ_ERROR_LIMIT,"Form too large");
            }
            fz_write_byte(ctx,stream,']');
            fz_close_output(ctx,stream);
            fz_save_buffer(ctx,text,output);
            result=1;
        } else if(op==OCR_TEXT){
            recognize(ctx,doc,index,x,note,output,stop);result=1;
        } else if(op==OCR_PDF){
            searchable(ctx,doc,count,output,stop);result=count;
        } else if (op==LAYOUT) {
            fz_stext_options opts={0};
            opts.flags=FZ_STEXT_PRESERVE_IMAGES|FZ_STEXT_PRESERVE_SPANS;
            layout=fz_new_stext_page_from_page_number(ctx,(fz_document*)doc,index,&opts);
            if(x>0)layout_images(ctx,layout,output,stop);
            text=fz_new_buffer(ctx,4096);
            stream=fz_new_output_with_buffer(ctx,text);
            fz_write_printf(ctx,stream,"[%g,%g,",layout->mediabox.x1-layout->mediabox.x0,layout->mediabox.y1-layout->mediabox.y0);
            fz_print_stext_page_as_json(ctx,stream,layout,1);
            // MuPDF's compact JSON omits the colour of each text span.
            fz_write_string(ctx,stream,",[");
            int first=1;
            for(fz_stext_block *b=layout->first_block;b;b=b->next){
                if(b->type!=FZ_STEXT_BLOCK_TEXT)continue;
                for(fz_stext_line *l=b->u.t.first_line;l;l=l->next){
                    unsigned int rgb=l->first_char ? l->first_char->argb & 0xffffff : 0;
                    fz_write_printf(ctx,stream,"%s%u",first?"":",",rgb);
                    first=0;
                }
            }
            fz_write_byte(ctx,stream,']');
            fz_write_byte(ctx,stream,']');
            fz_close_output(ctx,stream);
            if (fz_buffer_storage(ctx,text,NULL)>4194304)
                fz_throw(ctx,FZ_ERROR_LIMIT,"Layout too large");
            fz_save_buffer(ctx,text,output);
            result=1;
        } else if (op==TEXT) {
            text=fz_new_buffer_from_page_number(ctx,(fz_document*)doc,index,NULL);
            if (fz_buffer_storage(ctx,text,NULL)>4*1024*1024)
                fz_throw(ctx,FZ_ERROR_LIMIT,"Page text too large");
            fz_save_buffer(ctx,text,output);
            result=1;
        } else {
            pdf_obj *obj=pdf_lookup_page_obj(ctx,doc,index);
            switch (op) {
            case RESIZE: fit_sheet(ctx,doc,obj,x,y);break;
            case REORDER: {
                if (!strcmp(note,"odd") || !strcmp(note,"even") || !strcmp(note,"duplex")) {
                    int n=0;
                    order=fz_malloc_array(ctx,count,int);
                    if (!strcmp(note,"duplex")) {
                        for (int i=0;i<count;i++) order[n++]=(i%2)?count-1-i/2:i/2;
                    } else {
                        for (int i=!strcmp(note,"even");i<count;i+=2) order[n++]=i;
                    }
                    if (!n) fz_throw(ctx,FZ_ERROR_ARGUMENT,"No matching pages");
                    pdf_rearrange_pages(ctx,doc,n,order,PDF_CLEAN_STRUCTURE_KEEP);
                    count=n;
                    break;
                }
                const char *start=note;
                order=fz_malloc_array(ctx,count,int);
                for(int i=0;i<count;i++){
                    char *end=NULL;
                    long num=strtol(start,&end,10);
                    if(num<1||num>count||start==end||(i==count-1?*end!=0:*end!=','))
                        fz_throw(ctx,FZ_ERROR_ARGUMENT,"Bad order");
                    order[i]=(int)num-1;
                    start=end+1;
                }
                pdf_rearrange_pages(ctx,doc,count,order,PDF_CLEAN_STRUCTURE_KEEP);break;
            }
            case REVERSE:
                order=fz_malloc_array(ctx,count,int);
                for(int i=0;i<count;i++)order[i]=count-i-1;
                pdf_rearrange_pages(ctx,doc,count,order,PDF_CLEAN_STRUCTURE_KEEP);
                break;
            case MERGE: append_pdf(ctx,doc,note);count=pdf_count_pages(ctx,doc);break;
            case WIDGET: {
                page=pdf_load_page(ctx,doc,index);
                pdf_annot *w=pdf_first_widget(ctx,page);
                for(int i=0;w && i<(int)x;i++)w=pdf_next_widget(ctx,w);
                if(!w||pdf_widget_type(ctx,w)!=PDF_WIDGET_TYPE_TEXT||pdf_widget_is_readonly(ctx,w)
                    ||!pdf_set_text_field_value(ctx,w,note))
                    fz_throw(ctx,FZ_ERROR_ARGUMENT,"Field not editable");
                pdf_update_annot(ctx,w);
                break;
            }
            case CROP: {
                page=pdf_load_page(ctx,doc,index);
                fz_rect b=fz_bound_page(ctx,(fz_page*)page);
                if(b.x1-b.x0<=2*x+1 || b.y1-b.y0<=2*x+1)fz_throw(ctx,FZ_ERROR_LIMIT,"Page too small");
                pdf_set_page_box(ctx,page,FZ_CROP_BOX,fz_make_rect(b.x0+x,b.y0+x,b.x1-x,b.y1-x));
                break;
            }
            case ROTATE: {
                int a=pdf_to_int(ctx,pdf_dict_get_inheritable(ctx,obj,PDF_NAME(Rotate)))%360;
                pdf_dict_put_int(ctx,obj,PDF_NAME(Rotate),(a+360+(int)x)%360);
                break;
            }
            case EXTRACT: pdf_rearrange_pages(ctx,doc,1,&index,PDF_CLEAN_STRUCTURE_KEEP); break;
            case FLATTEN: pdf_bake_document(ctx,doc,1,1); break;
            case EDIT_LINE: case EDIT_IMAGE:
                page=pdf_load_page(ctx,doc,index);
                page_objects(ctx,doc,page,output,(int)x,op==EDIT_IMAGE,note,y);
                break;
            case HIGHLIGHT: {
                page=pdf_load_page(ctx,doc,index);
                fz_quad hits[257];
                int n=fz_search_page(ctx,(fz_page*)page,note,NULL,hits,257);
                if(n>256)fz_throw(ctx,FZ_ERROR_LIMIT,"Too many highlights");
                if(n<1)fz_throw(ctx,FZ_ERROR_ARGUMENT,"NO_MATCH");
                // Don't darken an existing mark when a search is repeated.
                // Bound total comparisons even for a document full of annotations.
                int budget=32768;
                for(pdf_annot *a=pdf_first_annot(ctx,page);a;a=pdf_next_annot(ctx,a)){
                    if(--budget<0)fz_throw(ctx,FZ_ERROR_LIMIT,"Annotation limit");
                    if(pdf_annot_type(ctx,a)!=PDF_ANNOT_HIGHLIGHT)continue;
                    int len=pdf_annot_quad_point_count(ctx,a);
                    if(len>budget)fz_throw(ctx,FZ_ERROR_LIMIT,"Annotation limit");
                    budget-=len;
                    for(int j=0;j<len&&n;j++){
                        fz_rect existing=fz_rect_from_quad(pdf_annot_quad_point(ctx,a,j));
                        int keep=0;
                        for(int i=0;i<n;i++){
                            fz_rect box=fz_rect_from_quad(hits[i]);
                            fz_rect overlap=fz_intersect_rect(existing,box);
                            if(fz_is_empty_rect(overlap))hits[keep++]=hits[i];
                        }
                        n=keep;
                    }
                }
                if(n==0)fz_throw(ctx,FZ_ERROR_ARGUMENT,"ALREADY_MARKED");
                annot=pdf_create_annot(ctx,page,PDF_ANNOT_HIGHLIGHT);
                float color[3]={1.0f,0.83f,0.2f};
                pdf_set_annot_color(ctx,annot,3,color);
                pdf_set_annot_opacity(ctx,annot,0.55f);
                pdf_set_annot_quad_points(ctx,annot,n,hits);
                pdf_update_annot(ctx,annot);
                break;
            }
            case NOTE: {
                page=pdf_load_page(ctx,doc,index);
                fz_rect bounds=fz_bound_page(ctx,(fz_page*)page);
                if(!isfinite(x)||!isfinite(y)||x<bounds.x0||y<bounds.y0||x>=bounds.x1||y>=bounds.y1)
                    fz_throw(ctx,FZ_ERROR_ARGUMENT,"Note outside page");
                annot=pdf_create_annot(ctx,page,PDF_ANNOT_TEXT);
                pdf_set_annot_rect(ctx,annot,fz_make_rect(x,y,x+18,y+18));
                pdf_set_annot_contents(ctx,annot,note);
                pdf_update_annot(ctx,annot);
                break;
            }
            case DELETE_PAGE:
                if(count<2)fz_throw(ctx,FZ_ERROR_ARGUMENT,"Last page");
                pdf_delete_page(ctx,doc,index);
                break;
            case UNLOCK: case REPAIR: case COMPRESS: case PROTECT: break;
            default: fz_throw(ctx,FZ_ERROR_ARGUMENT,"Unknown operation");
            }
            pdf_write_options opts=pdf_default_write_options;
            opts.do_garbage=2;
            opts.do_compress=1;
            opts.do_encrypt=op==UNLOCK ? PDF_ENCRYPT_NONE : PDF_ENCRYPT_KEEP;
            if(op==COMPRESS) {
                compact_images(ctx,doc,(int)x);
                opts.do_garbage=3;
                opts.do_compress_images=opts.do_compress_fonts=1;
                opts.do_use_objstms=1;
            }
            if(op==PROTECT) {
                if(strlen(note)<1 || strlen(note)>=sizeof(opts.upwd_utf8) || strlen(note)>=sizeof(opts.opwd_utf8))
                    fz_throw(ctx,FZ_ERROR_ARGUMENT,"Invalid password");
                opts.do_encrypt=PDF_ENCRYPT_AES_256;
                strcpy(opts.upwd_utf8,note); strcpy(opts.opwd_utf8,note);
            }
            pdf_save_document(ctx,doc,output,&opts);
            result=op==EXTRACT ? 1 : count-(op==DELETE_PAGE);
        }
    }
    fz_always(ctx) {
        fz_free(ctx,order);
        fz_drop_output(ctx,stream);
        fz_drop_stext_page(ctx,layout);
        fz_drop_buffer(ctx,text);
        pdf_drop_annot(ctx,annot);
        fz_drop_page(ctx,(fz_page*)page);
        pdf_drop_document(ctx,doc);
    }
    fz_catch(ctx) { const char *why=fz_caught_message(ctx);
        result=!strcmp(why,"OBJECT_LIMIT")?-5:!strcmp(why,"OBJECT_AMBIGUOUS")?-6:!strcmp(why,"PASSWORD_REQUIRED")?-2:!strcmp(why,"NO_MATCH")?-3:!strcmp(why,"ALREADY_MARKED")?-4:-1; fz_ignore_error(ctx); }
    fz_drop_context(ctx);
    return result;
}

// For HN the shared Rust parser supplies verified JPEGs and orientation.
// For reflowable documents a private copy prevents resolving user-directory paths.
extern int bpdf_interrupted(const void *);
int bpdf_convert(const char *const *inputs, const unsigned char *flip, int n,
                 const char *output, int reflow, const void *stop) {
    fz_context *ctx=fz_new_context(NULL,NULL,32*1024*1024);
    if(!ctx)return -1;
    fz_document_writer *writer=NULL;
    fz_image *im=NULL;
    fz_document *doc=NULL;
    fz_page *page=NULL;
    int result=-1;
    fz_var(writer);fz_var(im);fz_var(doc);fz_var(result);fz_var(page);
    fz_try(ctx){
        if (n<1 || n>20000)fz_throw(ctx,FZ_ERROR_LIMIT,"Page limit");
        fz_register_document_handlers(ctx);
        writer=fz_new_pdf_writer(ctx,output,"compress,compress-images,compress-fonts");
        if(reflow){
            int total=0;
            for(int part=0; part<n; ++part) {
                if(bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
                doc=fz_open_document(ctx,inputs[part]);
                fz_layout_document(ctx,doc,595,842,12);
                int pages=fz_count_pages(ctx,doc);
                if(pages<1||pages>2000-total)fz_throw(ctx,FZ_ERROR_LIMIT,"Document limit");
                for(int i=0;i<pages;i++){
                    if(bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
                    page=fz_load_page(ctx,doc,i);
                    fz_rect box=fz_bound_page(ctx,page);
                    fz_device *dev=fz_begin_page(ctx,writer,box);
                    fz_run_page(ctx,page,dev,fz_identity,NULL);
                    fz_end_page(ctx,writer);
                    fz_drop_page(ctx,page);page=NULL;
                }
                total+=pages;
                fz_drop_document(ctx,doc);doc=NULL;
            }
            result=total;
        }else{
            for(int i=0;i<n;i++) {
                if(bpdf_interrupted(stop))fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
                im=fz_new_image_from_file(ctx,inputs[i]);
                if(im->w<1||im->h<1||(double)im->w*im->h>24000000)
                    fz_throw(ctx,FZ_ERROR_LIMIT,"Image limit");
                float scale=fminf(1,1440.f/fmaxf(im->w,im->h));
                float w=im->w*scale,h=im->h*scale;
                fz_device *dev=fz_begin_page(ctx,writer,fz_make_rect(0,0,w,h));
                fz_matrix transform=fz_make_matrix(w,0,0,flip[i]?-h:h,0,flip[i]?h:0);
                fz_fill_image(ctx,dev,im,transform,1,fz_default_color_params);
                fz_end_page(ctx,writer);
                fz_drop_image(ctx,im);im=NULL;
            }
            result=n;
        }
        fz_close_document_writer(ctx,writer);
    }
    fz_always(ctx){
        fz_drop_page(ctx,page);fz_drop_document(ctx,doc);
        fz_drop_image(ctx,im);fz_drop_document_writer(ctx,writer);
    }
    fz_catch(ctx){fz_ignore_error(ctx);result=-1;}
    fz_drop_context(ctx);
    return result;
}

// Single open per search. The callback consumes one bounded UTF-8 view before
// we release the MuPDF buffer. No cross-language unwinding or temporary files.
int bpdf_scan_text(const char *path, const char *password, int start, int direction, int limit,
                   const void *stop, void *data, int (*visit)(void*,int,const unsigned char*,size_t)) {
    fz_context *ctx=fz_new_context(NULL,NULL,32*1024*1024);
    if (!ctx) return -1;
    pdf_document *doc=NULL;
    fz_buffer *buf=NULL;
    int result=-1;
    fz_var(result); fz_var(doc); fz_var(buf);
    fz_try(ctx) {
        doc=pdf_open_document(ctx,path);
        if(pdf_needs_password(ctx,doc) && !pdf_authenticate_password(ctx,doc,password))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"Password required");
        int count=pdf_count_pages(ctx,doc);
        if(count<1 || count>20000 || start<0 || start>=count || limit<1 || limit>count ||
           (direction!=1 && direction!=-1)) fz_throw(ctx,FZ_ERROR_ARGUMENT,"Invalid search");
        for(int i=0;i<limit;i++) {
            if(bpdf_interrupted(stop)) break;
            int index=(start+count+direction*i)%count;
            buf=fz_new_buffer_from_page_number(ctx,(fz_document*)doc,index,NULL);
            unsigned char *bytes=NULL;
            size_t len=fz_buffer_storage(ctx,buf,&bytes);
            if(len>4*1024*1024) fz_throw(ctx,FZ_ERROR_LIMIT,"Page text too large");
            int action=visit(data,index,bytes,len);
            fz_drop_buffer(ctx,buf);buf=NULL;
            if(action<0) fz_throw(ctx,FZ_ERROR_ARGUMENT,"Invalid text");
            if(action>0) break;
        }
        result=0;
    }
    fz_always(ctx) {
        fz_drop_buffer(ctx,buf);
        pdf_drop_document(ctx,doc);
    }
    fz_catch(ctx) {fz_ignore_error(ctx);result=-1;}
    fz_drop_context(ctx);
    return result;
}
