#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <linux/input.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static int bus = -1;
static int pads[2] = { -1, -1 };
static unsigned int buttons;
static unsigned int stick = 127;
static unsigned int level = 3;

static int take(const char *path, unsigned int *value) {
    FILE *f = fopen(path, "r");
    if (!f) return 0;
    int ok = fscanf(f, "%x", value) == 1;
    fclose(f);
    return ok;
}

static void store(void) {
    FILE *f = fopen("/fake/level", "w");
    fprintf(f, "%u\n", level + 1);
    fclose(f);
}

int open(const char *path, int flags, ...) {
    va_list args;
    va_start(args, flags);
    mode_t mode = va_arg(args, mode_t);
    va_end(args);
    int (*real)(const char *, int, ...) = dlsym(RTLD_NEXT, "open");
    if (strcmp(path, "/dev/i2c-1") == 0) {
        take("/fake/eeprom", &level);
        store();
        return bus = real("/dev/null", O_RDWR);
    }
    if (strcmp(path, "/dev/uinput") == 0) {
        int fd = real("/fake/events", O_WRONLY | O_APPEND | O_CREAT, 0644);
        pads[pads[0] >= 0] = fd;
        return fd;
    }
    return real(path, flags, mode);
}

int ioctl(int fd, unsigned long request, ...) {
    return 0;
}

ssize_t read(int fd, void *buf, size_t size) {
    ssize_t (*real)(int, void *, size_t) = dlsym(RTLD_NEXT, "read");
    if (fd != bus) return real(fd, buf, size);
    take("/fake/buttons", &buttons);
    take("/fake/stick", &stick);
    if (take("/fake/display-button", &level)) {
        unlink("/fake/display-button");
        store();
    }
    uint8_t frame[11] = { buttons, buttons >> 8, 200, 200, level | 8, stick, 127, 126, 126 };
    uint16_t crc = 0xFFFF;
    for (int i = 0; i < 9; i++) {
        crc ^= frame[i] << 8;
        for (int j = 0; j < 8; j++) crc = crc & 0x8000 ? crc << 1 ^ 0x1021 : crc << 1;
    }
    frame[9] = crc >> 8;
    frame[10] = crc;
    memcpy(buf, frame, size < 11 ? size : 11);
    return size;
}

ssize_t write(int fd, const void *buf, size_t size) {
    ssize_t (*real)(int, const void *, size_t) = dlsym(RTLD_NEXT, "write");
    const uint8_t *data = buf;
    int bright = fd == bus && size == 4 && data[0] == 0x22 && data[1] >= 1 && data[1] <= 8;
    if (bright && unlink("/fake/lose") == 0) return size;
    if (bright) {
        level = data[1] - 1;
        store();
    }
    if (fd == bus) return size;
    if (fd != pads[0] && fd != pads[1]) return real(fd, buf, size);
    const struct input_event *ev = buf;
    for (size_t i = 0; size % sizeof(*ev) == 0 && size < 1000 && i < size / sizeof(*ev); i++) {
        if (ev[i].type != EV_SYN) dprintf(fd, "%u %u %d\n", ev[i].type, ev[i].code, ev[i].value);
    }
    return size;
}
