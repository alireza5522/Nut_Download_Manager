#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

// Rust owns all model state. This interface is only called on the UI thread.
// Pointers supplied by the caller are valid until the call returns. All strings
// are UTF-8. Non-null dialog and vault results are freed by Rust with free().
void nut_post(uint32_t id, const char *json);
int nut_tick(void);
int nut_init(const unsigned char *icon, size_t length);
void nut_tray(const unsigned char *icon, size_t length);
void nut_loop(void);
void nut_window(uint32_t id,uint32_t parent,const char *kind,const char *title,
                int width,int height,const char *html);
void nut_script(uint32_t id,const char *source);
int nut_action(uint32_t id,const char *op,const char *title,int width,int height);
char *nut_dialog(uint32_t id,const char *kind,const char *value);
char *nut_secret(const char *key,const char *value);
