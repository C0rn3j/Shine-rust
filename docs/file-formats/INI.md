# INI — bot message lists

The five `Data/Scripts/<bot>.ini` files use a custom line format. This
page covers only those companions to [bot logic scripts](MAP.md).

Each local file contains five lines with the same tag. Example syntax
with illustrative text:

```text
KIC  "First message"
KIC  "Another message"
```

Read the `KIC` token, whitespace and double-quoted message on each line.
Keep repeated entries, spaces inside quotes and the original bytes:
the local files contain non-UTF-8 text. A section/key INI parser would
lose these records. The samples do not establish escaping rules, a
required line count or how the engine chooses a message.
