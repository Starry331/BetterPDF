// SPDX-License-Identifier: AGPL-3.0-only
// Build a fresh page tree from rendered graphics operators. Source actions,
// attachments, form dictionaries and document metadata do not cross over.
static void archive_page(fz_context *ctx, pdf_document *source, pdf_document *dest, int index) {
    fz_page *page = NULL;
    pdf_obj *resources = NULL, *object = NULL;
    fz_buffer *contents = NULL;
    fz_device *dev = NULL;
    fz_var(page); fz_var(resources); fz_var(object); fz_var(contents); fz_var(dev);
    fz_try(ctx) {
        page = fz_load_page(ctx, (fz_document *)source, index);
        fz_rect b = fz_bound_page(ctx, page);
        float w = b.x1 - b.x0, h = b.y1 - b.y0;
        if (!(w >= 3 && w <= 14400 && h >= 3 && h <= 14400))
            fz_throw(ctx, FZ_ERROR_LIMIT, "Invalid archival page");
        fz_rect box = fz_make_rect(0,0,w,h);
        dev = pdf_page_write(ctx, dest, box, &resources, &contents);
        fz_run_page(ctx, page, dev, fz_translate(-b.x0,-b.y0), NULL);
        fz_close_device(ctx, dev);
        object = pdf_add_page(ctx, dest, box, 0, resources, contents);
        pdf_insert_page(ctx, dest, -1, object);
    }
    fz_always(ctx) {
        fz_drop_device(ctx,dev); fz_drop_page(ctx,page);
        pdf_drop_obj(ctx,resources); pdf_drop_obj(ctx,object); fz_drop_buffer(ctx,contents);
    }
    fz_catch(ctx) fz_rethrow(ctx);
}

static void archive_pdf(fz_context *ctx, pdf_document *source, int count, const char *output, const void *stop) {
    static const char xmp[] =
        "<?xpacket begin='\xEF\xBB\xBF' id='W5M0MpCehiHzreSzNTczkc9d'?>\n"
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>"
        "<rdf:Description rdf:about='' xmlns:pdfaid='http://www.aiim.org/pdfa/ns/id/' "
        "pdfaid:part='2' pdfaid:conformance='B'/></rdf:RDF></x:xmpmeta>\n<?xpacket end='w'?>";
    pdf_document *dest = pdf_create_document(ctx);
    fz_buffer *metadata = NULL;
    pdf_obj *dict = NULL;
    fz_var(metadata); fz_var(dict);
    fz_try(ctx) {
        if (count > 2000) fz_throw(ctx,FZ_ERROR_LIMIT,"Too many archival pages");
        for(int i=0; i<count; ++i) {
            if(stop && bpdf_interrupted(stop)) fz_throw(ctx,FZ_ERROR_ABORT,"Cancelled");
            archive_page(ctx,source,dest,i);
        }
        pdf_obj *trailer = pdf_trailer(ctx,dest);
        pdf_obj *root = pdf_dict_get(ctx,trailer,PDF_NAME(Root));
        unsigned char nonce[16];
        fz_memrnd(ctx,nonce,16);
        pdf_obj *ids = pdf_dict_put_array(ctx,trailer,PDF_NAME(ID),2);
        pdf_array_push_string(ctx,ids,(const char*)nonce,16);
        pdf_array_push_string(ctx,ids,(const char*)nonce,16);
        metadata = fz_new_buffer_from_shared_data(ctx,(const unsigned char*)xmp,sizeof(xmp)-1);
        dict = pdf_new_dict(ctx,dest,2);
        pdf_dict_put_name(ctx,dict,PDF_NAME(Type),"Metadata");
        pdf_dict_put_name(ctx,dict,PDF_NAME(Subtype),"XML");
        pdf_dict_put_drop(ctx,root,PDF_NAME(Metadata),pdf_add_stream(ctx,dest,metadata,dict,0));
        pdf_drop_obj(ctx,dict); dict=NULL;
        pdf_obj *intents = pdf_dict_put_array(ctx,root,PDF_NAME(OutputIntents),1);
        pdf_obj *intent = pdf_array_push_dict(ctx,intents,4);
        pdf_dict_put_name(ctx,intent,PDF_NAME(Type),"OutputIntent");
        pdf_dict_put_name(ctx,intent,PDF_NAME(S),"GTS_PDFA1");
        pdf_dict_puts_drop(ctx,intent,"OutputConditionIdentifier",pdf_new_text_string(ctx,"sRGB"));
        dict = pdf_new_dict(ctx,dest,1);
        pdf_dict_put_int(ctx,dict,PDF_NAME(N),3);
        fz_buffer *icc = fz_device_rgb(ctx)->u.icc.buffer;
        if(!icc) fz_throw(ctx,FZ_ERROR_UNSUPPORTED,"No RGB profile");
        pdf_dict_puts_drop(ctx,intent,"DestOutputProfile",pdf_add_stream(ctx,dest,icc,dict,0));
        pdf_write_options opts = pdf_default_write_options;
        opts.do_garbage=2; opts.do_compress=1; opts.do_compress_fonts=1;
        opts.do_compress_images=1; opts.do_encrypt=PDF_ENCRYPT_NONE;
        pdf_save_document(ctx,dest,output,&opts);
    }
    fz_always(ctx) {
        pdf_drop_obj(ctx,dict); fz_drop_buffer(ctx,metadata); pdf_drop_document(ctx,dest);
    }
    fz_catch(ctx) fz_rethrow(ctx);
}
