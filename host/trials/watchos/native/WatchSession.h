#pragma once
#include "Session.h"
void *exact_ibex_carrier_create(const uint8_t *, size_t, const uint8_t *, size_t);
const uint8_t *exact_ibex_carrier_error(void *, size_t *);
void exact_ibex_carrier_free(void *);
bool exact_ibex_carrier_pump_session(void *, void *);
void *exact_links_create(void);
void exact_links_router(void *);
void exact_links_list_seek(void *);
double exact_watch_deadline(void *, double);
bool exact_watch_wake(void *, double);
bool exact_watch_select_dialogs(void *);
bool exact_watch_acknowledge(void *, const ExactSceneAcknowledgement *);
bool exact_session_native(void *, const ExactSceneTarget *, uint32_t, uint64_t, const uint8_t *, size_t);
const uint8_t *exact_snapshot_title(const void *, size_t *);

typedef struct ExactWatchMetrics { float viewport_width, content_width, leading_margin, trailing_margin, action_font, caption_font; } ExactWatchMetrics;
const uint8_t *exact_watch_projection(void *, void *, ExactWatchMetrics, ExactMeasure, size_t *);
