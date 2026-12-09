/* A Windows program that executes an illegal instruction (ud2), for `win`
 * to say where it faulted: an illegal instruction, in illegal.exe.
 * A test program, not part of CorrodeOS (which is Rust only). */
#include <stdio.h>

int main(void) {
    printf("about to execute ud2\n");
    fflush(stdout);
    __builtin_trap();
    return 0;
}
