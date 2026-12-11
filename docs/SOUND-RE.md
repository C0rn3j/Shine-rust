# WAV metadata layout

The Ghidra `WavePcmMetadata` type (formerly `WavePcmMetadataPartial`) is the
complete six-word output of `WaveParsePcmMetadata` (`10047f10`): sample rate,
bits per sample, channel count, loop start, frame count, and data offset.
The parser initializes and returns six words; `SoundEntryLoadAndConvertWave`
(`10047db0`) copies six words. This is the parser's output representation,
not the on-disk WAV header. A conversion copy can use a different unit for
sample width. Malformed-input and division behavior remain unverified.
