// asound.c on this system: a function not there answers, an argument in
// every register reaches the real one, from the first call and the next.
// (package-linux.sh, on Linux.)
#include <stdio.h>
#include <string.h>

const char *snd_strerror(int);
int snd_pcm_open(void **, const char *, int, int);

int main(void) {
    void *pcm = 0;
    for (int i = 0; i < 2; i++) {
        const char *said = snd_strerror(-2);
        int got = snd_pcm_open(&pcm, "no such device", 0, 0);
        printf("asound: %s, %d\n", said ? said : "nothing", got);
        if (!said || !strlen(said) || got >= 0) return 1;
    }
    return 0;
}
