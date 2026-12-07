# Named float entry follow-up

`IdealNamedFloatEntryPartial` has a 16-bit field at +0: `FUN_100c9c50`
initializes it to zero, and `FUN_100f0350` restores it from a 16-bit
serialized array. `CIdealObjectAddIndexedNamedFloat` (`100eeba0`) allocates
0x10 bytes and populates the index at +2, float at +4, name at +8 and next
pointer at +0xc. `CIdealObjectFindNamedFloat` (`100eefa0`) traverses that
pointer and compares names. Its +0 field's meaning and name ownership remain
unresolved; the type remains partial.
