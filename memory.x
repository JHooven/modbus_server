/* STM32F4 Discovery memory layout (approximate) */
MEMORY
{
  /* STM32F429ZI (Discovery F429I-DISC1): 2MB Flash, 192KB SRAM1 */
  FLASH : ORIGIN = 0x08000000, LENGTH = 2048K
  RAM   : ORIGIN = 0x20000000, LENGTH = 192K
}

/* cortex-m-rt's link.x will use RAM for the stack automatically */
