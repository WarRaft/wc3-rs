// libasound without needing it: every ALSA function the program calls is a
// jump that finds the real one in libasound.so.2 the first time it's called.
// `wc3` is the language backend too, and runs where there's no sound (a
// container, WSL, a server over SSH): linked to libasound.so.2 it wouldn't
// start there. Without the library each call answers -ENOSYS: the game is
// silent.
//
// package-linux.sh makes it into the libasound.a that alsa-sys links, `names.h` one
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

#if defined(__x86_64__)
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
#elif defined(__aarch64__)
// The same: eight in x0-x7, x8, eight in q0-q7; the name and the slot in
// x16 and x17, which a call may change.
__asm__(
    ".text\n"
    ".type asound_first,%function\n"
    "asound_first:\n"
    "  stp x29, x30, [sp, #-224]!\n  mov x29, sp\n"
    "  stp x0, x1, [sp, #16]\n  stp x2, x3, [sp, #32]\n  stp x4, x5, [sp, #48]\n  stp x6, x7, [sp, #64]\n  str x8, [sp, #80]\n"
    "  stp q0, q1, [sp, #96]\n  stp q2, q3, [sp, #128]\n  stp q4, q5, [sp, #160]\n  stp q6, q7, [sp, #192]\n"
    "  mov x0, x16\n  mov x1, x17\n"
    "  bl asound_find\n"
    "  mov x16, x0\n"
    "  ldp q0, q1, [sp, #96]\n  ldp q2, q3, [sp, #128]\n  ldp q4, q5, [sp, #160]\n  ldp q6, q7, [sp, #192]\n"
    "  ldp x0, x1, [sp, #16]\n  ldp x2, x3, [sp, #32]\n  ldp x4, x5, [sp, #48]\n  ldp x6, x7, [sp, #64]\n  ldr x8, [sp, #80]\n"
    "  ldp x29, x30, [sp], #224\n"
    "  br x16\n");

#define X(name)                                                                  \
    __asm__(".text\n.globl " #name "\n.type " #name ",%function\n" #name ":\n"   \
            "  adrp x16, .Lslot_" #name "\n"                                     \
            "  ldr x16, [x16, :lo12:.Lslot_" #name "]\n"                         \
            "  br x16\n"                                                         \
            ".Lfirst_" #name ":\n"                                               \
            "  adrp x16, .Lname_" #name "\n"                                     \
            "  add x16, x16, :lo12:.Lname_" #name "\n"                           \
            "  adrp x17, .Lslot_" #name "\n"                                     \
            "  add x17, x17, :lo12:.Lslot_" #name "\n"                           \
            "  b asound_first\n"                                                 \
            ".section .rodata\n.Lname_" #name ": .asciz \"" #name "\"\n"         \
            ".data\n.balign 8\n.Lslot_" #name ": .quad .Lfirst_" #name "\n.text\n");
#endif
#include "names.h"
__asm__(".section .note.GNU-stack,\"\",%progbits\n.text\n");
