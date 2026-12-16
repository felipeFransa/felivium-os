#include "minish_cap.h"
#include <stdio.h>
#include <string.h>

const struct minish_rule minish_rules[MINISH_MEDALS] = {
    { 1, 0x5B, "Idioma de bolso", "Pegue o Jabber Nut para entender os Minish." },
    { 2, 0x11, "Vento na garrafa", "Encontre o Gust Jar no primeiro templo." },
    { 3, 0x41, "O coração da floresta", "Obtenha o Elemento Terra." },
};
enum { INVENTORY = 0x2a40 + 0xf2, TASK = 0x1000 + 2, GAME = 2 };
struct sample { uint8_t inventory[MINISH_MEDALS]; };
/* Values 0/1 in a private virtual address space. No writes to game RAM. */
static uint32_t peek(uint32_t addr, uint32_t n, void *ctx)
{
    const struct sample *s = ctx;
    return (n == 1 && addr < MINISH_MEDALS) ? s->inventory[addr] : 0;
}
/* The legacy runtime callback has no user-data; isolate synchronous events
 * per emulation thread. No external callback executes while evaluating. */
static _Thread_local uint8_t triggered;
static void event(const rc_runtime_event_t *ev)
{
    if (ev->type == RC_RUNTIME_EVENT_ACHIEVEMENT_TRIGGERED &&
        ev->id > 0 && ev->id <= MINISH_MEDALS)
        triggered |= (uint8_t)(1u << (ev->id - 1));
}
bool minish_open(struct minish_pilot *p, bool verified_rom, uint8_t unlocked)
{
    memset(p, 0, sizeof(*p));
    rc_runtime_init(&p->runtime);
    if (!verified_rom)
        return false;
    p->active = 1;
    p->owned = unlocked & ((1u << MINISH_MEDALS) - 1u);
    for (unsigned i = 0; i < MINISH_MEDALS; ++i) {
        char expr[48];
        if (p->owned & (1u << i)) continue;
        /* Require a live transition 0 -> 1, not possession in an old save. */
        snprintf(expr, sizeof(expr), "0xH%06X=1_d0xH%06X=0", i, i);
        if (rc_runtime_activate_achievement(&p->runtime, minish_rules[i].id, expr, NULL, 0) != 0) {
            minish_close(p);
            rc_runtime_init(&p->runtime);
            return false;
        }
    }
    return true;
}
void minish_close(struct minish_pilot *p)
{
    rc_runtime_destroy(&p->runtime);
    memset(p, 0, sizeof(*p));
}
void minish_confirm_saved(struct minish_pilot *p, uint8_t saved)
{
    p->owned |= saved & p->pending;
    p->pending &= (uint8_t)~saved;
}
void minish_rebase(struct minish_pilot *p)
{
    p->live_baseline = false;
    if (p->active) rc_runtime_reset(&p->runtime);
}
uint8_t minish_frame(struct minish_pilot *p, const uint8_t *e, size_t es, const uint8_t *i, size_t is)
{
    struct sample data;
    if (!p->active) return 0;
    if (!e || !i || es < INVENTORY + 34u || is <= TASK || i[TASK] != GAME) {
        if (p->live_baseline) minish_rebase(p);
        return p->pending;
    }
    for (unsigned k = 0; k < MINISH_MEDALS; ++k) {
        unsigned item = minish_rules[k].item;
        data.inventory[k] = (uint8_t)((e[INVENTORY + item / 4] >> (2 * (item % 4))) & 3u) != 0;
    }
    triggered = 0;
    rc_runtime_do_frame(&p->runtime, event, peek, &data, NULL);
    if (!p->live_baseline) {
        p->live_baseline = true;
        return p->pending;
    }
    p->pending |= triggered & (uint8_t)~p->owned;
    return p->pending;
}
