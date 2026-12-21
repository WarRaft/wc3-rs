// libasound without needing it: every ALSA function the program calls is a
// jump that finds the real one in libasound.so.2 the first time it's called.
// `wc3` is the language backend too, and runs where there's no sound (a
// container, WSL, a server over SSH): linked to libasound.so.2 it wouldn't
// start there. Without the library each call answers -ENOSYS: the game is
// silent.
//
// build.sh makes it into the libasound.a that alsa-sys links, `names.h` one
// `X(name)` for each function alsa-sys declares.

#include <dlfcn.h>
#include <stddef.h>

static long none(void) { return -38; } // -ENOSYS
static const char *none_said(void) { return "no ALSA here (libasound.so.2)"; }

static int same(const char *a, const char *b) {
    while (*a && *a == *b) a++, b++;
    return *a == *b;
}

// The function `name`, kept in its slot; asked by the first call's jump.
// Two threads at once find the same.
__attribute__((used, visibility("hidden"))) void *asound_find(const char *name, void **slot) {
    static void *lib;
    if (!lib) lib = dlopen("libasound.so.2", RTLD_NOW | RTLD_LOCAL);
    void *f = lib ? dlsym(lib, name) : NULL;
    if (!f) f = same(name, "snd_strerror") || same(name, "snd_asoundlib_version") ? (void *)none_said : (void *)none;
    __atomic_store_n(slot, f, __ATOMIC_RELEASE);
    return f;
}

// The arguments kept (six in registers, eight in xmm, al: how many of
// those a variadic call has), the function found, then called as it was.
__asm__(
    ".text\n"
    ".type asound_first,@function\n"
    "asound_first:\n"
    "  push %rdi\n  push %rsi\n  push %rdx\n  push %rcx\n  push %r8\n  push %r9\n  push %rax\n"
    "  sub $128, %rsp\n"
    "  movups %xmm0, 0(%rsp)\n  movups %xmm1, 16(%rsp)\n  movups %xmm2, 32(%rsp)\n  movups %xmm3, 48(%rsp)\n"
    "  movups %xmm4, 64(%rsp)\n  movups %xmm5, 80(%rsp)\n  movups %xmm6, 96(%rsp)\n  movups %xmm7, 112(%rsp)\n"
    "  mov %r11, %rdi\n  mov %r10, %rsi\n"
    "  call asound_find\n"
    "  mov %rax, %r11\n"
    "  movups 0(%rsp), %xmm0\n  movups 16(%rsp), %xmm1\n  movups 32(%rsp), %xmm2\n  movups 48(%rsp), %xmm3\n"
    "  movups 64(%rsp), %xmm4\n  movups 80(%rsp), %xmm5\n  movups 96(%rsp), %xmm6\n  movups 112(%rsp), %xmm7\n"
    "  add $128, %rsp\n"
    "  pop %rax\n  pop %r9\n  pop %r8\n  pop %rcx\n  pop %rdx\n  pop %rsi\n  pop %rdi\n"
    "  jmp *%r11\n");

#define X(name)                                                                  \
    __asm__(".text\n.globl " #name "\n.type " #name ",@function\n" #name ":\n"   \
            "  jmp *.Lslot_" #name "(%rip)\n"                                    \
            ".Lfirst_" #name ":\n"                                               \
            "  lea .Lname_" #name "(%rip), %r11\n"                               \
            "  lea .Lslot_" #name "(%rip), %r10\n"                               \
            "  jmp asound_first\n"                                               \
            ".section .rodata\n.Lname_" #name ": .asciz \"" #name "\"\n"         \
            ".data\n.balign 8\n.Lslot_" #name ": .quad .Lfirst_" #name "\n.text\n");
#include "names.h"
__asm__(".section .note.GNU-stack,\"\",@progbits\n.text\n");
