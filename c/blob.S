/* Equivalent of the machine code embedded in main.c: computes 2+2, writes
 * the ASCII digit to the MMIO address 0x2000, then asks PSCI to power off.
 *
 *   gcc -c blob.S -o blob.o && objcopy -O binary blob.o blob.bin
 */
    .text
    movz x1, #0x2000
    movz w0, #2
    add  w0, w0, w0
    add  w0, w0, #48
    strb w0, [x1]
    movz w0, #0x8400, lsl #16
    movk w0, #8
    hvc  #0
