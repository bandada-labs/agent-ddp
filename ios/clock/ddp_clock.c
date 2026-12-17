// ddp clock: the wall clock an iOS simulator app reads, moved by `ddp clock`. `ddp launch --clock` loads this
// library into the app (DYLD_INSERT_LIBRARIES); `ddp clock` writes the state file it names, and every hooked call
// reads the file again when it changed.
//
// Ported from simtime (https://github.com/MobAI-App/simtime, commit 81950ad), Runtime/simtime_hooks.m and
// Runtime/simtime_state.m. Copyright (c) 2026 Interlap. Licensed under the Apache License, Version 2.0
// (http://www.apache.org/licenses/LICENSE-2.0). Changes: plain C, a one-line text state file instead of JSON, the
// file named by DDP_CLOCK_FILE, clock_gettime_nsec_np hooked too, ddp_clock_revision for the library to confirm with.
//
// Only realtime clocks move. Monotonic clocks (mach_absolute_time, CLOCK_MONOTONIC, CLOCK_UPTIME_RAW) stay real:
// UIKit's animations and timers run on them, and frozen they stop the app's UI.

#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <time.h>
#include <xlocale.h>

typedef double CFAbsoluteTime;
extern CFAbsoluteTime CFAbsoluteTimeGetCurrent(void);

// Seconds from 1970 to CoreFoundation's reference date, 2001-01-01 00:00:00 UTC.
#define CF_REFERENCE_UNIX 978307200.0

#define DYLD_INTERPOSE(replacement, replacee)                                                                 \
    __attribute__((used)) static struct {                                                                     \
        const void *replacement_function;                                                                     \
        const void *replacee_function;                                                                        \
    } interpose_##replacee __attribute__((section("__DATA,__interpose"))) = {(const void *)&replacement,       \
                                                                             (const void *)&replacee};

enum mode { MODE_REAL, MODE_FROZEN, MODE_RUNNING };

struct clock_state {
    enum mode mode;
    long long revision;
    double frozen_at;
    double real_anchor;
    double mock_anchor;
    double rate;
};

static struct clock_state state = {MODE_REAL, 0, 0, 0, 0, 1};
static pthread_mutex_t state_lock = PTHREAD_MUTEX_INITIALIZER;
static struct timespec seen_mtime;
static ino_t seen_inode;

// The state file is one line: "<revision> real", "<revision> frozen <unix seconds>" or
// "<revision> running <real anchor> <mock anchor> <rate>". Anything else leaves the clock as it was.
static void read_state(const char *path) {
    FILE *file = fopen(path, "r");
    if (!file) return;
    struct clock_state read = {MODE_REAL, 0, 0, 0, 0, 1};
    char word[16] = {0};
    // In the C locale: an app may have set one that writes 1,5 for 1.5.
    int fields = fscanf_l(file, NULL, "%lld %15s %lf %lf %lf", &read.revision, word, &read.real_anchor, &read.mock_anchor,
                        &read.rate);
    fclose(file);
    if (fields >= 2 && strcmp(word, "real") == 0) {
        read.mode = MODE_REAL;
    } else if (fields >= 3 && strcmp(word, "frozen") == 0) {
        read.mode = MODE_FROZEN;
        read.frozen_at = read.real_anchor;
    } else if (fields == 5 && strcmp(word, "running") == 0 && read.rate >= 0) {
        read.mode = MODE_RUNNING;
    } else {
        return;
    }
    state = read;
}

// The file changed when its inode or time did: ddp writes a new file and renames it into place.
static void refresh(void) {
    const char *path = getenv("DDP_CLOCK_FILE");
    if (!path) return;
    struct stat info;
    pthread_mutex_lock(&state_lock);
    if (stat(path, &info) != 0) {
        state.mode = MODE_REAL;
    } else if (info.st_ino != seen_inode || info.st_mtimespec.tv_sec != seen_mtime.tv_sec ||
               info.st_mtimespec.tv_nsec != seen_mtime.tv_nsec) {
        read_state(path);
        seen_inode = info.st_ino;
        seen_mtime = info.st_mtimespec;
    }
    pthread_mutex_unlock(&state_lock);
}

static double mock_seconds(double real) {
    refresh();
    pthread_mutex_lock(&state_lock);
    double mock = real;
    if (state.mode == MODE_FROZEN) mock = state.frozen_at;
    if (state.mode == MODE_RUNNING) mock = state.mock_anchor + (real - state.real_anchor) * state.rate;
    pthread_mutex_unlock(&state_lock);
    return mock;
}

// The revision of the state the app's clock follows now, for the library to confirm a change with: 0 before any.
__attribute__((visibility("default"))) long long ddp_clock_revision(void) {
    refresh();
    pthread_mutex_lock(&state_lock);
    long long revision = state.revision;
    pthread_mutex_unlock(&state_lock);
    return revision;
}

static int ddp_gettimeofday(struct timeval *value, void *zone) {
    int result = gettimeofday(value, zone);
    if (result != 0 || !value) return result;
    double mock = mock_seconds((double)value->tv_sec + (double)value->tv_usec / 1e6);
    value->tv_sec = (time_t)mock;
    value->tv_usec = (suseconds_t)((mock - (double)value->tv_sec) * 1e6);
    return result;
}
DYLD_INTERPOSE(ddp_gettimeofday, gettimeofday)

static int ddp_clock_gettime(clockid_t clock, struct timespec *value) {
    int result = clock_gettime(clock, value);
    if (result != 0 || !value || clock != CLOCK_REALTIME) return result;
    double mock = mock_seconds((double)value->tv_sec + (double)value->tv_nsec / 1e9);
    value->tv_sec = (time_t)mock;
    value->tv_nsec = (long)((mock - (double)value->tv_sec) * 1e9);
    return result;
}
DYLD_INTERPOSE(ddp_clock_gettime, clock_gettime)

static uint64_t ddp_clock_gettime_nsec_np(clockid_t clock) {
    uint64_t nanoseconds = clock_gettime_nsec_np(clock);
    if (clock != CLOCK_REALTIME || nanoseconds == 0) return nanoseconds;
    return (uint64_t)(mock_seconds((double)nanoseconds / 1e9) * 1e9);
}
DYLD_INTERPOSE(ddp_clock_gettime_nsec_np, clock_gettime_nsec_np)

static time_t ddp_time(time_t *out) {
    time_t mock = (time_t)mock_seconds((double)time(NULL));
    if (out) *out = mock;
    return mock;
}
DYLD_INTERPOSE(ddp_time, time)

static CFAbsoluteTime ddp_CFAbsoluteTimeGetCurrent(void) {
    return mock_seconds(CFAbsoluteTimeGetCurrent() + CF_REFERENCE_UNIX) - CF_REFERENCE_UNIX;
}
DYLD_INTERPOSE(ddp_CFAbsoluteTimeGetCurrent, CFAbsoluteTimeGetCurrent)
