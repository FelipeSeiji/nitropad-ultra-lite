/* Keep large, seldom-used tables away from the editor's string constants.
   This build aborts on panic and needs no unwinding tables. */
SECTIONS {
 .tables : ALIGN(4096) { *(.rodata.*encoding_rs* .rodata.*chardetng* .rodata.*unicode_* .rodata.*rustybuzz*) }
} INSERT BEFORE .rodata;
SECTIONS {
 .shape : ALIGN(4096) { *(.text.*rustybuzz* .text.*unicode_bidi* .text.*unicode_script*) }
 /DISCARD/ : { *(.eh_frame*) *(.comment) }
} INSERT BEFORE .text;
