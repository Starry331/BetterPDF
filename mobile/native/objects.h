// SPDX-License-Identifier: AGPL-3.0-only
// Only page contents are editable. Widgets and annotation appearances stay separate.
typedef struct {
    fz_matrix page_ctm;
    fz_stext_line *line;
    fz_stext_block *image;
    int removed, expected, budget;
} edit_target;

static int drop_glyph(fz_context *ctx, void *arg, int *ucs, int len, fz_matrix trm, fz_matrix ctm,
                      fz_rect bbox, int tr, float ca, float CA) {
    (void)bbox;
    (void)ca;
    (void)CA;
    edit_target *t = arg;
    fz_matrix m = fz_concat(fz_concat(trm, ctm), t->page_ctm);
    if (!len || tr == 3 || fabsf(m.f - t->line->first_char->origin.y) > 0.5f)
        return 0;
    for (fz_stext_char *c = t->line->first_char; c; c = c->next) {
        if (--t->budget < 0)
            fz_throw(ctx, FZ_ERROR_LIMIT, "Complex line");
        if (c->c == ucs[0] && fabsf(m.e - c->origin.x) < 0.15f && fabsf(m.f - c->origin.y) < 0.15f) {
            if (c->c != 32)
                t->removed++;
            return 1;
        }
    }
    return 0;
}
static fz_image *drop_picture(fz_context *ctx, void *arg, fz_matrix ctm, const char *name, fz_image *image,
                              fz_rect clip) {
    (void)ctx;
    (void)name;
    (void)clip;
    edit_target *t = arg;
    fz_rect a = fz_transform_rect(fz_unit_rect, fz_concat(ctm, t->page_ctm)), b = t->image->bbox;
    if (fabsf(a.x0 - b.x0) < .1f && fabsf(a.x1 - b.x1) < .1f && fabsf(a.y0 - b.y0) < .1f &&
        fabsf(a.y1 - b.y1) < .1f) {
        t->removed++;
        return NULL;
    }
    return image;
}

// Keep fonts and image names local to the new form. Never mutate an inherited resource.
static void draw_replacement(fz_context *ctx, pdf_document *doc, pdf_page *page, edit_target *t,
                             const char *input, float size) {
    fz_device *dev = NULL;
    fz_text *text = NULL;
    fz_font *font = NULL;
    fz_image *im = NULL;
    pdf_obj *res = NULL, *form = NULL, *array = NULL;
    fz_buffer *content = NULL, *call = NULL;
    fz_var(dev);
    fz_var(text);
    fz_var(font);
    fz_var(im);
    fz_var(res);
    fz_var(form);
    fz_var(array);
    fz_var(content);
    fz_var(call);
    fz_try(ctx) {
        fz_rect bounds = fz_bound_page(ctx, (fz_page *)page);
        fz_matrix inv = fz_invert_matrix(t->page_ctm);
        res = pdf_new_dict(ctx, doc, 2);
        content = fz_new_buffer(ctx, 256);
        dev = pdf_new_pdf_device(ctx, doc, inv, res, content);
        if (t->line) {
            fz_stext_char *c = t->line->first_char;
            float pt = size > 0 ? size : c->size;
            if (!isfinite(pt) || pt < 2 || pt > 256)
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_LIMIT");
            float color[3] = {((c->argb >> 16) & 255) / 255.f, ((c->argb >> 8) & 255) / 255.f,
                              (c->argb & 255) / 255.f};
            font = fz_new_base14_font(ctx, fz_font_is_bold(ctx, c->font) ? "Helvetica-Bold" : "Helvetica");
            text = fz_new_text(ctx);
            fz_matrix m = fz_make_matrix(pt, 0, 0, -pt, c->origin.x, c->origin.y);
            fz_matrix end =
                fz_show_string(ctx, text, font, m, input, 0, 0, FZ_BIDI_NEUTRAL, FZ_LANG_zh_Hans);
            if (end.e > bounds.x1 + 1 || c->origin.y - pt < bounds.y0 - 1)
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_LIMIT");
            fz_fill_text(ctx, dev, text, fz_identity, fz_device_rgb(ctx), color, 1,
                         fz_default_color_params);
        } else {
            float x, y, scale;
            int used = 0;
            if (sscanf(input, "%f,%f,%f;%n", &x, &y, &scale, &used) != 3 || !used || !isfinite(x) ||
                !isfinite(y) || !isfinite(scale) || scale < 0.05f || scale > 5)
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_LIMIT");
            fz_matrix m = t->image->u.i.transform;
            m.a *= scale;
            m.b *= scale;
            m.c *= scale;
            m.d *= scale;
            m.e += x;
            m.f += y;
            if (!fz_contains_rect(fz_expand_rect(bounds, 1), fz_transform_rect(fz_unit_rect, m)))
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_LIMIT");
            im = input[used] ? fz_new_image_from_file(ctx, input + used)
                             : fz_keep_image(ctx, t->image->u.i.image);
            if ((int64_t)im->w * im->h > 24000000)
                fz_throw(ctx, FZ_ERROR_LIMIT, "OBJECT_LIMIT");
            fz_fill_image(ctx, dev, im, m, 1, fz_default_color_params);
        }
        fz_close_device(ctx, dev);
        form = pdf_new_xobject(ctx, doc, fz_transform_rect(bounds, inv), fz_identity, res, content);
        pdf_obj *resources = pdf_page_resources(ctx, page);
        pdf_obj *objects = pdf_dict_get(ctx, resources, PDF_NAME(XObject));
        if (!objects)
            objects = pdf_dict_put_dict(ctx, resources, PDF_NAME(XObject), 1);
        char name[32];
        for (int n = 1;; n++) {
            if (n > 4096)
                fz_throw(ctx, FZ_ERROR_LIMIT, "Too many objects");
            fz_snprintf(name, sizeof(name), "BPDFEdit%d", n);
            if (!pdf_dict_gets(ctx, objects, name))
                break;
        }
        pdf_dict_puts(ctx, objects, name, form);
        call = fz_new_buffer(ctx, 64);
        fz_append_printf(ctx, call, "\nq /%s Do Q\n", name);
        array = pdf_new_array(ctx, doc, 2);
        pdf_array_push(ctx, array, pdf_page_contents(ctx, page));
        pdf_array_push_drop(ctx, array, pdf_add_stream(ctx, doc, call, NULL, 0));
        pdf_dict_put(ctx, page->obj, PDF_NAME(Contents), array);
    }
    fz_always(ctx) {
        fz_drop_device(ctx, dev);
        fz_drop_font(ctx, font);
        fz_drop_text(ctx, text);
        fz_drop_image(ctx, im);
        pdf_drop_obj(ctx, array);
        pdf_drop_obj(ctx, form);
        pdf_drop_obj(ctx, res);
        fz_drop_buffer(ctx, content);
        fz_drop_buffer(ctx, call);
    }
    fz_catch(ctx) { fz_rethrow(ctx); }
}

// Fixed-point coordinates (one million units per axis) in the same rotated, cropped space as the rendered bitmap.
static void append_hit_box(fz_context *ctx, fz_buffer *list, fz_rect page, fz_rect rect) {
    float w = page.x1 - page.x0, h = page.y1 - page.y0;
    rect = fz_intersect_rect(page, rect);
    if (w > 0 && h > 0 && isfinite(w) && isfinite(h) && fz_is_valid_rect(rect) && !fz_is_empty_rect(rect) && !fz_is_infinite_rect(page))
        fz_append_printf(ctx, list, ",\"box\":[%d,%d,%d,%d]",
                         (int)roundf((rect.x0 - page.x0) / w * 1000000),
                         (int)roundf((rect.y0 - page.y0) / h * 1000000),
                         (int)roundf((rect.x1 - page.x0) / w * 1000000),
                         (int)roundf((rect.y1 - page.y0) / h * 1000000));
    fz_append_byte(ctx, list, '}');
}

static void page_objects(fz_context *ctx, pdf_document *doc, pdf_page *page, const char *output,
                         int selected, int image, const char *input, float size) {
    fz_device *dev = NULL;
    fz_stext_page *layout = NULL;
    fz_buffer *list = NULL, *line = NULL;
    fz_var(dev);
    fz_var(layout);
    fz_var(list);
    fz_var(line);
    fz_try(ctx) {
        fz_stext_options options = {0};
        options.flags = FZ_STEXT_PRESERVE_IMAGES;
        fz_rect visible = fz_bound_page(ctx, (fz_page *)page);
        layout = fz_new_stext_page(ctx, visible);
        dev = fz_new_stext_device(ctx, layout, &options);
        fz_run_page_contents(ctx, (fz_page *)page, dev, fz_identity, NULL);
        fz_close_device(ctx, dev);
        edit_target target = {0};
        target.budget = 4000000;
        int i = 0;
        list = fz_new_buffer(ctx, 256);
        fz_append_byte(ctx, list, '[');
        line = fz_new_buffer(ctx, 128);
        for (fz_stext_block *b = layout->first_block; b; b = b->next) {
            if (i >= 2048)
                fz_throw(ctx, FZ_ERROR_LIMIT, "Complex page");
            if (b->type == FZ_STEXT_BLOCK_IMAGE) {
                if (i == selected && image) {
                    target.image = b;
                    target.expected = 1;
                }
                fz_append_printf(ctx, list,
                                 "%s{\"id\":%d,\"kind\":\"image\",\"width\":%d,\"height\":%d,\"y\":%d",
                                 i ? "," : "", i, b->u.i.image->w, b->u.i.image->h, (int)b->bbox.y0);
                append_hit_box(ctx, list, visible, b->bbox);
                i++;
            }
            if (b->type != FZ_STEXT_BLOCK_TEXT)
                continue;
            for (fz_stext_line *l = b->u.t.first_line; l; l = l->next) {
                if (!l->first_char || l->dir.x < .999f || fabsf(l->dir.y) > .001f)
                    continue;
                fz_clear_buffer(ctx, line);
                int expected = 0;
                for (fz_stext_char *c = l->first_char; c; c = c->next) {
                    if (c->c != 32)
                        expected++;
                    fz_append_rune(ctx, line, c->c);
                    if (fz_buffer_storage(ctx, line, NULL) > 8192)
                        fz_throw(ctx, FZ_ERROR_LIMIT, "Complex line");
                }
                if (!expected)
                    continue;
                if (i == selected && !image) {
                    target.line = l;
                    target.expected = expected;
                }
                fz_append_printf(ctx, list, "%s{\"id\":%d,\"kind\":\"text\",\"size\":%g,\"text\":%q",
                                 i ? "," : "", i, l->first_char->size, fz_string_from_buffer(ctx, line));
                append_hit_box(ctx, list, visible, l->bbox);
                i++;
                if (i > 2048 || fz_buffer_storage(ctx, list, NULL) > 1048576)
                    fz_throw(ctx, FZ_ERROR_LIMIT, "Complex page");
            }
        }
        fz_append_byte(ctx, list, ']');
        if (selected < 0)
            fz_save_buffer(ctx, list, output);
        else {
            if (!target.line && !target.image)
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_AMBIGUOUS");
            pdf_page_transform(ctx, page, NULL, &target.page_ctm);
            pdf_sanitize_filter_options sanitize = {0};
            sanitize.opaque = &target;
            if (image)
                sanitize.image_filter = drop_picture;
            else
                sanitize.text_filter = drop_glyph;
            pdf_filter_factory filters[2] = {{pdf_new_sanitize_filter, &sanitize}, {0}};
            pdf_filter_options opts = {0};
            opts.instance_forms = 1;
            opts.filters = filters;
            pdf_filter_page_contents(ctx, doc, page, &opts);
            if (target.removed != target.expected)
                fz_throw(ctx, FZ_ERROR_ARGUMENT, "OBJECT_AMBIGUOUS");
            if (input[0])
                draw_replacement(ctx, doc, page, &target, input, size);
        }
    }
    fz_always(ctx) {
        fz_drop_device(ctx, dev);
        fz_drop_stext_page(ctx, layout);
        fz_drop_buffer(ctx, list);
        fz_drop_buffer(ctx, line);
    }
    fz_catch(ctx) { fz_rethrow(ctx); }
}
