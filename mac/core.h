// The Rust engine. See src/ffi.rs.
#include <stdbool.h>
#include <stdint.h>

int32_t xc_cli(void);
void xc_free(char *text);
char *xc_state(uint32_t key);
char *xc_run(uint32_t key, uint32_t job, uint32_t value);
int32_t xc_hdr(uint32_t key);
char *xc_report(uint32_t key);
bool xc_keeps(void);
void xc_set_keeps(bool on, bool hdr, int32_t now);
int32_t xc_kept(bool hdr);
void xc_keep(bool hdr, int32_t level);
bool xc_panel_all(void);
void xc_set_panel_all(bool on);
int32_t xc_language(void);
void xc_set_language(uint32_t value);
bool xc_spanish(void);
