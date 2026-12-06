/* SPDX-License-Identifier: AGPL-3.0-only
 * Trusted Windows print broker. No PDF parser, document password or MuPDF.
 * Receives one bounded top-down BGR bitmap at a time from an isolated renderer.
 */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commdlg.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <wchar.h>
static wchar_t cancel_path[32768];
static BOOL cancelled(void){return GetFileAttributesW(cancel_path)!=INVALID_FILE_ATTRIBUTES;}
static BOOL CALLBACK keep_printing(HDC dc,int code){(void)dc;(void)code;return !cancelled();}
static int join(wchar_t *out,const wchar_t *dir,const wchar_t *name){return swprintf(out,32768,L"%ls\\%ls",dir,name)>0;}
static uint32_t le32(const unsigned char *p){return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;}
int wmain(int argc,wchar_t **argv){
 SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
 if(argc!=3)return 2;
 wchar_t *end=NULL;long count=wcstol(argv[2],&end,10);
 if(!end||*end||count<1||count>20000||wcslen(argv[1])>32000)return 2;
 wchar_t request[32768],pending[32768],pixels[32768];
 if(!join(cancel_path,argv[1],L"cancel")||!join(request,argv[1],L"request")||!join(pending,argv[1],L"request.pending")||!join(pixels,argv[1],L"page.bpd"))return 2;
 PRINTDLGW dialog={0};dialog.lStructSize=sizeof(dialog);dialog.Flags=PD_RETURNDC|PD_USEDEVMODECOPIESANDCOLLATE|PD_NOSELECTION;
 dialog.hwndOwner=GetForegroundWindow();dialog.nCopies=1;dialog.nMinPage=dialog.nFromPage=1;dialog.nMaxPage=dialog.nToPage=(WORD)count;
 int result=0,started=0;unsigned char *data=NULL;FILE *file=NULL;
 if(!PrintDlgW(&dialog)){result=CommDlgExtendedError()?1:0;goto done;}
 if(cancelled())goto done;
 SetAbortProc(dialog.hDC,keep_printing);
 DOCINFOW info={0};info.cbSize=sizeof(info);info.lpszDocName=L"Better PDF";
 if(StartDocW(dialog.hDC,&info)<=0){result=1;goto done;}started=1;
 int first=(dialog.Flags&PD_PAGENUMS)?dialog.nFromPage-1:0,last=(dialog.Flags&PD_PAGENUMS)?dialog.nToPage:(int)count;
 if(first<0||last>count||first>=last){result=1;goto done;}
 for(int page=first;page<last;page++){
  file=_wfopen(pending,L"wb");if(!file){result=1;goto done;}fprintf(file,"%d",page);int failed=fclose(file);file=NULL;
  if(failed||!MoveFileExW(pending,request,MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)){result=1;goto done;}
  ULONGLONG deadline=GetTickCount64()+120000;
  while(GetFileAttributesW(pixels)==INVALID_FILE_ATTRIBUTES){if(cancelled()||GetTickCount64()>=deadline){result=1;goto done;}Sleep(20);}
  file=_wfopen(pixels,L"rb");unsigned char header[12];
  if(!file||fread(header,1,12,file)!=12||memcmp(header,"BPD1",4)){result=1;goto done;}
  uint32_t w=le32(header+4),h=le32(header+8);
  if(!w||!h||w>40000000||h>40000000||(uint64_t)w*h>40000000){result=1;goto done;}
  size_t row=((size_t)w*3+3)&~(size_t)3,length=row*h;
  if(length>128*1024*1024){result=1;goto done;}
  data=malloc(length);if(!data||fread(data,1,length,file)!=length||fgetc(file)!=EOF){result=1;goto done;}
  fclose(file);file=NULL;DeleteFileW(pixels);
  int pw=GetDeviceCaps(dialog.hDC,HORZRES),ph=GetDeviceCaps(dialog.hDC,VERTRES),dx=GetDeviceCaps(dialog.hDC,LOGPIXELSX),dy=GetDeviceCaps(dialog.hDC,LOGPIXELSY);
  if(pw<=0||ph<=0||dx<=0||dy<=0||cancelled()){result=1;goto done;}
  double fitx=(double)pw/w/dx,fity=(double)ph/h/dy,fit=fitx<fity?fitx:fity;
  int dw=(int)(w*fit*dx),dh=(int)(h*fit*dy);
  BITMAPINFO bitmap={0};bitmap.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);bitmap.bmiHeader.biWidth=w;bitmap.bmiHeader.biHeight=-(LONG)h;
  bitmap.bmiHeader.biPlanes=1;bitmap.bmiHeader.biBitCount=24;bitmap.bmiHeader.biCompression=BI_RGB;
  if(StartPage(dialog.hDC)<=0){result=1;goto done;}
  SetStretchBltMode(dialog.hDC,HALFTONE);SetBrushOrgEx(dialog.hDC,0,0,NULL);
  int written=StretchDIBits(dialog.hDC,(pw-dw)/2,(ph-dh)/2,dw,dh,0,0,w,h,data,&bitmap,DIB_RGB_COLORS,SRCCOPY);
  free(data);data=NULL;
  if(written==GDI_ERROR||written==0||EndPage(dialog.hDC)<=0){result=1;goto done;}
 }
 if(EndDoc(dialog.hDC)<=0){result=1;goto done;}started=0;
 done:
 if(file)fclose(file);free(data);
 if(started)AbortDoc(dialog.hDC);
 if(dialog.hDC)DeleteDC(dialog.hDC);
 if(dialog.hDevMode)GlobalFree(dialog.hDevMode);if(dialog.hDevNames)GlobalFree(dialog.hDevNames);
 if(result)fprintf(stderr,"Printing did not complete\n");return result;
}
