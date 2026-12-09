/* A Windows program that writes through a null pointer, for `win` to say
 * where it faulted: an access violation writing address 0, in null.exe.
 * A test program, not part of CorrodeOS (which is Rust only). */
#include <stdio.h>

int main(void) {
    volatile int *nowhere = 0;
    printf("about to write through a null pointer\n");
    fflush(stdout);
    *nowhere = 42;
    printf("not reached\n");
    return 0;
}
