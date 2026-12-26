// SPDX-License-Identifier: AGPL-3.0-only
// Each independent scan has a private context and reads a bounded stride. The callback consumes one bounded UTF-8 view before
// we release the MuPDF buffer. No cross-language unwinding or temporary files.
int bpdf_scan_text(const char *path, const char *password, int start, int direction, int limit,
                   const void *stop, void *data, int (*visit)(void*,int,const unsigned char*,size_t)) {
    fz_context *ctx=fz_new_context(NULL,NULL,8*1024*1024);
    if (!ctx) return -1;
    pdf_document *doc=NULL;
    fz_buffer *buf=NULL;
    int result=-1;
    fz_var(result); fz_var(doc); fz_var(buf);
    fz_try(ctx) {
        // This context produces only UTF-8. Building ICC transforms for
        // text paint colors adds latency and has no effect on search results.
        fz_disable_icc(ctx);
        doc=pdf_open_document(ctx,path);
        if(pdf_needs_password(ctx,doc) && !pdf_authenticate_password(ctx,doc,password))
            fz_throw(ctx,FZ_ERROR_ARGUMENT,"Password required");
        int count=pdf_count_pages(ctx,doc);
        if(count<1 || count>20000 || start<0 || start>=count || limit<1 || limit>count ||
           (direction==0 || direction < -4 || direction > 4 || (limit-1)*abs(direction)>=count)) fz_throw(ctx,FZ_ERROR_ARGUMENT,"Invalid search");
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
