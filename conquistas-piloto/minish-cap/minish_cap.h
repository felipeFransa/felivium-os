#ifndef FELIVIUM_MINISH_CAP_H
#define FELIVIUM_MINISH_CAP_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "rc_runtime.h"

enum { MINISH_MEDALS = 3 };
struct minish_rule { uint32_t id; uint8_t item; const char *title, *description; };
extern const struct minish_rule minish_rules[MINISH_MEDALS];

struct minish_pilot {
    rc_runtime_t runtime;
    uint8_t active, owned, pending;
    bool live_baseline;
};

/* Caller must only open after exact ROM hash match and attach verified
 * mGBA EWRAM/IWRAM maps. unlocked_mask is the separate profile's state. */
bool minish_open(struct minish_pilot *p, bool verified_rom, uint8_t unlocked_mask);
void minish_close(struct minish_pilot *p);
void minish_confirm_saved(struct minish_pilot *p, uint8_t saved);
void minish_rebase(struct minish_pilot *p); /* after reset or successful state load, before next frame */
/* Returns unsaved rule bits (retries after failed writes). Caller commits the profile, confirms saved bits, then shows popup/sound. */
uint8_t minish_frame(struct minish_pilot *p, const uint8_t *ewram, size_t ew_size,
                     const uint8_t *iwram, size_t iw_size);
#endif
