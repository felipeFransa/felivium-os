#include "minish_cap.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
static uint8_t ew[0x40000], iw[0x8000];
static struct minish_pilot p;
#define FRAME() minish_frame(&p, ew, sizeof(ew), iw, sizeof(iw))
static void item(unsigned id, unsigned v) {
    unsigned shift=2*(id%4);
    uint8_t *b=&ew[0x2b32+id/4];
    *b=(uint8_t)((*b & ~(3u<<shift)) | ((v&3u)<<shift));
}
int main(void) {
    assert(!minish_open(&p,false,0)); assert(!FRAME()); minish_close(&p);
    assert(minish_open(&p,true,0)); iw[0x1002]=1; item(0x5B,1);
    assert(!FRAME()); iw[0x1002]=2; assert(!FRAME()); assert(!FRAME());
    item(0x5B,0); assert(!FRAME()); assert(!FRAME());
    item(0x5A,1); assert(!FRAME()); /* neighboring bit is not same item */
    item(0x5B,1); assert(FRAME()==1); assert(FRAME()==1); minish_confirm_saved(&p,1); assert(!FRAME());
    item(0x11,1); assert(FRAME()==2); minish_confirm_saved(&p,2); assert(!FRAME());
    minish_rebase(&p); item(0x41,2); assert(!FRAME()); assert(!FRAME()); /* save already progressed */
    minish_rebase(&p); item(0x41,0); assert(!FRAME()); assert(!FRAME());
    item(0x41,1); assert(FRAME()==4); minish_confirm_saved(&p,4); assert(!FRAME());
    assert(!minish_frame(&p,ew,10,iw,sizeof(iw)));
    minish_close(&p);
    memset(ew,0,sizeof(ew));
    assert(minish_open(&p,true,7)); assert(!FRAME());
    item(0x5B,1);item(0x11,1);item(0x41,1); assert(!FRAME());
    minish_close(&p);
    puts("OK: hash rejeitado, menu/campo, três regras, bits vizinhos, recarga, RAM curta, progresso já salvo.");
}
