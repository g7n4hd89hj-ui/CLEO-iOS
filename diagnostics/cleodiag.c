/*
 * CLEO Diagnostics 0.1.0 for GTA San Andreas (iOS)
 *
 * READ-ONLY DIAGNOSTICS. This tweak installs no hooks and never writes to the game's memory.
 * It reads the game's own Mach-O header and selected sections from memory, inside the game's own
 * process, and writes what it finds to Documents/CLEO/cleo.log. It never copies game code or data
 * out of the process: the log contains addresses, sizes and yes/no classifications only.
 *
 * Every finding is labelled:
 *   [INFO]       plain fact read from the process (version, UUID, section ranges, ...)
 *   [VERIFIED]   identified by an exact, unique match (for example an exact string match)
 *   [HEURISTIC]  a guess based on instruction or pointer patterns; NOT proof
 *   [NOT FOUND]  searched for and not found
 *
 * Built for: arm64 iOS, rootless jailbreaks with ElleKit (or any Substrate-compatible loader).
 * Not a CLEO build and not CLEO-compatible by itself.
 */

#define _GNU_SOURCE 1 /* strcasestr on non-Apple hosts; ignored on iOS */
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/utsname.h>
#include <time.h>
#include <unistd.h>

#ifdef __APPLE__
#include <sys/sysctl.h>
#endif

#define DIAG_VERSION "0.1.0"
#define GAME_EXECUTABLE "gta3sa"

/* ---------- Declarations of the system APIs used (dyld, CoreFoundation) ---------- */

extern uint32_t _dyld_image_count(void);
extern const void *_dyld_get_image_header(uint32_t image_index);
extern intptr_t _dyld_get_image_vmaddr_slide(uint32_t image_index);
extern const char *_dyld_get_image_name(uint32_t image_index);

typedef const void *CFTypeRef;
typedef const struct __CFString *CFStringRef;
typedef struct __CFBundle *CFBundleRef;
typedef const struct __CFAllocator *CFAllocatorRef;
typedef unsigned long CFTypeID;
typedef uint32_t CFStringEncoding;
typedef long CFIndex;
typedef unsigned char Boolean;
#define DIAG_kCFStringEncodingUTF8 0x08000100u

extern CFBundleRef CFBundleGetMainBundle(void);
extern CFTypeRef CFBundleGetValueForInfoDictionaryKey(CFBundleRef bundle, CFStringRef key);
extern CFStringRef CFStringCreateWithCString(CFAllocatorRef alloc, const char *cStr,
                                             CFStringEncoding encoding);
extern Boolean CFStringGetCString(CFStringRef theString, char *buffer, CFIndex bufferSize,
                                  CFStringEncoding encoding);
extern CFTypeID CFGetTypeID(CFTypeRef cf);
extern CFTypeID CFStringGetTypeID(void);
extern void CFRelease(CFTypeRef cf);

/* ---------- Mach-O structures (only what is needed) ---------- */

#define DIAG_MH_MAGIC_64 0xfeedfacfu
#define DIAG_MH_EXECUTE 0x2u
#define DIAG_LC_SEGMENT_64 0x19u
#define DIAG_LC_UUID 0x1bu
#define DIAG_LC_ENCRYPTION_INFO_64 0x2cu
#define DIAG_LC_BUILD_VERSION 0x32u
#define DIAG_LC_VERSION_MIN_IPHONEOS 0x25u
#define DIAG_LC_MAIN 0x80000028u
#define DIAG_LC_LOAD_DYLIB 0x0cu

struct diag_mach_header_64 {
    uint32_t magic;
    int32_t cputype;
    int32_t cpusubtype;
    uint32_t filetype;
    uint32_t ncmds;
    uint32_t sizeofcmds;
    uint32_t flags;
    uint32_t reserved;
};

struct diag_load_command {
    uint32_t cmd;
    uint32_t cmdsize;
};

struct diag_segment_command_64 {
    uint32_t cmd;
    uint32_t cmdsize;
    char segname[16];
    uint64_t vmaddr;
    uint64_t vmsize;
    uint64_t fileoff;
    uint64_t filesize;
    int32_t maxprot;
    int32_t initprot;
    uint32_t nsects;
    uint32_t flags;
};

struct diag_section_64 {
    char sectname[16];
    char segname[16];
    uint64_t addr;
    uint64_t size;
    uint32_t offset;
    uint32_t align;
    uint32_t reloff;
    uint32_t nreloc;
    uint32_t flags;
    uint32_t reserved1;
    uint32_t reserved2;
    uint32_t reserved3;
};

struct diag_uuid_command {
    uint32_t cmd;
    uint32_t cmdsize;
    uint8_t uuid[16];
};

struct diag_encryption_info_command_64 {
    uint32_t cmd;
    uint32_t cmdsize;
    uint32_t cryptoff;
    uint32_t cryptsize;
    uint32_t cryptid;
    uint32_t pad;
};

struct diag_build_version_command {
    uint32_t cmd;
    uint32_t cmdsize;
    uint32_t platform;
    uint32_t minos;
    uint32_t sdk;
    uint32_t ntools;
};

struct diag_version_min_command {
    uint32_t cmd;
    uint32_t cmdsize;
    uint32_t version;
    uint32_t sdk;
};

struct diag_entry_point_command {
    uint32_t cmd;
    uint32_t cmdsize;
    uint64_t entryoff;
    uint64_t stacksize;
};

/* ---------- Old (game 2.2) addresses from CLEO 2.6.1 ---------- */

enum addr_kind { K_HOOK, K_FUNC, K_DATA, K_STRING };

struct old_addr {
    int id;
    uint64_t addr;
    enum addr_kind kind;
    int active;
    const char *name;
};

/* Generated from CLEO-2.2.21-address-requirements-v2.csv (SHA-256 345ffc6e...acb1cc).
 * Addresses are CLEO 2.6.1's values for game version 2.2, unslid. Do not edit by hand. */
static const struct old_addr OLD_ADDRS[] = {
    { 1, 0x1004ebe70ULL, K_HOOK, 1, "button_hack"},
    { 2, 0x10026c9c0ULL, K_HOOK, 1, "cycles_per_millisecond"},
    { 3, 0x100241cd8ULL, K_HOOK, 1, "display_fps"},
    { 4, 0x1001a7f28ULL, K_HOOK, 1, "do_cheats"},
    { 5, 0x1004b6a54ULL, K_HOOK, 0, "do_game_state"},
    { 6, 0x1000cbd08ULL, K_HOOK, 0, "end_dragging"},
    { 7, 0x1004e4c48ULL, K_HOOK, 1, "find_absolute_path"},
    { 8, 0x10037ba2cULL, K_HOOK, 1, "gen_plate"},
    { 9, 0x10044142cULL, K_HOOK, 1, "get_gxt_string"},
    {10, 0x1004801e0ULL, K_HOOK, 0, "height_above_ceiling"},
    {11, 0x100242c20ULL, K_HOOK, 1, "idle"},
    {12, 0x100339b44ULL, K_HOOK, 1, "init_for_title"},
    {13, 0x1002f9b20ULL, K_HOOK, 1, "init_stage_three"},
    {14, 0x1000d7cacULL, K_HOOK, 0, "legal_splash"},
    {15, 0x1000c6b40ULL, K_HOOK, 0, "legal_splash_german"},
    {16, 0x1002f0e18ULL, K_HOOK, 1, "load_cd_directory"},
    {17, 0x1002ce8e4ULL, K_HOOK, 0, "load_settings"},
    {18, 0x1002b5a78ULL, K_HOOK, 1, "loading_messages"},
    {19, 0x1004e831cULL, K_HOOK, 1, "process_touch"},
    {20, 0x1002ce55cULL, K_HOOK, 1, "reset_before_start"},
    {21, 0x1001a8194ULL, K_HOOK, 1, "reset_cheats"},
    {22, 0x1001d0f40ULL, K_HOOK, 1, "script_tick"},
    {23, 0x100007c1cULL, K_HOOK, 0, "store_crash_fix"},
    {24, 0x100244908ULL, K_HOOK, 1, "update_pads"},
    {25, 0x100137528ULL, K_HOOK, 0, "write_fragment_shader"},
    {26, 0x100137cd0ULL, K_HOOK, 0, "write_vertex_shader"},
    {27, 0x10065c358ULL, K_DATA, 1, "game/cheats.rs::get_function"},
    {28, 0x10072dda8ULL, K_DATA, 1, "game/cheats.rs::get_active_mut"},
    {29, 0x100244118ULL, K_FUNC, 0, "game/controller.rs::_has_input"},
    {30, 0x1007baf5cULL, K_DATA, 1, "game/controller.rs::update_pads"},
    {31, 0x1008f07b8ULL, K_DATA, 1, "game/extras.rs::cycles_per_millisecond"},
    {32, 0x10081c519ULL, K_DATA, 1, "game/extras.rs::idle"},
    {33, 0x1004e8c70ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {34, 0x1007baf00ULL, K_DATA, 1, "game/extras.rs::display_fps"},
    {35, 0x1007bae60ULL, K_DATA, 1, "game/extras.rs::display_fps"},
    {36, 0x100381b94ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {37, 0x100381ba8ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {38, 0x1003819e0ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {39, 0x100381be4ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {40, 0x100381bd4ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {41, 0x100381ad0ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {42, 0x100381b84ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {43, 0x100381a20ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {44, 0x100381b58ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {45, 0x100381824ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {46, 0x1008f07b0ULL, K_DATA, 1, "game/extras.rs::display_fps"},
    {47, 0x1008f07b4ULL, K_DATA, 1, "game/extras.rs::display_fps"},
    {48, 0x1003809c8ULL, K_FUNC, 1, "game/extras.rs::display_fps"},
    {49, 0x100934e68ULL, K_DATA, 0, "game/extras.rs::buffer"},
    {50, 0x100936e69ULL, K_DATA, 0, "game/extras.rs::buffer"},
    {51, 0x1007d3af8ULL, K_DATA, 1, "game/scripts/runtime.rs::update"},
    {52, 0x10020980cULL, K_FUNC, 1, "game/scripts/runtime.rs::update_once"},
    {53, 0x1005c11d8ULL, K_DATA, 1, "game/scripts/runtime.rs::update_once"},
    {54, 0x1001cf474ULL, K_FUNC, 1, "game/scripts/runtime.rs::collect_value_args"},
    {55, 0x1001cfb04ULL, K_FUNC, 1, "game/scripts/runtime.rs::read_variable_arg"},
    {56, 0x1001df890ULL, K_FUNC, 1, "game/scripts/runtime.rs::update_bool_flag"},
    {57, 0x1007ad690ULL, K_DATA, 1, "game/scripts/runtime.rs::update_override"},
    {58, 0x1004e8b18ULL, K_FUNC, 1, "game/streaming/game.rs::new_mut"},
    {59, 0x1004e8b84ULL, K_FUNC, 1, "game/streaming/game.rs::wait"},
    {60, 0x1004e8b5cULL, K_FUNC, 1, "game/streaming/game.rs::post"},
    {61, 0x1004e8a5cULL, K_FUNC, 1, "game/streaming/game.rs::new_mut"},
    {62, 0x1004e4f94ULL, K_FUNC, 1, "game/streaming/game.rs::open"},
    {63, 0x1004e5300ULL, K_FUNC, 1, "game/streaming/game.rs::read"},
    {64, 0x1004e51dcULL, K_FUNC, 1, "game/streaming/game.rs::seek_to"},
    {65, 0x100939120ULL, K_DATA, 1, "game/streaming/game.rs::init"},
    {66, 0x1006ac8e0ULL, K_DATA, 1, "game/streaming/game.rs::init"},
    {67, 0x100939110ULL, K_DATA, 1, "game/streaming/game.rs::count_mut"},
    {68, 0x100939118ULL, K_DATA, 1, "game/streaming/game.rs::create_streams"},
    {69, 0x100939240ULL, K_DATA, 1, "game/streaming/game.rs::set_global_position"},
    {70, 0x1006ac8f4ULL, K_DATA, 1, "game/streaming/load.rs::global"},
    {71, 0x10072d320ULL, K_DATA, 1, "game/streaming/load.rs::reserve_streaming_buffer"},
    {72, 0x1006ac0e0ULL, K_DATA, 1, "game/streaming/stream.rs::image_name_bytes"},
    {73, 0x100939140ULL, K_DATA, 1, "game/streaming/stream.rs::handles"},
    {74, 0x1004e8888ULL, K_FUNC, 1, "game/streaming/stream.rs::launch_streaming_thread"},
    {75, 0x10058a2ebULL, K_STRING, 1, "game/streaming/stream.rs::launch_streaming_thread"},
    {76, 0x100939138ULL, K_DATA, 1, "game/streaming/stream.rs::launch_streaming_thread"},
    {77, 0x100177eb8ULL, K_HOOK, 1, "game/streaming/stream.rs::hook"},
    {78, 0x100178048ULL, K_HOOK, 1, "game/streaming/stream.rs::hook"},
    {79, 0x1001782b0ULL, K_HOOK, 1, "game/streaming/stream.rs::hook"},
    {80, 0x1007d3b34ULL, K_DATA, 1, "meta/menu.rs::set_game_timer_paused"},
    {81, 0x1006806d0ULL, K_DATA, 1, "meta/menu.rs::get_module_tab_data"},
    {82, 0x100339838ULL, K_FUNC, 1, "meta/update.rs::show_yes_no_menu"},
    {83, 0x1004f9be0ULL, K_FUNC, 1, "meta/update.rs::show_yes_no_menu"},
    {84, 0x100348964ULL, K_FUNC, 1, "meta/update.rs::show_yes_no_menu"},
    {85, 0x100338f5cULL, K_FUNC, 1, "meta/update.rs::show_yes_no_menu"},
};

#define OLD_ADDR_COUNT (sizeof(OLD_ADDRS) / sizeof(OLD_ADDRS[0]))

/* ---------- Logging ---------- */

static FILE *g_log;

static void logf_(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
static void logf_(const char *fmt, ...) {
    if (!g_log) {
        return;
    }
    va_list ap;
    va_start(ap, fmt);
    vfprintf(g_log, fmt, ap);
    va_end(ap);
    fputc('\n', g_log);
    fflush(g_log);
}

/* ---------- Game image model ---------- */

#define MAX_SECTIONS 64

struct sect {
    char seg[17];
    char name[17];
    uint64_t start; /* unslid */
    uint64_t end;   /* unslid, exclusive */
};

struct game_image {
    int found;
    uint32_t index;
    const char *path;
    const struct diag_mach_header_64 *header;
    uint64_t slide;
    int have_uuid;
    uint8_t uuid[16];
    struct sect sects[MAX_SECTIONS];
    int nsects;
    uint64_t text_vmaddr; /* unslid __TEXT vmaddr */
};

static struct game_image g_game;

static const char *base_name(const char *path) {
    const char *slash = strrchr(path, '/');
    return slash ? slash + 1 : path;
}

static void copy_name16(char out[17], const char in[16]) {
    memcpy(out, in, 16);
    out[16] = '\0';
}

static const struct sect *find_sect(const char *seg, const char *name) {
    for (int i = 0; i < g_game.nsects; i++) {
        if (strcmp(g_game.sects[i].seg, seg) == 0 && strcmp(g_game.sects[i].name, name) == 0) {
            return &g_game.sects[i];
        }
    }
    return NULL;
}

static const struct sect *sect_containing(uint64_t unslid) {
    for (int i = 0; i < g_game.nsects; i++) {
        if (unslid >= g_game.sects[i].start && unslid < g_game.sects[i].end) {
            return &g_game.sects[i];
        }
    }
    return NULL;
}

/* Returns a readable pointer for [unslid, unslid + len) if the whole range is inside one of the
 * game's sections, otherwise NULL. This is the only way the code below touches game memory. */
static const uint8_t *game_ptr(uint64_t unslid, uint64_t len) {
    const struct sect *s = sect_containing(unslid);
    if (!s || len > s->end - unslid) {
        return NULL;
    }
    /* Zero-fill sections (__bss, __common) are readable too, but contain nothing useful. */
    return (const uint8_t *)(uintptr_t)(unslid + g_game.slide);
}

static int read_u32(uint64_t unslid, uint32_t *out) {
    const uint8_t *p = game_ptr(unslid, 4);
    if (!p) {
        return 0;
    }
    memcpy(out, p, 4);
    return 1;
}

static int read_u64(uint64_t unslid, uint64_t *out) {
    const uint8_t *p = game_ptr(unslid, 8);
    if (!p) {
        return 0;
    }
    memcpy(out, p, 8);
    return 1;
}

static void fmt_version(uint32_t v, char *buf, size_t n) {
    snprintf(buf, n, "%u.%u.%u", v >> 16, (v >> 8) & 0xff, v & 0xff);
}

static void parse_load_commands(const struct diag_mach_header_64 *h) {
    const uint8_t *p = (const uint8_t *)(h + 1);
    uint32_t off = 0;

    logf_("[INFO] load commands: %u (%u bytes)", h->ncmds, h->sizeofcmds);

    for (uint32_t i = 0; i < h->ncmds; i++) {
        if (off + sizeof(struct diag_load_command) > h->sizeofcmds) {
            logf_("[INFO] load commands end early (malformed); stopping");
            break;
        }
        const struct diag_load_command *lc = (const struct diag_load_command *)(p + off);
        if (lc->cmdsize < sizeof(struct diag_load_command) || off + lc->cmdsize > h->sizeofcmds) {
            logf_("[INFO] malformed load command at offset %u; stopping", off);
            break;
        }

        switch (lc->cmd) {
        case DIAG_LC_SEGMENT_64: {
            if (lc->cmdsize < sizeof(struct diag_segment_command_64)) {
                break;
            }
            const struct diag_segment_command_64 *sc = (const void *)lc;
            char segname[17];
            copy_name16(segname, sc->segname);
            logf_("[INFO] segment %-16s vm 0x%" PRIx64 "-0x%" PRIx64 " size 0x%" PRIx64
                  " prot %d/%d sections %u",
                  segname, sc->vmaddr, sc->vmaddr + sc->vmsize, sc->vmsize, sc->initprot,
                  sc->maxprot, sc->nsects);
            if (strcmp(segname, "__TEXT") == 0) {
                g_game.text_vmaddr = sc->vmaddr;
            }
            uint64_t need = sizeof(*sc) + (uint64_t)sc->nsects * sizeof(struct diag_section_64);
            if (need > lc->cmdsize) {
                logf_("[INFO]   section table larger than load command; skipping sections");
                break;
            }
            const struct diag_section_64 *sec = (const void *)(sc + 1);
            for (uint32_t s = 0; s < sc->nsects; s++) {
                char sn[17], sg[17];
                copy_name16(sn, sec[s].sectname);
                copy_name16(sg, sec[s].segname);
                logf_("[INFO]   section %s,%s 0x%" PRIx64 "-0x%" PRIx64 " size 0x%" PRIx64, sg, sn,
                      sec[s].addr, sec[s].addr + sec[s].size, sec[s].size);
                /* __PAGEZERO has no sections; zero-size sections are not readable ranges. */
                if (sec[s].size && g_game.nsects < MAX_SECTIONS) {
                    struct sect *d = &g_game.sects[g_game.nsects++];
                    memcpy(d->seg, sg, sizeof d->seg);
                    memcpy(d->name, sn, sizeof d->name);
                    d->start = sec[s].addr;
                    d->end = sec[s].addr + sec[s].size;
                }
            }
            break;
        }
        case DIAG_LC_UUID: {
            if (lc->cmdsize < sizeof(struct diag_uuid_command)) {
                break;
            }
            const struct diag_uuid_command *uc = (const void *)lc;
            memcpy(g_game.uuid, uc->uuid, 16);
            g_game.have_uuid = 1;
            break;
        }
        case DIAG_LC_ENCRYPTION_INFO_64: {
            if (lc->cmdsize < sizeof(struct diag_encryption_info_command_64)) {
                break;
            }
            const struct diag_encryption_info_command_64 *ec = (const void *)lc;
            /* Metadata only: which file range FairPlay covers. Nothing is decrypted or copied. */
            logf_("[INFO] encryption info: cryptoff 0x%x cryptsize 0x%x cryptid %u", ec->cryptoff,
                  ec->cryptsize, ec->cryptid);
            break;
        }
        case DIAG_LC_BUILD_VERSION: {
            if (lc->cmdsize < sizeof(struct diag_build_version_command)) {
                break;
            }
            const struct diag_build_version_command *bc = (const void *)lc;
            char mi[32], sd[32];
            fmt_version(bc->minos, mi, sizeof mi);
            fmt_version(bc->sdk, sd, sizeof sd);
            logf_("[INFO] build version: platform %u, minimum OS %s, SDK %s", bc->platform, mi, sd);
            break;
        }
        case DIAG_LC_VERSION_MIN_IPHONEOS: {
            if (lc->cmdsize < sizeof(struct diag_version_min_command)) {
                break;
            }
            const struct diag_version_min_command *vc = (const void *)lc;
            char mi[32], sd[32];
            fmt_version(vc->version, mi, sizeof mi);
            fmt_version(vc->sdk, sd, sizeof sd);
            logf_("[INFO] minimum iOS %s, SDK %s", mi, sd);
            break;
        }
        case DIAG_LC_MAIN: {
            if (lc->cmdsize < sizeof(struct diag_entry_point_command)) {
                break;
            }
            const struct diag_entry_point_command *ep = (const void *)lc;
            logf_("[INFO] entry point offset 0x%" PRIx64, ep->entryoff);
            break;
        }
        case DIAG_LC_LOAD_DYLIB: {
            uint32_t name_off;
            memcpy(&name_off, (const uint8_t *)lc + 8, 4);
            if (name_off < lc->cmdsize) {
                const char *name = (const char *)lc + name_off;
                size_t max = lc->cmdsize - name_off;
                logf_("[INFO] links: %.*s", (int)strnlen(name, max), name);
            }
            break;
        }
        default:
            break;
        }
        off += lc->cmdsize;
    }
}

static int find_game(void) {
    uint32_t count = _dyld_image_count();
    int matches = 0;

    for (uint32_t i = 0; i < count; i++) {
        const struct diag_mach_header_64 *h = _dyld_get_image_header(i);
        const char *path = _dyld_get_image_name(i);
        if (!h || !path || h->magic != DIAG_MH_MAGIC_64 || h->filetype != DIAG_MH_EXECUTE) {
            continue;
        }
        if (strcmp(base_name(path), GAME_EXECUTABLE) != 0) {
            logf_("[INFO] ignoring executable image %u (%s)", i, path);
            continue;
        }
        matches++;
        if (matches == 1) {
            intptr_t slide = _dyld_get_image_vmaddr_slide(i);
            g_game.found = 1;
            g_game.index = i;
            g_game.path = path;
            g_game.header = h;
            g_game.slide = (uint64_t)slide;
            if (slide < 0) {
                logf_("[INFO] game slide is negative (%" PRIdPTR "); refusing to read memory",
                      slide);
                g_game.found = 0;
                return 0;
            }
        }
    }

    if (matches != 1) {
        logf_("[NOT FOUND] expected exactly one '%s' executable image, found %d", GAME_EXECUTABLE,
              matches);
        g_game.found = 0;
        return 0;
    }
    return 1;
}

/* ---------- Environment ---------- */

static void log_info_string(const char *key) {
    char value[256] = "(missing)";
    CFBundleRef bundle = CFBundleGetMainBundle();
    CFStringRef k = CFStringCreateWithCString(NULL, key, DIAG_kCFStringEncodingUTF8);
    if (bundle && k) {
        CFTypeRef v = CFBundleGetValueForInfoDictionaryKey(bundle, k);
        if (v && CFGetTypeID(v) == CFStringGetTypeID()) {
            if (!CFStringGetCString((CFStringRef)v, value, sizeof value, DIAG_kCFStringEncodingUTF8)) {
                snprintf(value, sizeof value, "(unreadable)");
            }
        } else if (v) {
            snprintf(value, sizeof value, "(not a string)");
        }
    }
    if (k) {
        CFRelease(k);
    }
    logf_("[INFO] Info.plist %s = %s", key, value);
}

static void log_environment(void) {
    struct utsname u;
    if (uname(&u) == 0) {
        logf_("[INFO] device: %s, kernel %s %s", u.machine, u.sysname, u.release);
    }
#ifdef __APPLE__
    char osv[64] = "";
    size_t len = sizeof osv;
    if (sysctlbyname("kern.osproductversion", osv, &len, NULL, 0) == 0) {
        logf_("[INFO] OS version: %s", osv);
    }
    char model[64] = "";
    len = sizeof model;
    if (sysctlbyname("hw.model", model, &len, NULL, 0) == 0) {
        logf_("[INFO] hardware model: %s", model);
    }
#endif
    log_info_string("CFBundleIdentifier");
    log_info_string("CFBundleShortVersionString");
    log_info_string("CFBundleVersion");
    log_info_string("CFBundleExecutable");
    log_info_string("MinimumOSVersion");

    uint32_t count = _dyld_image_count();
    int injected = 0, ellekit = 0;
    logf_("[INFO] loaded images: %u", count);
    for (uint32_t i = 0; i < count; i++) {
        const char *path = _dyld_get_image_name(i);
        if (!path) {
            continue;
        }
        /* Shared-cache system libraries are not interesting; list everything else. */
        if (strncmp(path, "/System/", 8) == 0 || strncmp(path, "/usr/lib/", 9) == 0) {
            continue;
        }
        injected++;
        if (strcasestr(path, "ellekit") || strcasestr(path, "libhooker") ||
            strcasestr(path, "substrate")) {
            ellekit++;
        }
        logf_("[INFO]   image %u: %s", i, path);
    }
    logf_("[INFO] non-system images: %d; hooking-library images (ElleKit/Substrate/libhooker): %d",
          injected, ellekit);
}

/* ---------- Instruction helpers (classification only) ---------- */

#define INSN_RET 0xd65f03c0u
#define INSN_NOP 0xd503201fu
#define INSN_PACIBSP 0xd503237fu
#define INSN_BRK_MASK 0xffe0001fu
#define INSN_BRK 0xd4200000u

static int is_terminator(uint32_t w) {
    return w == INSN_RET || (w & 0xfc000000u) == 0x14000000u /* B */ ||
           (w & 0xfffffc1fu) == 0xd61f0000u /* BR */ || (w & INSN_BRK_MASK) == INSN_BRK ||
           w == INSN_NOP || w == 0 /* padding */;
}

static int looks_like_prologue(uint32_t w) {
    if (w == INSN_PACIBSP) {
        return 1;
    }
    if ((w & 0xffc00000u) == 0xa9800000u) { /* STP Xt, Xt2, [SP, #imm]! */
        return ((w >> 5) & 31u) == 31u;
    }
    if ((w & 0xff0003ffu) == 0xd10003ffu) { /* SUB SP, SP, #imm */
        return 1;
    }
    if ((w & 0xffc00000u) == 0xa9000000u) { /* STP Xt, Xt2, [SP, #imm] */
        return ((w >> 5) & 31u) == 31u;
    }
    return 0;
}

/* 2 = previous instruction ends a function and this one looks like a prologue,
 * 1 = only one of the two, 0 = neither, -1 = not readable as code. */
static int function_start_score(uint64_t unslid) {
    const struct sect *text = find_sect("__TEXT", "__text");
    uint32_t w, prev;
    if (!text || unslid < text->start + 4 || unslid >= text->end || (unslid & 3u)) {
        return -1;
    }
    if (!read_u32(unslid, &w) || !read_u32(unslid - 4, &prev)) {
        return -1;
    }
    return looks_like_prologue(w) + is_terminator(prev);
}

static const char *kind_name(enum addr_kind k) {
    switch (k) {
    case K_HOOK:
        return "hook";
    case K_FUNC:
        return "function";
    case K_DATA:
        return "data";
    case K_STRING:
        return "string";
    }
    return "?";
}

/* ---------- Checks ---------- */

static void check_old_addresses(void) {
    int code_kinds = 0, scored2 = 0, scored1 = 0, scored0 = 0, unreadable = 0, outside = 0;

    logf_("[INFO] --- old 2.2 addresses from CLEO 2.6.1, checked against this build ---");
    logf_("[INFO] A function-start score of 2/2 means 'looks like a function start'. That is a "
          "[HEURISTIC]: it does NOT show it is the same function as in 2.2.");

    for (size_t i = 0; i < OLD_ADDR_COUNT; i++) {
        const struct old_addr *a = &OLD_ADDRS[i];
        const struct sect *s = sect_containing(a->addr);
        char where[40];
        if (s) {
            snprintf(where, sizeof where, "%s,%s", s->seg, s->name);
        } else {
            snprintf(where, sizeof where, "(no section)");
            outside++;
        }

        if (a->kind == K_HOOK || a->kind == K_FUNC) {
            code_kinds++;
            int score = function_start_score(a->addr);
            if (score < 0) {
                unreadable++;
                logf_("[HEURISTIC] #%d %-8s %s 0x%" PRIx64 " in %s: not a readable code address%s",
                      a->id, kind_name(a->kind), a->active ? "active  " : "inactive", a->addr,
                      where, "");
            } else {
                if (score == 2) {
                    scored2++;
                } else if (score == 1) {
                    scored1++;
                } else {
                    scored0++;
                }
                logf_("[HEURISTIC] #%d %-8s %s 0x%" PRIx64 " in %s: function-start score %d/2 (%s)",
                      a->id, kind_name(a->kind), a->active ? "active  " : "inactive", a->addr,
                      where, score, a->name);
            }
        } else {
            logf_("[INFO] #%d %-8s %s 0x%" PRIx64 " in %s (%s)", a->id, kind_name(a->kind),
                  a->active ? "active  " : "inactive", a->addr, where, a->name);
        }
    }

    logf_("[INFO] old addresses outside every section of this build: %d of %zu", outside,
          OLD_ADDR_COUNT);
    logf_("[HEURISTIC] code addresses (hooks + functions, %d): score 2/2: %d, 1/2: %d, 0/2: %d, "
          "unreadable: %d",
          code_kinds, scored2, scored1, scored0, unreadable);
    logf_("[HEURISTIC] If the layout were unchanged since 2.2, nearly all code addresses would "
          "score 2/2. A low count means the layout changed. A high count is suggestive only.");
}

/* Find every exact occurrence of `needle` (including its terminating NUL) as a whole C string
 * in the game's C-string sections. Returns the number of matches; stores up to `max` of them. */
static int find_cstring(const char *needle, uint64_t *found, int max) {
    size_t n = strlen(needle) + 1;
    int count = 0;
    for (int i = 0; i < g_game.nsects; i++) {
        const struct sect *s = &g_game.sects[i];
        if (strcmp(s->name, "__cstring") != 0 && strcmp(s->name, "__const") != 0) {
            continue;
        }
        const uint8_t *base = game_ptr(s->start, s->end - s->start);
        if (!base) {
            continue;
        }
        uint64_t size = s->end - s->start;
        for (uint64_t off = 0; off + n <= size; off++) {
            /* whole-string match: previous byte must be NUL (or section start) */
            if (off > 0 && base[off - 1] != 0) {
                continue;
            }
            if (memcmp(base + off, needle, n) == 0) {
                if (count < max) {
                    found[count] = s->start + off;
                }
                count++;
            }
        }
    }
    return count;
}

/* Find code that builds `target` with ADRP + ADD (the usual way arm64 code takes the address of
 * a string). Returns the number of references; stores up to `max` instruction addresses. */
static int find_adrp_add_refs(uint64_t target, uint64_t *refs, int max) {
    const struct sect *text = find_sect("__TEXT", "__text");
    if (!text) {
        return 0;
    }
    const uint8_t *base = game_ptr(text->start, text->end - text->start);
    if (!base) {
        return 0;
    }
    uint64_t size = text->end - text->start;
    int count = 0;

    for (uint64_t off = 0; off + 4 <= size; off += 4) {
        uint32_t w;
        memcpy(&w, base + off, 4);
        if ((w & 0x9f000000u) != 0x90000000u) { /* ADRP */
            continue;
        }
        uint32_t rd = w & 31u;
        int64_t imm = (int64_t)((((w >> 5) & 0x7ffffu) << 2) | ((w >> 29) & 3u));
        if (imm & (1 << 20)) {
            imm -= (int64_t)1 << 21;
        }
        uint64_t pc = text->start + off;
        uint64_t page = (pc & ~(uint64_t)0xfff) + (uint64_t)(imm * 4096);
        if (page != (target & ~(uint64_t)0xfff)) {
            continue;
        }
        /* Look at the next few instructions for ADD Xd, Xrd, #imm12 */
        for (uint64_t k = 1; k <= 4 && off + 4 * k + 4 <= size; k++) {
            uint32_t a;
            memcpy(&a, base + off + 4 * k, 4);
            if ((a & 0xffc00000u) == 0x91000000u && ((a >> 5) & 31u) == rd) {
                uint64_t imm12 = (a >> 10) & 0xfffu;
                if (page + imm12 == target) {
                    if (count < max) {
                        refs[count] = pc;
                    }
                    count++;
                }
                break;
            }
        }
    }
    return count;
}

/* Walk back from `pc` to the nearest instruction that scores 2/2 as a function start. */
static uint64_t guess_function_start(uint64_t pc) {
    const struct sect *text = find_sect("__TEXT", "__text");
    if (!text) {
        return 0;
    }
    for (uint64_t a = pc & ~(uint64_t)3; a >= text->start + 4 && pc - a <= 0x8000; a -= 4) {
        if (function_start_score(a) == 2) {
            return a;
        }
    }
    return 0;
}

static void check_string_anchors(void) {
    /* Strings CLEO itself depends on, with their 2.2 addresses where CLEO records one. */
    static const struct {
        const char *text;
        uint64_t addr_2_2;
        const char *note;
    } anchors[] = {
        {"CdStream", 0x10058a2ebULL, "CSV #75: name passed when CLEO starts the streaming thread"},
    };

    logf_("[INFO] --- string anchors ---");
    for (size_t i = 0; i < sizeof anchors / sizeof anchors[0]; i++) {
        uint64_t found[8];
        int n = find_cstring(anchors[i].text, found, 8);
        if (n == 0) {
            logf_("[NOT FOUND] string \"%s\" (%s)", anchors[i].text, anchors[i].note);
            continue;
        }
        for (int j = 0; j < n && j < 8; j++) {
            const struct sect *s = sect_containing(found[j]);
            logf_("[%s] string \"%s\" at 0x%" PRIx64 " in %s,%s; 2.2 address 0x%" PRIx64 " (%s)",
                  n == 1 ? "VERIFIED" : "HEURISTIC", anchors[i].text, found[j], s ? s->seg : "?",
                  s ? s->name : "?", anchors[i].addr_2_2,
                  found[j] == anchors[i].addr_2_2 ? "SAME address as 2.2" : "moved since 2.2");
        }
        if (n > 1) {
            logf_("[HEURISTIC] string \"%s\" occurs %d times; not unique, so not verified",
                  anchors[i].text, n);
            continue;
        }

        uint64_t refs[16];
        int r = find_adrp_add_refs(found[0], refs, 16);
        logf_("[INFO] code references to \"%s\" (ADRP+ADD): %d", anchors[i].text, r);
        for (int j = 0; j < r && j < 16; j++) {
            uint64_t start = guess_function_start(refs[j]);
            logf_("[HEURISTIC]   reference at 0x%" PRIx64 ", in a function that probably starts at "
                  "0x%" PRIx64 "%s",
                  refs[j], start, start ? "" : " (no start found)");
        }
    }
}

static void probe_pointer_table(const char *label, uint64_t table, int entries) {
    const struct sect *s = sect_containing(table);
    const struct sect *text = find_sect("__TEXT", "__text");
    int readable = 0, into_text = 0, fn_like = 0, null_entries = 0;

    if (!s || !text) {
        logf_("[HEURISTIC] table %s at 0x%" PRIx64 ": not inside any section of this build", label,
              table);
        return;
    }
    for (int i = 0; i < entries; i++) {
        uint64_t v;
        if (!read_u64(table + 8 * (uint64_t)i, &v)) {
            break;
        }
        readable++;
        if (v == 0) {
            null_entries++;
            continue;
        }
        if (v < g_game.slide) {
            continue;
        }
        uint64_t unslid = v - g_game.slide;
        if (unslid >= text->start && unslid < text->end) {
            into_text++;
            if (function_start_score(unslid) == 2) {
                fn_like++;
            }
        }
    }
    logf_("[HEURISTIC] table %s at 0x%" PRIx64 " (%s,%s): %d entries read, %d point into __text, "
          "%d of those look like function starts, %d are zero",
          label, table, s->seg, s->name, readable, into_text, fn_like, null_entries);
}

/* ---------- Main ---------- */

static void diag_run(const char *log_path) {
    g_log = fopen(log_path, "w");
    if (!g_log) {
        return;
    }

    time_t now = time(NULL);
    char ts[64] = "";
    struct tm tmv;
    if (gmtime_r(&now, &tmv)) {
        strftime(ts, sizeof ts, "%Y-%m-%d %H:%M:%S UTC", &tmv);
    }
    logf_("CLEO Diagnostics %s - READ-ONLY: no hooks installed, no game memory written", DIAG_VERSION);
    logf_("[INFO] time: %s", ts);
    logf_("[INFO] labels: [INFO] fact, [VERIFIED] exact unique match, [HEURISTIC] guess, "
          "[NOT FOUND] searched, absent");

    log_environment();

    if (!find_game()) {
        logf_("[INFO] game image not identified; nothing else checked");
        fclose(g_log);
        g_log = NULL;
        return;
    }

    logf_("[INFO] game image %u: %s", g_game.index, g_game.path);
    logf_("[INFO] header (load address) 0x%" PRIxPTR ", slide 0x%" PRIx64,
          (uintptr_t)g_game.header, g_game.slide);
    if (g_game.have_uuid) {
        char u[33];
        for (int i = 0; i < 16; i++) {
            snprintf(u + 2 * i, 3, "%02X", g_game.uuid[i]);
        }
        logf_("[INFO] executable UUID: %s", u);
    }
    parse_load_commands(g_game.header);
    logf_("[INFO] __TEXT vmaddr 0x%" PRIx64 " (expected 0x100000000)", g_game.text_vmaddr);

    check_old_addresses();
    check_string_anchors();

    logf_("[INFO] --- tables CLEO reads ---");
    probe_pointer_table("cheat functions (CSV #27)", 0x10065c358ULL, 64);
    probe_pointer_table("script opcode handlers (CSV #53)", 0x1005c11d8ULL, 64);

    logf_("[INFO] done. Nothing in this log makes CLEO compatible by itself.");
    fclose(g_log);
    g_log = NULL;
}

#ifndef DIAG_NO_CONSTRUCTOR

static void *diag_thread(void *arg) {
    (void)arg;
    /* Let the game finish starting up before reading anything. */
    sleep(5);

    const char *home = getenv("HOME");
    if (!home) {
        return NULL;
    }
    char dir[1024], path[1100];
    snprintf(dir, sizeof dir, "%s/Documents/CLEO", home);
    char docs[1024];
    snprintf(docs, sizeof docs, "%s/Documents", home);
    mkdir(docs, 0755);
    if (mkdir(dir, 0755) != 0 && errno != EEXIST) {
        return NULL;
    }
    snprintf(path, sizeof path, "%s/cleo.log", dir);
    diag_run(path);
    return NULL;
}

__attribute__((constructor)) static void diag_init(void) {
    pthread_t t;
    if (pthread_create(&t, NULL, diag_thread, NULL) == 0) {
        pthread_detach(t);
    }
}

#endif
