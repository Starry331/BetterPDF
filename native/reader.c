/* SPDX-License-Identifier: AGPL-3.0-only
 * Small process-isolated C ABI around MuPDF rendering. No document JS is enabled.
 */
#include <mupdf/fitz.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#ifdef _WIN32
#include <windows.h>
#endif
static void save_print_pixels(fz_context *ctx,fz_pixmap *pix,const char *path){
 int w=fz_pixmap_width(ctx,pix),h=fz_pixmap_height(ctx,pix),stride=fz_pixmap_stride(ctx,pix);
 if(w<=0||h<=0||(double)w*h>40000000)fz_throw(ctx,FZ_ERROR_LIMIT,"Print page exceeds pixel budget");
 unsigned char header[12]={'B','P','D','1'};
 for(int i=0;i<4;i++){header[4+i]=(unsigned)w>>(8*i);header[8+i]=(unsigned)h>>(8*i);}
 fz_output *out=NULL;unsigned char *row=NULL;fz_var(out);fz_var(row);
 fz_try(ctx){
  size_t length=((size_t)w*3+3)&~(size_t)3;row=fz_calloc(ctx,1,length);out=fz_new_output_with_path(ctx,path,0);
  fz_write_data(ctx,out,header,sizeof(header));unsigned char *samples=fz_pixmap_samples(ctx,pix);
  for(int y=0;y<h;y++){for(int x=0;x<w;x++){unsigned char *a=samples+(size_t)y*stride+x*3;row[x*3]=a[2];row[x*3+1]=a[1];row[x*3+2]=a[0];}fz_write_data(ctx,out,row,length);}
  fz_close_output(ctx,out);
 }fz_always(ctx){fz_drop_output(ctx,out);fz_free(ctx,row);}fz_catch(ctx){fz_rethrow(ctx);}
}
int bpdf_render(const char *input,const char *password,int index,float scale,const char *output,char *error,size_t error_len){
 fz_context *ctx=fz_new_context(NULL,NULL,64*1024*1024);
 if(!ctx){snprintf(error,error_len,"Cannot allocate PDF context");return 1;}
 fz_document *doc=NULL;fz_page *page=NULL;fz_pixmap *pix=NULL;int result=0;
 fz_var(doc);fz_var(page);fz_var(pix);fz_var(result);
 fz_try(ctx){
  fz_register_document_handlers(ctx);doc=fz_open_document(ctx,input);
  if(fz_needs_password(ctx,doc)&&!fz_authenticate_password(ctx,doc,password))fz_throw(ctx,FZ_ERROR_ARGUMENT,"PASSWORD_REQUIRED");
  if(index<0||index>=fz_count_pages(ctx,doc)||!isfinite(scale)||scale<.1||scale>4)fz_throw(ctx,FZ_ERROR_ARGUMENT,"Invalid page or scale");
  page=fz_load_page(ctx,doc,index);fz_rect b=fz_bound_page(ctx,page);double pixels=(b.x1-b.x0)*(b.y1-b.y0)*scale*scale;
  int print_pixels=strlen(output)>4&&!strcmp(output+strlen(output)-4,".bpd");
  if(print_pixels&&isfinite(pixels)&&pixels>39000000){scale*=sqrt(39000000/pixels);pixels=(b.x1-b.x0)*(b.y1-b.y0)*scale*scale;}
  #ifdef BPDF_LIBRARY
  if(pixels>8000000 || (b.x1-b.x0)*scale>8192 || (b.y1-b.y0)*scale>8192) fz_throw(ctx,FZ_ERROR_LIMIT,"Mobile page limit");
  #endif
  if(!isfinite(pixels)||pixels<=0||pixels>40000000)fz_throw(ctx,FZ_ERROR_LIMIT,"Page exceeds render memory limit; reduce zoom");
  pix=fz_new_pixmap_from_page(ctx,page,fz_scale(scale,scale),fz_device_rgb(ctx),0);if(print_pixels)save_print_pixels(ctx,pix,output);else fz_save_pixmap_as_png(ctx,pix,output);
 }
 fz_always(ctx){fz_drop_pixmap(ctx,pix);fz_drop_page(ctx,page);fz_drop_document(ctx,doc);}
 fz_catch(ctx){snprintf(error,error_len,"%s",fz_caught_message(ctx));fz_ignore_error(ctx);result=1;}
 fz_drop_context(ctx);return result;
}
#ifndef BPDF_LIBRARY
static int run(int argc,char **argv){
 if(argc!=6){fprintf(stderr,"Expected input, password-file, page, scale, output\n");return 2;}
 char password[4096]={0},error[512]={0};FILE *f;
#ifdef _WIN32
 f=fz_fopen_utf8(argv[2],"rb");
#else
 f=fopen(argv[2],"rb");
#endif
 if(!f)return 2;size_t n=fread(password,1,sizeof(password)-1,f);fclose(f);password[n]=0;
 int code=bpdf_render(argv[1],password,atoi(argv[3]),strtof(argv[4],NULL),argv[5],error,sizeof(error));memset(password,0,sizeof(password));if(code)fprintf(stderr,"%s\n",error);return code;
}

#ifdef _WIN32
int wmain(int argc, wchar_t **wide) {
 char **argv=calloc((size_t)argc+1,sizeof(char *));
 if(!argv)return 2;
 for(int i=0;i<argc;i++){
  int size=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,wide[i],-1,NULL,0,NULL,NULL);
  if(!size){for(int j=0;j<i;j++)free(argv[j]);free(argv);return 2;}
  argv[i]=malloc((size_t)size);
  if(!argv[i]){for(int j=0;j<i;j++)free(argv[j]);free(argv);return 2;}
  WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,wide[i],-1,argv[i],size,NULL,NULL);
 }
 int result=run(argc,argv);
 for(int i=0;i<argc;i++)free(argv[i]);free(argv);return result;
}
#else
int main(int argc,char **argv){return run(argc,argv);}
#endif
#endif /* BPDF_LIBRARY */
